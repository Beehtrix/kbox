package dev.klab.daemon

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.PrintStream
import java.net.URL
import java.net.URLClassLoader
import java.nio.charset.StandardCharsets

fun greeting(): String = "Hello from klab-daemon!"

fun main() {
    val kotlinSources = KotlinMonorepoRoot(File("/Users/seclerp/Work/kotlin/kotlin-swc-box-tests"))
    createLocalSnapshotJsCompiler(kotlinSources).use { compiler ->
        val firstStageArgs = collectFirstStageKotlinJsArgs(
            File("/Users/seclerp/klab-daemon-test/input.kt"),
            File("/Users/seclerp/klab-daemon-test/lib"),
            kotlinSources.jsStdlibFile)
        compiler.doCompile(firstStageArgs)

        val secondStageArgs = collectSecondStageKotlinJsArgs(
            File("/Users/seclerp/klab-daemon-test/lib/input.klib"),
            File("/Users/seclerp/klab-daemon-test/js"),
            kotlinSources.jsStdlibFile)
        compiler.doCompile(secondStageArgs)
    }
}

fun KotlinJsCompilerFacade.doCompile(args: List<String>) {
    val result = compile(args)
    if (result.isSuccess) {
        println("Compilation succeeded.")
    } else {
        System.err.println("Compilation failed (${result.exitCode}):")
        System.err.println(result.output)
    }
}

fun createLocalSnapshotJsCompiler(root: KotlinMonorepoRoot): KotlinJsCompilerFacade {
    return KotlinJsCompilerFacade(root.kotlincJarFiles)
}

fun collectFirstStageKotlinJsArgs(sourceFile: File, outputFolder: File, stdlibFile: File): List<String> {
    return listOf(
        sourceFile.absolutePath,
        "-libraries", stdlibFile.absolutePath,
        "-ir-output-dir", outputFolder.absolutePath,
        "-ir-output-name", sourceFile.nameWithoutExtension,
    )
}

fun collectSecondStageKotlinJsArgs(sourceKlib: File, outputFolder: File, stdlibFile: File): List<String> {
    return listOf(
        sourceKlib.absolutePath,
        "-Xir-produce-js",
        "-Xinclude", sourceKlib.absolutePath,
        "-libraries", stdlibFile.absolutePath,
        "-ir-output-dir", outputFolder.absolutePath,
        "-ir-output-name", sourceKlib.nameWithoutExtension,
        "-Xir-module-name", "exampleModule",
        "-Xoptimize-generated-js",
        "-Xir-dce"
    )
}

class KotlinJsCompilerFacade(compilerJarUrls: Array<URL>): AutoCloseable {
    private val classLoader: URLClassLoader
    private val compilerInstance: Any
    private val execMethod: java.lang.reflect.Method

    init {
        // Use the platform class loader as parent to avoid host classpath collisions
        classLoader = URLClassLoader(compilerJarUrls, ClassLoader.getPlatformClassLoader())

        val compilerClass = Class.forName("org.jetbrains.kotlin.cli.js.K2JSCompiler", true, classLoader)
        compilerInstance = compilerClass.getDeclaredConstructor().newInstance()

        // CLICompiler.exec(PrintStream errStream, String... args)
        execMethod = compilerClass.getMethod(
            "exec",
            PrintStream::class.java,
            Array<String>::class.java
        )
    }

    data class CompilationResult(
        val exitCode: String,
        val exitCodeValue: Int,
        val output: String
    ) {
        val isSuccess: Boolean get() = exitCode == "OK" || exitCodeValue == 0
    }

    fun compile(args: List<String>): CompilationResult {
        val outputStream = ByteArrayOutputStream()
        val printStream = PrintStream(outputStream, true, StandardCharsets.UTF_8.name())

        val exitCodeObj = execMethod.invoke(
            compilerInstance,
            printStream,
            args.toTypedArray()
        )

        val nameMethod = exitCodeObj.javaClass.getMethod("name")
        val getCodeMethod = exitCodeObj.javaClass.getMethod("getCode")

        val exitCodeName = nameMethod.invoke(exitCodeObj) as String
        val exitCodeValue = getCodeMethod.invoke(exitCodeObj) as Int

        val outputText = outputStream.toString(StandardCharsets.UTF_8.name())
        return CompilationResult(exitCodeName, exitCodeValue, outputText)
    }

    override fun close() {
        classLoader.close()
    }
}

class KotlinMonorepoRoot(kotlinSources: File) {
    val distFolder = File(kotlinSources, "dist")

    val libFolder get() = when {
        File(distFolder, "kotlinc/lib").isDirectory -> File(distFolder, "kotlinc/lib")
        File(distFolder, "lib").isDirectory -> File(distFolder, "lib")
        else -> error("Invalid dist directory: 'lib' folder not found under $distFolder. Make sure you built the compiler bundle via ./gradlew dist.")
    }

    val jsStdlibFile get() = File(distFolder, "kotlinc/lib/kotlin-stdlib.klib").takeIf { it.exists() }
        ?: File(distFolder, "lib/kotlin-stdlib.klib").takeIf { it.exists() }
        ?: File(distFolder, "kotlinc/lib/kotlin-stdlib-js.klib").takeIf { it.exists() }
        ?: error("No Kotlin/JS stdlib found. Make sure you built the compiler bundle via ./gradlew dist.")

    val kotlincJarFiles get() = libFolder.listFiles { file -> file.extension.lowercase() == "jar" }
        ?.map { it.toURI().toURL() }
        ?.toTypedArray()
        ?: error("No JAR files found in $libFolder. Make sure you built the compiler bundle via ./gradlew dist.")
}