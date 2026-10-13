package dev.klab.daemon.grpc

import dev.klab.daemon.collectFirstStageKotlinJsArgs
import dev.klab.daemon.compiler.KotlinMonorepoRoot
import dev.klab.daemon.proto.DaemonServiceGrpcKt
import dev.klab.daemon.proto.LogLevel
import dev.klab.daemon.proto.LogMessage
import dev.klab.daemon.proto.compileRequest
import dev.klab.daemon.proto.logsRequest
import io.grpc.Status
import io.grpc.StatusException
import io.grpc.inprocess.InProcessChannelBuilder
import io.grpc.inprocess.InProcessServerBuilder
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.flow.take
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class DaemonServiceTest {

    private lateinit var serverName: String
    private lateinit var service: DaemonServiceImpl
    private lateinit var server: io.grpc.Server
    private lateinit var channel: io.grpc.ManagedChannel
    private lateinit var stub: DaemonServiceGrpcKt.DaemonServiceCoroutineStub

    @BeforeTest
    fun setUp() {
        serverName = InProcessServerBuilder.generateName()
        service = DaemonServiceImpl()
        server = InProcessServerBuilder
            .forName(serverName)
            .directExecutor()
            .addService(service)
            .build()
            .start()

        channel = InProcessChannelBuilder
            .forName(serverName)
            .directExecutor()
            .build()

        stub = DaemonServiceGrpcKt.DaemonServiceCoroutineStub(channel)
    }

    @AfterTest
    fun tearDown() {
        channel.shutdownNow()
        server.shutdownNow()
    }

    @Test
    fun testCompileReleaseVersionUnimplemented() = runBlocking {
        val ex = assertFailsWith<StatusException> {
            stub.compile(compileRequest {
                releaseVersion = "2.1.0"
                args.add("-Xir-produce-js")
            })
        }
        assertEquals(Status.Code.UNIMPLEMENTED, ex.status.code)
        assertTrue(ex.status.description?.contains("release_version") == true)
    }

    @Test
    fun testCompileUnsetCompilerOption() = runBlocking {
        val ex = assertFailsWith<StatusException> {
            stub.compile(compileRequest {
                args.add("-Xir-produce-js")
            })
        }
        assertEquals(Status.Code.INVALID_ARGUMENT, ex.status.code)
    }

    @Test
    fun testCompileBlankSourcesFolder() = runBlocking {
        val ex = assertFailsWith<StatusException> {
            stub.compile(compileRequest {
                sourcesFolder = "   "
            })
        }
        assertEquals(Status.Code.INVALID_ARGUMENT, ex.status.code)
    }

    @Test
    fun testCompileNonExistentSourcesFolder() = runBlocking {
        val ex = assertFailsWith<StatusException> {
            stub.compile(compileRequest {
                sourcesFolder = "/non/existent/path/to/kotlin/sources"
            })
        }
        assertEquals(Status.Code.INVALID_ARGUMENT, ex.status.code)
    }

    @Test
    fun testSubscribeLogs() = runBlocking {
        val collectedLogs = mutableListOf<LogMessage>()

        val collectJob = launch {
            stub.subscribeLogs(logsRequest {}).take(2).toList(collectedLogs)
        }

        // Give the collector a moment to subscribe, then emit logs
        service.logInfo("First test log")
        service.logWarn("Second test log")

        withTimeout(5000) {
            collectJob.join()
        }

        assertEquals(2, collectedLogs.size)
        assertEquals(LogLevel.LOG_LEVEL_INFO, collectedLogs[0].level)
        assertEquals("First test log", collectedLogs[0].message)
        assertEquals(LogLevel.LOG_LEVEL_WARN, collectedLogs[1].level)
        assertEquals("Second test log", collectedLogs[1].message)
    }

    @Test
    fun testCompileSuccessWithValidSources() = runBlocking {
        val monorepoDir = File("/Users/seclerp/Work/kotlin/kotlin-swc-box-tests")
        if (!monorepoDir.exists()) return@runBlocking

        val root = KotlinMonorepoRoot(monorepoDir)
        val tempDir = kotlin.io.path.createTempDirectory("klab-grpc-test-success").toFile()
        try {
            val testFile = File(tempDir, "test.kt")
            testFile.writeText("fun hello(): String = \"world\"")

            val outDir = File(tempDir, "out")
            outDir.mkdirs()

            val compileArgs = collectFirstStageKotlinJsArgs(testFile, outDir, root.jsStdlibFile)

            val response = stub.compile(compileRequest {
                sourcesFolder = monorepoDir.absolutePath
                args.addAll(compileArgs)
            })

            assertEquals("OK", response.exitCode)
            assertEquals(0, response.exitCodeValue)
            assertTrue(response.timeMs >= 0)
        } finally {
            tempDir.deleteRecursively()
        }
    }

    @Test
    fun testCompileErrorsWithValidSources() = runBlocking {
        val monorepoDir = File("/Users/seclerp/Work/kotlin/kotlin-swc-box-tests")
        if (!monorepoDir.exists()) return@runBlocking

        val root = KotlinMonorepoRoot(monorepoDir)
        val tempDir = kotlin.io.path.createTempDirectory("klab-grpc-test-errors").toFile()
        try {
            val testFile = File(tempDir, "test.kt")
            testFile.writeText("val x: Int = \"invalid type\"")

            val outDir = File(tempDir, "out")
            outDir.mkdirs()

            val compileArgs = collectFirstStageKotlinJsArgs(testFile, outDir, root.jsStdlibFile)

            val response = stub.compile(compileRequest {
                sourcesFolder = monorepoDir.absolutePath
                args.addAll(compileArgs)
            })

            assertEquals("COMPILATION_ERROR", response.exitCode)
            assertEquals(1, response.exitCodeValue)
            assertTrue(response.diagnosticsList.isNotEmpty())

            val errorDiag = response.diagnosticsList.find { it.severity == dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_ERROR }
            assertNotNull(errorDiag)
            assertTrue(errorDiag.message.contains("Initializer type mismatch") || errorDiag.message.contains("type mismatch"))
            assertTrue(errorDiag.hasLocation())
            assertEquals(testFile.absolutePath, errorDiag.location.path)
            assertEquals(1, errorDiag.location.line)
            assertEquals(12, errorDiag.location.column)
        } finally {
            tempDir.deleteRecursively()
        }
    }

    @Test
    fun testConcurrentCompilations() = runBlocking {
        val monorepoDir = File("/Users/seclerp/Work/kotlin/kotlin-swc-box-tests")
        if (!monorepoDir.exists()) return@runBlocking

        val root = KotlinMonorepoRoot(monorepoDir)
        val tempDir = kotlin.io.path.createTempDirectory("klab-grpc-concurrent").toFile()
        try {
            val jobs = (1..3).map { i ->
                async {
                    val testFile = File(tempDir, "test$i.kt")
                    testFile.writeText("fun test$i(): Int = $i")

                    val outDir = File(tempDir, "out$i")
                    outDir.mkdirs()

                    val compileArgs = collectFirstStageKotlinJsArgs(testFile, outDir, root.jsStdlibFile)

                    stub.compile(compileRequest {
                        sourcesFolder = monorepoDir.absolutePath
                        args.addAll(compileArgs)
                    })
                }
            }

            val responses = jobs.awaitAll()
            assertEquals(3, responses.size)
            for (res in responses) {
                assertEquals("OK", res.exitCode)
                assertEquals(0, res.exitCodeValue)
            }
        } finally {
            tempDir.deleteRecursively()
        }
    }
}
