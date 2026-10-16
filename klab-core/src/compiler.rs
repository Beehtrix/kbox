use crate::proto::daemon_service_client::DaemonServiceClient;
use std::path::{Path, PathBuf};
use std::{fs, io};
use tonic::transport::Channel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compiler {
    KtToJsKlib,
    KlibToJs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineResponse {
    pub klib: CompileResponse,
    pub js: Option<CompileResponse>,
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

impl From<crate::proto::DiagnosticLocation> for DiagnosticLocation {
    fn from(proto: crate::proto::DiagnosticLocation) -> Self {
        Self {
            path: PathBuf::from(proto.path),
            line: proto.line,
            column: proto.column,
            line_end: proto.line_end,
            column_end: proto.column_end,
            line_content: proto.line_content,
        }
    }
}

impl From<crate::proto::CompilerDiagnostic> for CompilerDiagnostic {
    fn from(proto: crate::proto::CompilerDiagnostic) -> Self {
        Self {
            severity: proto.severity,
            message: proto.message,
            location: proto.location.map(DiagnosticLocation::from),
        }
    }
}

impl From<crate::proto::CompileResponse> for CompileResponse {
    fn from(proto: crate::proto::CompileResponse) -> Self {
        Self {
            exit_code: proto.exit_code_value,
            diagnostics: proto
                .diagnostics
                .into_iter()
                .map(CompilerDiagnostic::from)
                .collect(),
            stdout: proto.stdout,
            time_ms: proto.time_ms,
        }
    }
}

fn build_request(
    stage: Compiler,
    inputs: &[PathBuf],
    output_dir: &Path,
    extra_args: Vec<String>,
) -> crate::proto::CompileRequest {
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| ".".to_string());

    let proto_compiler = match stage {
        Compiler::KtToJsKlib => crate::proto::Compiler::KtToJsKlib as i32,
        Compiler::KlibToJs => crate::proto::Compiler::KlibToJs as i32,
    };

    crate::proto::CompileRequest {
        compiler: proto_compiler,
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

pub async fn compile_kt_to_js_klib(
    sources: &[PathBuf],
    klib_dir: &Path,
    daemon_client: &mut DaemonServiceClient<Channel>,
) -> Result<CompileResponse, String> {
    let request = build_request(
        Compiler::KtToJsKlib,
        sources,
        klib_dir,
        vec!["-ir-output-name".to_string(), "main".to_string()],
    );

    let response = daemon_client
        .compile(request)
        .await
        .map_err(|e| e.to_string())?
        .into_inner();

    Ok(CompileResponse::from(response))
}

pub async fn compile_klib_to_js(
    klib_dir: &Path,
    js_dir: &Path,
    daemon_client: &mut DaemonServiceClient<Channel>,
) -> Result<CompileResponse, String> {
    let request = build_request(
        Compiler::KlibToJs,
        &[klib_dir.to_path_buf()],
        js_dir,
        vec!["-ir-output-name".to_string(), "main".to_string()],
    );

    let response = daemon_client
        .compile(request)
        .await
        .map_err(|e| e.to_string())?
        .into_inner();

    Ok(CompileResponse::from(response))
}

pub async fn compile(
    input_code: String,
    output_folder: PathBuf,
    daemon_client: &mut DaemonServiceClient<Channel>,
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

    let klib_response = compile_kt_to_js_klib(&[main_kt], &klib_dir, daemon_client).await?;

    let js_response = if klib_response.exit_code == 0 {
        Some(compile_klib_to_js(&klib_dir, &js_dir, daemon_client).await?)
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

    #[test]
    fn test_from_proto_compile_response() {
        let proto_response = crate::proto::CompileResponse {
            exit_code: "OK".to_string(),
            exit_code_value: 0,
            stdout: "Compilation success".to_string(),
            time_ms: 123,
            diagnostics: vec![crate::proto::CompilerDiagnostic {
                severity: 4,
                message: "Error message".to_string(),
                location: Some(crate::proto::DiagnosticLocation {
                    path: "sources/main.kt".to_string(),
                    line: 1,
                    column: 5,
                    line_end: 1,
                    column_end: 10,
                    line_content: Some("fun main()".to_string()),
                }),
            }],
        };

        let response = CompileResponse::from(proto_response);
        assert_eq!(response.exit_code, 0);
        assert_eq!(response.stdout, "Compilation success");
        assert_eq!(response.time_ms, 123);
        assert_eq!(response.diagnostics.len(), 1);

        let diag = &response.diagnostics[0];
        assert_eq!(diag.severity, 4);
        assert_eq!(diag.message, "Error message");

        let loc = diag.location.as_ref().unwrap();
        assert_eq!(loc.path, PathBuf::from("sources/main.kt"));
        assert_eq!(loc.line, 1);
        assert_eq!(loc.column, 5);
        assert_eq!(loc.line_end, 1);
        assert_eq!(loc.column_end, 10);
        assert_eq!(loc.line_content, Some("fun main()".to_string()));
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

        assert_eq!(req.compiler, crate::proto::Compiler::KtToJsKlib as i32);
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

        assert_eq!(req.compiler, crate::proto::Compiler::KlibToJs as i32);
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
