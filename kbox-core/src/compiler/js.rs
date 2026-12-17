use std::collections::{BTreeMap, HashMap};
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Error, anyhow};

use super::compiler::{
    CompileRequest, CompilerExecutionResponse, CompilerExecutor, PipelinePhaseResponse,
    PipelineResponse, compile_klibs, custom_stage_args_for,
};
use super::env::CompilerEnvironment;
use super::target::CompilerTarget;
use crate::KotlinVersion;
use crate::compiler::compiler::CompilerPhase;
use crate::fs::{canonicalize, create_directory, path_to_str, prepare_dirs};
use crate::program::{parse_program, save_program_files};

/// Stages of the Kotlin/JS pipeline, in execution order.
///
pub fn js_pipeline() -> &'static [CompilerPhase] {
    &[CompilerPhase::Klib, CompilerPhase::Js]
}

/// `build/js/main.mjs` if it exists, else `build/js/main.js`.
pub fn js_entry_file(output_folder: &Path) -> Option<PathBuf> {
    let js_dir = output_folder.join("build/js");
    ["main.mjs", "main.js"]
        .iter()
        .map(|name| js_dir.join(name))
        .find(|path| path.is_file())
}

pub fn compile_js(
    compiler_executor: &mut impl CompilerExecutor,
    compiler_env: &CompilerEnvironment,
    input_code: String,
    output_folder: &Path,
    custom_args: &BTreeMap<CompilerPhase, Vec<String>>,
) -> Result<PipelineResponse, Error> {
    CompilerTarget::Js.ensure_supported(compiler_env)?;
    create_directory(output_folder)?;
    let output_folder = &canonicalize(output_folder)?;
    let sources_dir = &output_folder.join("sources");
    let klib_dir = output_folder.join("build/klib");
    let js_dir = &output_folder.join("build/js");

    prepare_dirs(&[output_folder, sources_dir, &klib_dir, js_dir])?;

    let program = parse_program(&mut input_code.as_bytes())?;
    let input_files_by_modules = save_program_files(sources_dir, &program)?;

    let modules_klib_output_files: HashMap<&str, PathBuf> = program
        .modules()
        .iter()
        .map(|m| (m.name.as_str(), klib_dir.join(format!("{}.klib", m.name))))
        .collect();

    let klib_modules = compile_klibs(
        compiler_executor,
        compiler_env.js_stdlib_file(),
        &program,
        &input_files_by_modules,
        &modules_klib_output_files,
        |executor, module_name, klib_deps, sources| {
            compile_js_phase1(
                executor,
                compiler_env.version().as_ref(),
                module_name,
                klib_deps,
                sources,
                &klib_dir,
                custom_stage_args_for(custom_args, &CompilerPhase::Klib),
            )
        },
    )?;

    if klib_modules
        .values()
        .any(|response| response.exit_code != 0)
    {
        return Ok(PipelineResponse {
            phases: vec![PipelinePhaseResponse {
                name: CompilerPhase::Klib,
                modules_response: klib_modules,
            }],
        });
    }

    let main_module = program.get_module_by_name("main").unwrap();
    let main_klib_file = modules_klib_output_files.get("main").unwrap();

    let main_klib_deps: Vec<PathBuf> = std::iter::once(compiler_env.js_stdlib_file().to_path_buf())
        .chain(program.dependencies_of(main_module.id).map(|d| {
            modules_klib_output_files
                .get(d.name.as_str())
                .unwrap()
                .clone()
        }))
        .collect();

    let mut js_response = compile_js_phase2(
        &mut *compiler_executor,
        &main_module.name,
        main_klib_file,
        main_klib_deps,
        js_dir,
        custom_stage_args_for(custom_args, &CompilerPhase::Js),
    )?;

    if js_response.exit_code == 0 {
        js_response.artifact = js_entry_file(output_folder);
    }

    Ok(PipelineResponse {
        phases: vec![
            PipelinePhaseResponse {
                name: CompilerPhase::Klib,
                modules_response: klib_modules,
            },
            PipelinePhaseResponse {
                name: CompilerPhase::Js,
                modules_response: HashMap::from([(main_module.name.clone(), js_response)]),
            },
        ],
    })
}

