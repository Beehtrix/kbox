use kbox_core::compiler::wasm::wasm_pipeline;
use kbox_core::{CompilerPhase, CompilerTarget, js_pipeline};

/// Parses args-editor text into compiler arguments: one argument per
/// non-empty line, trimmed.
pub fn parse_args(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Presentation label of a pipeline stage.
pub fn stage_label(stage: CompilerPhase) -> &'static str {
    match stage {
        CompilerPhase::JsPhase1 => "Kotlin → JS klib",
        CompilerPhase::JsPhase2 => "Klib → JS",
        CompilerPhase::WasmPhase1 => "Kotlin → Wasm Klib",
        CompilerPhase::WasmPhase2 => "Klib → Wasm",
    }
}

/// Every stage with an args editor, across all targets' pipelines.
pub fn all_stages() -> impl Iterator<Item = CompilerPhase> {
    js_pipeline().iter().chain(wasm_pipeline()).copied()
}

/// The stages whose args editors apply to `target`. `None` (before the startup pick) is JS.
pub fn target_stages(target: Option<CompilerTarget>) -> &'static [CompilerPhase] {
    match target {
        None | Some(CompilerTarget::Js) => js_pipeline(),
        Some(CompilerTarget::WasmJs | CompilerTarget::WasmWasi) => wasm_pipeline(),
        Some(CompilerTarget::Jvm) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_empty_text_yields_no_args() {
        assert!(parse_args("").is_empty());
        assert!(parse_args("\n\n").is_empty());
    }

    #[test]
    fn parse_args_trims_and_skips_blank_lines() {
        assert_eq!(
            parse_args("  -nowarn  \n\n\t-Xjs-strict\t\n   \nplain\n"),
            vec!["-nowarn", "-Xjs-strict", "plain"]
        );
    }

    #[test]
    fn every_pipeline_stage_has_a_distinct_label() {
        let mut labels: Vec<&str> = all_stages().map(stage_label).collect();
        assert!(labels.iter().all(|label| !label.is_empty()));
        let count = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), count);
    }

    #[test]
    fn target_stages_follow_the_selected_target() {
        assert_eq!(target_stages(None), js_pipeline());
        assert_eq!(target_stages(Some(CompilerTarget::Js)), js_pipeline());
        assert_eq!(target_stages(Some(CompilerTarget::WasmJs)), wasm_pipeline());
        assert_eq!(
            target_stages(Some(CompilerTarget::WasmWasi)),
            wasm_pipeline()
        );
    }

    #[test]
    fn every_target_stage_has_an_editor() {
        let editors: Vec<CompilerPhase> = all_stages().collect();
        for target in [
            CompilerTarget::Js,
            CompilerTarget::WasmJs,
            CompilerTarget::WasmWasi,
        ] {
            for stage in target_stages(Some(target)) {
                assert!(editors.contains(stage), "{stage:?} has no editor");
            }
        }
    }
}
