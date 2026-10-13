package dev.klab.daemon

import dev.klab.daemon.compiler.KotlinJsCompilerFacade
import dev.klab.daemon.compiler.KotlinMonorepoRoot
import java.io.File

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