fn compile_js_phase1(
    compiler_executor: &mut impl CompilerExecutor,
    compiler_version: Option<&KotlinVersion>,
    module_name: &str,
    klib_deps: Vec<PathBuf>,
    module_source_files: &[PathBuf],
    klib_out_dir: &Path,
    custom_args: &[String],
) -> Result<CompilerExecutionResponse, Error> {
    let klib_out_dir_str = path_to_str(klib_out_dir)?;
    let klib_deps_joined = env::join_paths(&klib_deps)?
        .into_string()
        .map_err(|bad| anyhow!("path is not valid UTF-8: {bad:?}"))?;

    let mut args = Vec::new();
    for source in module_source_files {
        args.push(path_to_str(source)?.to_string());
    }

    // The packed klib is produced by default since 2.4.21 and the flag is deprecated, so pass it
    // only to older compilers; keep it for unknown versions, where dropping it could break them.
    if compiler_version.is_none_or(|v| !v.is_at_least((2, 4, 21))) {
        args.push("-Xir-produce-klib-file".into())
    }

    args.extend(
        [
            "-libraries",
            klib_deps_joined.as_str(),
            "-ir-output-dir",
            klib_out_dir_str,
            "-ir-output-name",
            module_name,
        ]
        .map(String::from),
    );
    args.extend(custom_args.iter().cloned());

    compiler_executor.compile(CompileRequest {
        compiler_target: CompilerTarget::Js,
        args,
    })
}

