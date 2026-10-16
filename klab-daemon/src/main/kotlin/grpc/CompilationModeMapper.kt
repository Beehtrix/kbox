package dev.klab.daemon.grpc

import dev.klab.daemon.compiler.CompilationMode
import dev.klab.daemon.proto.Compiler

fun Compiler.toModeOrNull(): CompilationMode? = when (this) {
    Compiler.KT_TO_JS_KLIB -> CompilationMode.KT_TO_JS_KLIB
    Compiler.KLIB_TO_JS -> CompilationMode.KLIB_TO_JS
    Compiler.COMPILER_UNSPECIFIED, Compiler.UNRECOGNIZED -> null
}
