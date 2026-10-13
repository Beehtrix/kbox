#[allow(clippy::all)]
pub mod proto {
    tonic::include_proto!("dev.klab.daemon");
}

fn main() {
    println!("Hello, world!");
}

// Kotlin/JS Compiler Arguments Reference:
//
// Stage 1 (Source .kt -> .klib):
// fn collect_first_stage_kotlin_js_args(source_file: &Path, output_folder: &Path, stdlib_file: &Path) -> Vec<String> {
//     vec![
//         source_file.to_string_lossy().to_string(),
//         "-libraries".to_string(), stdlib_file.to_string_lossy().to_string(),
//         "-ir-output-dir".to_string(), output_folder.to_string_lossy().to_string(),
//         "-ir-output-name".to_string(), source_file.file_stem().unwrap().to_string_lossy().to_string(),
//     ]
// }
//
// Stage 2 (.klib -> .js):
// fn collect_second_stage_kotlin_js_args(source_klib: &Path, output_folder: &Path, stdlib_file: &Path) -> Vec<String> {
//     vec![
//         source_klib.to_string_lossy().to_string(),
//         "-Xir-produce-js".to_string(),
//         "-Xinclude".to_string(), source_klib.to_string_lossy().to_string(),
//         "-libraries".to_string(), stdlib_file.to_string_lossy().to_string(),
//         "-ir-output-dir".to_string(), output_folder.to_string_lossy().to_string(),
//         "-ir-output-name".to_string(), source_klib.file_stem().unwrap().to_string_lossy().to_string(),
//         "-Xir-module-name".to_string(), "exampleModule".to_string(),
//         "-Xoptimize-generated-js".to_string(),
//         "-Xir-dce".to_string(),
//     ]
// }

#[cfg(test)]
mod tests {
    use super::proto::*;

    #[test]
    fn test_proto_structs() {
        let req = CompileRequest {
            compiler: Some(compile_request::Compiler::ReleaseVersion(
                "2.1.0".to_string(),
            )),
            args: vec!["-Xir-produce-js".to_string()],
            cwd: "/tmp".to_string(),
        };

        assert_eq!(req.cwd, "/tmp");
        assert_eq!(req.args, vec!["-Xir-produce-js"]);
    }
}
