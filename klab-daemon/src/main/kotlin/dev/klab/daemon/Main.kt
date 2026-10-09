package dev.klab.daemon

import dev.klab.daemon.compiler.KotlinJsCompilerFacade
import dev.klab.daemon.compiler.KotlinMonorepoRoot
import java.io.File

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

