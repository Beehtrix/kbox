use super::Command;
use crate::AppState;
use crate::model::program::{KotlinFile, KotlinProgram};
use async_trait::async_trait;
use gpui_kit::{AppContext, AsyncApp};
use klab_core::Compiler;
use klab_core::compiler::{CompileRequest, CompilerExecutor};
use klab_daemon_client::service::DaemonStatus;
use std::io::BufRead;
use std::path::PathBuf;

/// Compiles a snippet through the daemon.
pub struct CompileCommand {
    pub code: String,
    pub args: Vec<String>,
}

#[async_trait(?Send)]
impl Command for CompileCommand {
    async fn execute(&self, _cx: &mut AsyncApp) {
        let daemon = _cx.read_global::<AppState, _>(|state, _| state.daemon.clone());
        let code = &self.code;
        let service = _cx.read_entity(&daemon, |model, _| model.service().clone());
        match service.status() {
            DaemonStatus::Ready(client) => {
                client.compile(CompileRequest {
                    compiler: Compiler::KtToJsKlib,
                    compiler_version: None,
                    args: vec![],
                    cwd: "".to_string(),
                    inputs: vec![],
                    output_dir: "".to_string(),
                });
            }
            _ => {}
        }
    }
}

// TODO: Implement MODULE and FILE directives for multi-module and multi-file compilation
/// Parses the input source code and produces a Kotlin program model.
fn parse_program(buffer: &mut impl BufRead) -> Result<KotlinProgram, String> {
    let mut program = KotlinProgram::new();
    let mut file_contents = String::new();
    buffer.read_to_string(&mut file_contents).unwrap();
    let file = KotlinFile { name: "main.kt".to_string(), contents: file_contents };
    program.add_module("program".to_string(), vec![file]);
    Ok(program)
}

/// Saves the Kotlin program model into the corresponding files in the filesystem.
///
/// Returns a list of absolute paths.
fn save_program() -> Result<Vec<PathBuf>, String> {
    todo!()
}