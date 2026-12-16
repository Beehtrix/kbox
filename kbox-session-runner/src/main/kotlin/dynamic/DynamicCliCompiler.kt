package dev.kbox.session.runner.dynamic

/**
 * The `CLICompiler` surface kbox uses. Each target's compiler class gets its own `@DynamicType` subinterface.
 */
interface DynamicCliCompiler {
    fun createArguments(): Any
    fun exec(messageCollector: Any, services: Any, arguments: Any): DynamicExitCode
}

@DynamicType("org.jetbrains.kotlin.cli.js.K2JSCompiler")
interface DynamicK2JSCompiler : DynamicCliCompiler

/** Covers both `wasm-js` and `wasm-wasi`; `-Xwasm-target` picks one. Absent before Kotlin 2.4.0. */
@DynamicType("org.jetbrains.kotlin.cli.js.KotlinWasmCompiler")
interface DynamicKotlinWasmCompiler : DynamicCliCompiler

@DynamicType("org.jetbrains.kotlin.cli.jvm.K2JVMCompiler")
interface DynamicK2JVMCompiler : DynamicCliCompiler
