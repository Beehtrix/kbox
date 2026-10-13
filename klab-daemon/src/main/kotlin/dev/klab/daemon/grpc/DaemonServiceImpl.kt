package dev.klab.daemon.grpc

import dev.klab.daemon.compiler.KotlinJsCompilerFacade
import dev.klab.daemon.compiler.KotlinMonorepoRoot
import dev.klab.daemon.proto.CompileRequest
import dev.klab.daemon.proto.CompileResponse
import dev.klab.daemon.proto.DaemonServiceGrpcKt
import dev.klab.daemon.proto.LogLevel
import dev.klab.daemon.proto.LogMessage
import dev.klab.daemon.proto.LogsRequest
import dev.klab.daemon.proto.compileResponse
import dev.klab.daemon.proto.logMessage
import io.grpc.Status
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import java.io.File

class DaemonServiceImpl(
    private val logFlow: MutableSharedFlow<LogMessage> = MutableSharedFlow(
        replay = 100,
        extraBufferCapacity = 1000,
        onBufferOverflow = BufferOverflow.DROP_OLDEST
    )
) : DaemonServiceGrpcKt.DaemonServiceCoroutineImplBase() {

    fun log(level: LogLevel, message: String) {
        val msg = logMessage {
            this.level = level
            this.message = message
        }
        logFlow.tryEmit(msg)
    }

    fun logDebug(message: String) = log(LogLevel.LOG_LEVEL_DEBUG, message)
    fun logInfo(message: String) = log(LogLevel.LOG_LEVEL_INFO, message)
    fun logWarn(message: String) = log(LogLevel.LOG_LEVEL_WARN, message)
    fun logError(message: String) = log(LogLevel.LOG_LEVEL_ERROR, message)

    override fun subscribeLogs(request: LogsRequest): Flow<LogMessage> {
        return logFlow.asSharedFlow()
    }

    override suspend fun compile(request: CompileRequest): CompileResponse {
        when (request.compilerCase) {
            CompileRequest.CompilerCase.SOURCES_FOLDER -> {
                val sourcesFolderPath = request.sourcesFolder
                if (sourcesFolderPath.isBlank()) {
                    val errorMsg = "sources_folder must not be blank"
                    logError(errorMsg)
                    throw Status.INVALID_ARGUMENT
                        .withDescription(errorMsg)
                        .asRuntimeException()
                }

                val sourcesDir = File(sourcesFolderPath)
                if (!sourcesDir.exists() || !sourcesDir.isDirectory) {
                    val errorMsg = "sources_folder does not exist or is not a directory: $sourcesFolderPath"
                    logError(errorMsg)
                    throw Status.INVALID_ARGUMENT
                        .withDescription(errorMsg)
                        .asRuntimeException()
                }

                logInfo("Starting compilation with sources_folder: $sourcesFolderPath, args: ${request.argsList}")

                val monorepoRoot = try {
                    KotlinMonorepoRoot(sourcesDir)
                } catch (e: Exception) {
                    val errorMsg = "Failed to resolve Kotlin distribution from '$sourcesFolderPath': ${e.message}"
                    logError(errorMsg)
                    throw Status.INVALID_ARGUMENT
                        .withDescription(errorMsg)
                        .withCause(e)
                        .asRuntimeException()
                }

                val jarUrls = try {
                    monorepoRoot.kotlincJarFiles
                } catch (e: Exception) {
                    val errorMsg = "Failed to locate kotlinc JARs in '$sourcesFolderPath': ${e.message}"
                    logError(errorMsg)
                    throw Status.INVALID_ARGUMENT
                        .withDescription(errorMsg)
                        .withCause(e)
                        .asRuntimeException()
                }

                val startTime = System.currentTimeMillis()
                val result = try {
                    KotlinJsCompilerFacade(jarUrls).use { facade ->
                        facade.compile(request.argsList)
                    }
                } catch (e: Exception) {
                    val errorMsg = "Compilation execution failed: ${e.message}"
                    logError(errorMsg)
                    throw Status.INTERNAL
                        .withDescription(errorMsg)
                        .withCause(e)
                        .asRuntimeException()
                }
                val elapsed = System.currentTimeMillis() - startTime

                logInfo("Compilation finished in ${elapsed}ms with exit code: ${result.exitCode} (${result.exitCodeValue})")
                if (result.diagnostics.isNotEmpty()) {
                    logDebug("Diagnostics (${result.diagnostics.size}):\n" +
                        result.diagnostics.joinToString("\n") { "[${it.severity}] ${it.message}" })
                }

                return compileResponse {
                    exitCode = result.exitCode
                    exitCodeValue = result.exitCodeValue
                    stdout = result.output
                    timeMs = elapsed
                    result.diagnostics.forEach { diagnostics.add(it.toProto()) }
                }
            }

            CompileRequest.CompilerCase.RELEASE_VERSION -> {
                val errorMsg = "release_version compiler is not yet supported"
                logWarn(errorMsg)
                throw Status.UNIMPLEMENTED
                    .withDescription(errorMsg)
                    .asRuntimeException()
            }

            CompileRequest.CompilerCase.COMPILER_NOT_SET, null -> {
                val errorMsg = "sources_folder must be specified"
                logError(errorMsg)
                throw Status.INVALID_ARGUMENT
                    .withDescription(errorMsg)
                    .asRuntimeException()
            }
        }
    }
}
