use super::diagnostics::CompilerDiagnostic;
use super::target::CompilerTarget;
use crate::program::{KotlinProgram, topo_sort_program};
use anyhow::Error;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

/// A pipeline phase, named after what it produces.
///
/// The name keys the per-stage custom args in the UI and names the phase in a
/// [`PipelinePhaseResponse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
pub enum CompilerPhase {
    /// Every module to a `.klib` — the first phase of every pipeline.
    Klib,
    /// `.klib` to JavaScript — the last phase of the Kotlin/JS pipeline.
    Js,
    /// `.klib` to Wasm for the JS host.
    WasmJs,
    /// `.klib` to Wasm for WASI.
    WasmWasi,
}

impl fmt::Display for CompilerPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CompilerPhase::Klib => "klib",
            CompilerPhase::Js => "js",
            CompilerPhase::WasmJs => "wasm-js",
            CompilerPhase::WasmWasi => "wasm-wasi",
        })
    }
}

pub trait CompilerExecutor {
    fn compile(&mut self, request: CompileRequest) -> Result<CompilerExecutionResponse, Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineResponse {
    pub phases: Vec<PipelinePhaseResponse>,
}

/// One phase's results: every module the phase compiled, keyed by module name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelinePhaseResponse {
    pub name: CompilerPhase,
    pub modules_response: HashMap<String, CompilerExecutionResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileRequest {
    pub compiler_target: CompilerTarget,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerExecutionResponse {
    pub exit_code: i32,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub stdout: String,
    pub time_ms: i64,
    /// The file this phase produced (a `.klib`, or the runnable entry file), when it succeeded.
    ///
    /// Executors leave it `None`; the pipeline fills it in.
    pub artifact: Option<PathBuf>,
}

pub fn compile_klibs<E, F>(
    compiler_executor: &mut E,
    stdlib_file: &Path,
    program: &KotlinProgram,
    source_files_by_modules: &HashMap<String, Vec<PathBuf>>,
    modules_klib_output_files: &HashMap<&str, PathBuf>,
    mut compile_module_klib: F,
) -> Result<HashMap<String, CompilerExecutionResponse>, Error>
where
    E: CompilerExecutor,
    F: FnMut(&mut E, &str, Vec<PathBuf>, &[PathBuf]) -> Result<CompilerExecutionResponse, Error>,
{
    let mut klib_response: HashMap<String, CompilerExecutionResponse> = HashMap::new();
    let compile_sequence = topo_sort_program(program)?;

    for module_id in compile_sequence {
        let module = program.get_module(module_id).unwrap();
        let klib_deps: Vec<PathBuf> = std::iter::once(stdlib_file.to_path_buf())
            .chain(program.dependencies_of(module.id).map(|d| {
                modules_klib_output_files
                    .get(d.name.as_str())
                    .unwrap()
                    .clone()
            }))
            .collect();
        let module_source_files = source_files_by_modules.get(&module.name).unwrap();

        let mut module_klib_response = compile_module_klib(
            &mut *compiler_executor,
            &module.name,
            klib_deps,
            module_source_files.as_slice(),
        )?;

        let exit_code = module_klib_response.exit_code;
        if exit_code == 0 {
            module_klib_response.artifact =
                modules_klib_output_files.get(module.name.as_str()).cloned();
        }
        klib_response.insert(module.name.clone(), module_klib_response);

        if exit_code != 0 {
            return Ok(klib_response);
        }
    }

    Ok(klib_response)
}

/// The user's args for `stage`, or none when the map has no entry.
pub fn custom_stage_args_for<'a>(
    custom_args: &'a BTreeMap<CompilerPhase, Vec<String>>,
    stage: &CompilerPhase,
) -> &'a [String] {
    custom_args.get(stage).map_or(&[], Vec::as_slice)
}
