package dev.klab.daemon.grpc

import dev.klab.daemon.compiler.CompilerDiagnostic
import dev.klab.daemon.compiler.DiagnosticLocation
import dev.klab.daemon.compiler.DiagnosticSeverity
import dev.klab.daemon.proto.compilerDiagnostic
import dev.klab.daemon.proto.diagnosticLocation

fun DiagnosticSeverity.toProto(): dev.klab.daemon.proto.DiagnosticSeverity = when (this) {
    DiagnosticSeverity.INFO -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_INFO
    DiagnosticSeverity.WARNING -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_WARNING
    DiagnosticSeverity.STRONG_WARNING -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_STRONG_WARNING
    DiagnosticSeverity.ERROR -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_ERROR
    DiagnosticSeverity.EXCEPTION -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_EXCEPTION
    DiagnosticSeverity.LOGGING -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_LOGGING
    DiagnosticSeverity.OUTPUT -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_OUTPUT
    DiagnosticSeverity.OTHER -> dev.klab.daemon.proto.DiagnosticSeverity.DIAGNOSTIC_SEVERITY_OTHER
}

fun DiagnosticLocation.toProto(): dev.klab.daemon.proto.DiagnosticLocation =
    diagnosticLocation {
        this@toProto.path?.let { path = it }
        line = this@toProto.line
        column = this@toProto.column
        lineEnd = this@toProto.lineEnd
        columnEnd = this@toProto.columnEnd
        this@toProto.lineContent?.let { lineContent = it }
    }

fun CompilerDiagnostic.toProto(): dev.klab.daemon.proto.CompilerDiagnostic =
    compilerDiagnostic {
        severity = this@toProto.severity.toProto()
        message = this@toProto.message
        this@toProto.location?.let { location = it.toProto() }
    }
