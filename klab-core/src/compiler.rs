use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compiler {
    KtToJsKlib,
    KlibToJs,
}

pub trait CompilerExecutor {
    fn compile(
        &self,
        request: CompileRequest,
    ) -> impl Future<Output = Result<CompileResponse, String>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineResponse {
    pub klib: CompileResponse,
    pub js: Option<CompileResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileRequest {
    pub compiler: Compiler,
    pub compiler_version: Option<String>,
    pub args: Vec<String>,
    pub cwd: String,
    pub inputs: Vec<String>,
    pub output_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileResponse {
    pub exit_code: i32,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub stdout: String,
    pub time_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerDiagnostic {
    pub severity: i32,
    pub message: String,
    pub location: Option<DiagnosticLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticLocation {
    pub path: PathBuf,
    pub line: i32,
    pub column: i32,
    pub line_end: i32,
    pub column_end: i32,
    pub line_content: Option<String>,
}

fn build_request(
    stage: Compiler,
    inputs: &[PathBuf],
    output_dir: &Path,
    extra_args: Vec<String>,
) -> CompileRequest {
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| ".".to_string());

    CompileRequest {
        compiler: stage,
        compiler_version: None,
        args: extra_args,
        cwd,
        inputs: inputs
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        output_dir: output_dir.to_string_lossy().to_string(),
    }
}

async fn compile_kt_to_js_klib(
    compiler_executor: &impl CompilerExecutor,
    sources: &[PathBuf],
    klib_dir: &Path,
) -> Result<CompileResponse, String> {
    let request = build_request(
        Compiler::KtToJsKlib,
        sources,
        klib_dir,
        vec!["-ir-output-name".to_string(), "main".to_string()],
    );

    let response = compiler_executor.compile(request).await?;

    Ok(CompileResponse::from(response))
}

async fn compile_klib_to_js(
    compiler_executor: &impl CompilerExecutor,
    klib_dir: &Path,
    js_dir: &Path,
) -> Result<CompileResponse, String> {
    let request = build_request(
        Compiler::KlibToJs,
        &[klib_dir.to_path_buf()],
        js_dir,
        vec!["-ir-output-name".to_string(), "main".to_string()],
    );

    let response = compiler_executor.compile(request).await?;

    Ok(CompileResponse::from(response))
}

pub async fn compile(
    compiler_executor: &impl CompilerExecutor,
    input_code: String,
    output_folder: PathBuf,
) -> Result<PipelineResponse, String> {
    if output_folder.exists() {
        clean_directory(&output_folder)
            .map_err(|e| format!("Can't clean output directory: {e}"))?;
    } else {
        create_directory(&output_folder)
            .map_err(|e| format!("Can't create output directory: {e}"))?;
    }

    let sources_dir = output_folder.join("sources");
    create_directory(&sources_dir).map_err(|e| format!("Can't create sources folder: {e}"))?;

    let build_dir = output_folder.join("build");
    let klib_dir = build_dir.join("klib");
    let js_dir = build_dir.join("js");
    create_directory(&klib_dir).map_err(|e| format!("Can't create klib folder: {e}"))?;
    create_directory(&js_dir).map_err(|e| format!("Can't create js folder: {e}"))?;

    let main_kt = sources_dir.join("main.kt");
    fs::write(&main_kt, &input_code).map_err(|e| format!("Can't write main.kt: {e}"))?;

    let klib_response = compile_kt_to_js_klib(compiler_executor, &[main_kt], &klib_dir).await?;

    let js_response = if klib_response.exit_code == 0 {
        Some(compile_klib_to_js(compiler_executor, &klib_dir, &js_dir).await?)
    } else {
        None
    };

    Ok(PipelineResponse {
        klib: klib_response,
        js: js_response,
    })
}

fn clean_directory(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn create_directory(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    /// Fake backend: records requests and answers with scripted exit codes, without a daemon.
    struct FakeExecutor {
        exit_codes: Vec<i32>,
        requests: Mutex<Vec<CompileRequest>>,
    }

    impl FakeExecutor {
        fn new(exit_codes: &[i32]) -> Self {
            Self {
                exit_codes: exit_codes.to_vec(),
                requests: Mutex::new(Vec::new()),
            }
        }
    }

    impl CompilerExecutor for FakeExecutor {
        async fn compile(&self, request: CompileRequest) -> Result<CompileResponse, String> {
            let mut requests = self.requests.lock().unwrap();
            let exit_code = self.exit_codes.get(requests.len()).copied().unwrap_or(0);
            requests.push(request);
            Ok(CompileResponse {
                exit_code,
                diagnostics: vec![],
                stdout: String::new(),
                time_ms: 0,
            })
        }
    }

    /// Minimal executor: the fake backend never suspends, so polling until ready is enough.
    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = pin!(future);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
                return output;
            }
        }
    }

    #[test]
    fn test_pipeline_runs_js_stage_after_successful_klib() {
        let out = std::env::temp_dir().join("klab_test_pipeline_success");
        let executor = FakeExecutor::new(&[0, 0]);

        let response = block_on(compile(&executor, "fun main() {}".to_string(), out.clone()))
            .expect("pipeline should succeed");

        assert_eq!(response.klib.exit_code, 0);
        assert!(response.js.is_some());
        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].compiler, Compiler::KtToJsKlib);
        assert_eq!(requests[1].compiler, Compiler::KlibToJs);
        assert_eq!(
            fs::read_to_string(out.join("sources/main.kt")).unwrap(),
            "fun main() {}"
        );

        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn test_pipeline_skips_js_stage_after_failed_klib() {
        let out = std::env::temp_dir().join("klab_test_pipeline_failure");
        let executor = FakeExecutor::new(&[1]);

        let response = block_on(compile(&executor, "fun main( {".to_string(), out.clone()))
            .expect("pipeline itself should not fail");

        assert_eq!(response.klib.exit_code, 1);
        assert!(response.js.is_none());
        assert_eq!(executor.requests.lock().unwrap().len(), 1);

        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn test_build_request_kt_to_js_klib() {
        let sources = vec![PathBuf::from("sources/main.kt")];
        let klib_dir = PathBuf::from("build/klib");
        let extra_args = vec!["-ir-output-name".to_string(), "main".to_string()];

        let req = build_request(
            Compiler::KtToJsKlib,
            &sources,
            &klib_dir,
            extra_args.clone(),
        );

        assert_eq!(req.compiler, Compiler::KtToJsKlib);
        assert_eq!(req.inputs, vec!["sources/main.kt"]);
        assert_eq!(req.output_dir, "build/klib");
        assert_eq!(req.args, extra_args);
        assert!(!req.cwd.is_empty());
    }

    #[test]
    fn test_build_request_klib_to_js() {
        let klib = vec![PathBuf::from("build/klib")];
        let js_dir = PathBuf::from("build/js");
        let extra_args = vec!["-ir-output-name".to_string(), "main".to_string()];

        let req = build_request(Compiler::KlibToJs, &klib, &js_dir, extra_args.clone());

        assert_eq!(req.compiler, Compiler::KlibToJs);
        assert_eq!(req.inputs, vec!["build/klib"]);
        assert_eq!(req.output_dir, "build/js");
        assert_eq!(req.args, extra_args);
        assert!(!req.cwd.is_empty());
    }

    #[test]
    fn test_clean_and_create_directories() {
        let temp_dir = std::env::temp_dir().join("klab_test_compiler_dirs");
        if temp_dir.exists() {
            fs::remove_dir_all(&temp_dir).unwrap();
        }

        create_directory(&temp_dir).unwrap();
        let sources_dir = temp_dir.join("sources");
        create_directory(&sources_dir).unwrap();
        let main_kt = sources_dir.join("main.kt");
        fs::write(&main_kt, "fun main() {}").unwrap();

        assert!(main_kt.exists());

        clean_directory(&temp_dir).unwrap();
        assert!(temp_dir.exists());
        assert!(!main_kt.exists());

        fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn test_pipeline_layout_preparation() {
        let temp_dir = std::env::temp_dir().join("klab_test_pipeline_layout");
        if temp_dir.exists() {
            fs::remove_dir_all(&temp_dir).unwrap();
        }

        let sources_dir = temp_dir.join("sources");
        let build_dir = temp_dir.join("build");
        let klib_dir = build_dir.join("klib");
        let js_dir = build_dir.join("js");

        create_directory(&sources_dir).unwrap();
        create_directory(&klib_dir).unwrap();
        create_directory(&js_dir).unwrap();

        let main_kt = sources_dir.join("main.kt");
        fs::write(&main_kt, "fun main() {}").unwrap();

        assert!(main_kt.exists());
        assert!(klib_dir.exists());
        assert!(js_dir.exists());

        fs::remove_dir_all(&temp_dir).unwrap();
    }
}