fn compile_js_phase2(
    compiler_executor: &mut impl CompilerExecutor,
    module_name: &str,
    module_klib_file: &Path,
    klib_deps: Vec<PathBuf>,
    js_out_dir: &Path,
    custom_args: &[String],
) -> Result<CompilerExecutionResponse, Error> {
    let klib_str = path_to_str(module_klib_file)?;
    let js_out_dir_str = path_to_str(js_out_dir)?;

    let klib_deps_joined = env::join_paths(&klib_deps)?
        .into_string()
        .map_err(|bad| anyhow!("path is not valid UTF-8: {bad:?}"))?;

    let mut args = vec![
        "-Xir-produce-js".to_string(),
        format!("-Xinclude={klib_str}"),
        "-libraries".to_string(),
        klib_deps_joined,
        "-ir-output-dir".to_string(),
        js_out_dir_str.to_string(),
        "-ir-output-name".to_string(),
        module_name.to_string(),
    ];
    args.extend(custom_args.iter().cloned());

    compiler_executor.compile(CompileRequest {
        compiler_target: CompilerTarget::Js,
        args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Mutex;
    use tempfile::tempdir;

    /// Fake backend: records requests and answers with scripted exit codes, without a session runner.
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
        fn compile(&mut self, request: CompileRequest) -> Result<CompilerExecutionResponse, Error> {
            let mut requests = self.requests.lock().unwrap();
            let exit_code = self.exit_codes.get(requests.len()).copied().unwrap_or(0);
            requests.push(request);
            Ok(CompilerExecutionResponse {
                exit_code,
                diagnostics: vec![],
                stdout: String::new(),
                time_ms: 0,
                artifact: None,
            })
        }
    }

    /// Fake backend that also writes the file each request would produce: `<-ir-output-name>.<ext>`
    /// in `-ir-output-dir`, with `ext` = `klib` for phase 1 and `phase2_ext` for phase 2.
    struct WritingExecutor {
        phase2_ext: &'static str,
    }

    impl CompilerExecutor for WritingExecutor {
        fn compile(&mut self, request: CompileRequest) -> Result<CompilerExecutionResponse, Error> {
            let value_of = |flag: &str| {
                let ix = request.args.iter().position(|arg| arg == flag).unwrap();
                request.args[ix + 1].clone()
            };
            let ext = if request
                .args
                .iter()
                .any(|arg| arg == "-Xir-produce-klib-file")
            {
                "klib"
            } else {
                self.phase2_ext
            };
            let file = PathBuf::from(value_of("-ir-output-dir"))
                .join(format!("{}.{ext}", value_of("-ir-output-name")));
            fs::write(&file, "").unwrap();
            Ok(CompilerExecutionResponse {
                exit_code: 0,
                diagnostics: vec![],
                stdout: String::new(),
                time_ms: 0,
                artifact: None,
            })
        }
    }

    fn test_compiler_env() -> CompilerEnvironment {
        CompilerEnvironment::new(
            vec![
                PathBuf::from("/kotlinc/lib/kotlin-compiler.jar"),
                PathBuf::from("/kotlinc/lib/kotlin-stdlib.jar"),
            ],
            PathBuf::from("/kotlinc/lib/kotlin-stdlib.klib"),
            PathBuf::from("/kotlinc/lib/kotlin-stdlib-wasm-js.klib"),
            PathBuf::from("/kotlinc/lib/kotlin-stdlib-wasm-wasi.klib"),
        )
    }

    /// The run directory as `compile_js` hands it to the compiler: canonical.
    fn expected_output_dir(output_folder: &Path) -> PathBuf {
        canonicalize(output_folder).expect("canonical output directory")
    }

    fn expected_klib_dir(output_folder: &Path) -> PathBuf {
        expected_output_dir(output_folder).join("build/klib")
    }

    #[test]
    fn test_pipeline_runs_js_stage_after_successful_klib() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0]);

        let response = compile_js(
            &mut executor,
            &env,
            "fun main() {}".to_string(),
            out,
            &BTreeMap::new(),
        )
        .expect("pipeline should succeed");

        assert_eq!(response.phases.len(), 2);
        assert_eq!(response.phases[0].name, CompilerPhase::Klib);
        assert_eq!(response.phases[0].modules_response["main"].exit_code, 0);
        assert_eq!(response.phases[1].name, CompilerPhase::Js);

        let out_dir = expected_output_dir(out);
        let main_kt = out_dir.join("sources/main/main.kt");
        let klib_dir = expected_klib_dir(out);
        let main_klib_file = klib_dir.join("main.klib");
        let js_dir = out_dir.join("build/js");
        let expected_phase2_libraries = env.js_stdlib_file().to_string_lossy().to_string();

        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);

        assert_eq!(requests[0].compiler_target, CompilerTarget::Js);
        assert_eq!(
            requests[0].args,
            vec![
                main_kt.to_string_lossy().to_string(),
                "-Xir-produce-klib-file".to_string(),
                "-libraries".to_string(),
                "/kotlinc/lib/kotlin-stdlib.klib".to_string(),
                "-ir-output-dir".to_string(),
                klib_dir.to_string_lossy().to_string(),
                "-ir-output-name".to_string(),
                "main".to_string(),
            ]
        );

        assert_eq!(requests[1].compiler_target, CompilerTarget::Js);
        assert_eq!(
            requests[1].args,
            vec![
                "-Xir-produce-js".to_string(),
                format!("-Xinclude={}", main_klib_file.to_string_lossy()),
                "-libraries".to_string(),
                expected_phase2_libraries,
                "-ir-output-dir".to_string(),
                js_dir.to_string_lossy().to_string(),
                "-ir-output-name".to_string(),
                "main".to_string(),
            ]
        );

        assert_eq!(fs::read_to_string(&main_kt).unwrap(), "fun main() {}");
    }

    #[cfg(unix)]
    #[test]
    fn test_pipeline_uses_canonical_klib_paths_through_symlinked_parent() {
        use std::os::unix::fs::symlink;

        let dir = tempdir().expect("tempdir");
        let alias_root = dir.path().join("alias");
        symlink(dir.path(), &alias_root).expect("symlink output parent");
        let out = alias_root.join("output");
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0]);

        compile_js(
            &mut executor,
            &env,
            "fun main() {}".to_string(),
            &out,
            &BTreeMap::new(),
        )
        .expect("pipeline should succeed");

        let canonical_klib_dir = fs::canonicalize(dir.path().join("output/build/klib"))
            .expect("canonical klib directory");
        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].args[5],
            canonical_klib_dir.to_string_lossy().to_string()
        );
        assert_eq!(
            requests[1].args[1],
            format!("-Xinclude={}/main.klib", canonical_klib_dir.display())
        );
    }

    #[test]
    fn test_pipeline_passes_per_stage_custom_args() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0]);
        let mut custom_args = BTreeMap::new();
        custom_args.insert(CompilerPhase::Klib, vec!["-nowarn".to_string()]);
        custom_args.insert(CompilerPhase::Js, vec!["-Xjs-strict".to_string()]);

        let response = compile_js(
            &mut executor,
            &env,
            "fun main() {}".to_string(),
            out,
            &custom_args,
        )
        .expect("pipeline should succeed");

        assert_eq!(response.phases[0].modules_response["main"].exit_code, 0);

        let out_dir = expected_output_dir(out);
        let main_kt = out_dir.join("sources/main/main.kt");
        let klib_dir = expected_klib_dir(out);
        let main_klib_file = klib_dir.join("main.klib");
        let js_dir = out_dir.join("build/js");
        let expected_phase2_libraries = env.js_stdlib_file().to_string_lossy().to_string();

        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].args,
            vec![
                main_kt.to_string_lossy().to_string(),
                "-Xir-produce-klib-file".to_string(),
                "-libraries".to_string(),
                "/kotlinc/lib/kotlin-stdlib.klib".to_string(),
                "-ir-output-dir".to_string(),
                klib_dir.to_string_lossy().to_string(),
                "-ir-output-name".to_string(),
                "main".to_string(),
                "-nowarn".to_string(),
            ]
        );
        assert_eq!(
            requests[1].args,
            vec![
                "-Xir-produce-js".to_string(),
                format!("-Xinclude={}", main_klib_file.to_string_lossy()),
                "-libraries".to_string(),
                expected_phase2_libraries,
                "-ir-output-dir".to_string(),
                js_dir.to_string_lossy().to_string(),
                "-ir-output-name".to_string(),
                "main".to_string(),
                "-Xjs-strict".to_string(),
            ]
        );
    }

    #[test]
    fn test_pipeline_phase1_includes_all_multifile_source_paths_in_args() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0]);
        let code =
            "// FILE: a.kt\nval answer = 42\n// FILE: b.kt\nfun main() { println(answer) }\n";

        compile_js(&mut executor, &env, code.to_string(), out, &BTreeMap::new())
            .expect("pipeline should succeed");

        let out_dir = expected_output_dir(out);
        let a_kt = out_dir.join("sources/main/a.kt");
        let b_kt = out_dir.join("sources/main/b.kt");
        let klib_dir = expected_klib_dir(out);

        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].args,
            vec![
                a_kt.to_string_lossy().to_string(),
                b_kt.to_string_lossy().to_string(),
                "-Xir-produce-klib-file".to_string(),
                "-libraries".to_string(),
                "/kotlinc/lib/kotlin-stdlib.klib".to_string(),
                "-ir-output-dir".to_string(),
                klib_dir.to_string_lossy().to_string(),
                "-ir-output-name".to_string(),
                "main".to_string(),
            ]
        );
    }

    #[test]
    fn test_pipeline_phase2_joins_libraries_with_os_path_separator() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0, 0]);

        let code = "\
// MODULE: utils
// FILE: a.kt
val answer = 42
// MODULE: main(utils)
// FILE: b.kt
fun main() { println(answer) }
";
        compile_js(&mut executor, &env, code.to_string(), out, &BTreeMap::new())
            .expect("pipeline should succeed");

        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);

        let phase2_args = &requests[2].args;
        let libraries_idx = phase2_args
            .iter()
            .position(|arg| arg == "-libraries")
            .expect("-libraries flag should be present");
        let libraries_value = &phase2_args[libraries_idx + 1];

        let split: Vec<PathBuf> = std::env::split_paths(libraries_value).collect();
        assert_eq!(
            split,
            vec![
                env.js_stdlib_file().clone(),
                expected_klib_dir(out).join("utils.klib")
            ]
        );
    }

    #[test]
    fn test_pipeline_phase1_passes_dependency_klibs_in_libraries() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 0, 0]);

        let code = "\
// MODULE: utils
// FILE: a.kt
val answer = 42
// MODULE: main(utils)
// FILE: b.kt
fun main() { println(answer) }
";
        compile_js(&mut executor, &env, code.to_string(), out, &BTreeMap::new())
            .expect("pipeline should succeed");

        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);

        let libraries_of = |request_ix: usize| -> Vec<PathBuf> {
            let args = &requests[request_ix].args;
            let libraries_idx = args
                .iter()
                .position(|arg| arg == "-libraries")
                .expect("-libraries flag should be present");
            std::env::split_paths(&args[libraries_idx + 1]).collect()
        };

        // A dependency-less module compiles against the stdlib alone…
        assert_eq!(libraries_of(0), vec![env.js_stdlib_file().clone()]);
        // …and a dependent module also links its dependency's klib.
        assert_eq!(
            libraries_of(1),
            vec![
                env.js_stdlib_file().clone(),
                expected_klib_dir(out).join("utils.klib")
            ]
        );
    }

    #[test]
    fn test_pipeline_stops_at_first_failed_module() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[0, 1]);

        // A dependency chain forces the order: utils → math → main.
        let code = "\
// MODULE: utils
// FILE: a.kt
val answer = 42
// MODULE: math(utils)
// FILE: m.kt
fun square(x: Int) = x * x
// MODULE: main(math)
// FILE: main.kt
fun main() { println(square(answer)) }
";
        let response = compile_js(&mut executor, &env, code.to_string(), out, &BTreeMap::new())
            .expect("pipeline itself should not fail");

        assert_eq!(response.phases.len(), 1);
        let klib = &response.phases[0];
        assert_eq!(klib.name, CompilerPhase::Klib);
        assert_eq!(klib.modules_response.len(), 2);
        assert_eq!(klib.modules_response["utils"].exit_code, 0);
        assert_eq!(klib.modules_response["math"].exit_code, 1);
        assert!(!klib.modules_response.contains_key("main"));

        // The failed module's dependants never reach the compiler.
        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
    }

    #[test]
    fn test_pipeline_reports_klib_and_entry_file_artifacts() {
        let dir = tempdir().expect("tempdir");
        let env = test_compiler_env();
        let mut executor = WritingExecutor { phase2_ext: "mjs" };

        let response = compile_js(
            &mut executor,
            &env,
            "fun main() {}".to_string(),
            dir.path(),
            &BTreeMap::new(),
        )
        .expect("pipeline should succeed");

        let out_dir = expected_output_dir(dir.path());
        assert_eq!(
            response.phases[0].modules_response["main"].artifact,
            Some(out_dir.join("build/klib/main.klib"))
        );
        assert_eq!(
            response.phases[1].modules_response["main"].artifact,
            Some(out_dir.join("build/js/main.mjs"))
        );
    }

    #[test]
    fn test_failed_phase_has_no_artifact() {
        let dir = tempdir().expect("tempdir");
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[1]);

        let response = compile_js(
            &mut executor,
            &env,
            "fun main( {".to_string(),
            dir.path(),
            &BTreeMap::new(),
        )
        .expect("pipeline itself should not fail");

        assert_eq!(response.phases[0].modules_response["main"].artifact, None);
    }

    #[test]
    fn test_pipeline_rejects_a_compiler_below_the_supported_range() {
        let dir = tempdir().expect("tempdir");
        let env = test_compiler_env().with_build_version("1.9.24-release-822");
        let mut executor = FakeExecutor::new(&[]);

        let error = compile_js(
            &mut executor,
            &env,
            "fun main() {}".to_string(),
            dir.path(),
            &BTreeMap::new(),
        )
        .expect_err("an unsupported compiler must fail the pipeline");

        assert!(error.to_string().contains("kbox supports"), "{error}");
        assert!(executor.requests.lock().unwrap().is_empty());
        assert!(!dir.path().join("sources").exists());
    }

    #[test]
    fn js_pipeline_lists_the_js_stages_in_execution_order() {
        assert_eq!(js_pipeline(), &[CompilerPhase::Klib, CompilerPhase::Js]);
    }

    #[test]
    fn js_entry_file_prefers_mjs_over_js() {
        let dir = tempdir().expect("tempdir");
        let js_dir = dir.path().join("build/js");
        std::fs::create_dir_all(&js_dir).expect("js dir");
        std::fs::write(js_dir.join("main.js"), "").expect("js");
        std::fs::write(js_dir.join("main.mjs"), "").expect("mjs");

        assert_eq!(js_entry_file(dir.path()), Some(js_dir.join("main.mjs")));
    }

    #[test]
    fn js_entry_file_falls_back_to_js() {
        let dir = tempdir().expect("tempdir");
        let js_dir = dir.path().join("build/js");
        std::fs::create_dir_all(&js_dir).expect("js dir");
        std::fs::write(js_dir.join("main.js"), "").expect("js");

        assert_eq!(js_entry_file(dir.path()), Some(js_dir.join("main.js")));
    }

    #[test]
    fn js_entry_file_is_none_without_output() {
        let dir = tempdir().expect("tempdir");

        assert_eq!(js_entry_file(dir.path()), None);
    }

    #[test]
    fn test_pipeline_skips_js_stage_after_failed_klib() {
        let dir = tempdir().expect("tempdir");
        let out = dir.path();
        let env = test_compiler_env();
        let mut executor = FakeExecutor::new(&[1]);

        let response = compile_js(
            &mut executor,
            &env,
            "fun main( {".to_string(),
            out,
            &BTreeMap::new(),
        )
        .expect("pipeline itself should not fail");

        assert_eq!(response.phases.len(), 1);
        assert_eq!(response.phases[0].name, CompilerPhase::Klib);
        assert_eq!(response.phases[0].modules_response["main"].exit_code, 1);
        let requests = executor.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].compiler_target, CompilerTarget::Js);
    }

    #[test]
    fn phase1_passes_the_klib_flag_to_compilers_older_than_2_4_21() {
        let mut executor = FakeExecutor::new(&[0]);
        let version = KotlinVersion::from_build("2.4.20-release-1").expect("version");

        compile_js_phase1(
            &mut executor,
            Some(&version),
            "main",
            Vec::new(),
            &[],
            Path::new("klib"),
            &[],
        )
        .expect("phase 1 compiles");

        let requests = executor.requests.lock().unwrap();
        assert!(
            requests[0]
                .args
                .iter()
                .any(|arg| arg == "-Xir-produce-klib-file")
        );
    }

    #[test]
    fn phase1_drops_the_klib_flag_since_2_4_21() {
        let mut executor = FakeExecutor::new(&[0]);
        let version = KotlinVersion::from_build("2.4.21-release-1").expect("version");

        compile_js_phase1(
            &mut executor,
            Some(&version),
            "main",
            Vec::new(),
            &[],
            Path::new("klib"),
            &[],
        )
        .expect("phase 1 compiles");

        let requests = executor.requests.lock().unwrap();
        assert!(
            !requests[0]
                .args
                .iter()
                .any(|arg| arg == "-Xir-produce-klib-file")
        );
    }

    #[test]
    fn phase1_keeps_the_klib_flag_when_the_version_is_unknown() {
        let mut executor = FakeExecutor::new(&[0]);

        compile_js_phase1(
            &mut executor,
            None,
            "main",
            Vec::new(),
            &[],
            Path::new("klib"),
            &[],
        )
        .expect("phase 1 compiles");

        let requests = executor.requests.lock().unwrap();
        assert!(
            requests[0]
                .args
                .iter()
                .any(|arg| arg == "-Xir-produce-klib-file")
        );
    }
}
