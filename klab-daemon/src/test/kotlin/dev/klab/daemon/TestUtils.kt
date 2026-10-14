package dev.klab.daemon

import dev.klab.daemon.compiler.KotlinJsCompilerFacade
import dev.klab.daemon.compiler.KotlinMonorepoRoot

fun createLocalSnapshotJsCompiler(root: KotlinMonorepoRoot): KotlinJsCompilerFacade {
    return KotlinJsCompilerFacade(root.kotlincJarFiles)
}
