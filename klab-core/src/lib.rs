pub mod compiler;
pub mod daemon;
pub mod env;
pub mod paths;
pub mod proto;

pub use compiler::{
    CompileResponse, Compiler, CompilerDiagnostic, DiagnosticLocation, PipelineResponse, compile,
    compile_klib_to_js, compile_kt_to_js_klib,
};
pub use daemon::{DaemonConnection, DaemonError, DaemonHandle, resolve_binary};
