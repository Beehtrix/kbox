mod ui;

use std::process::ExitCode;

use clap::Parser;
use klab_core::env::KLAB_DAEMON_PORT;

#[derive(Parser, Debug)]
#[command(
    name = "klab",
    version,
    about = "Local Kotlin/JS compiler lab. Opens the klab desktop workbench."
)]
struct Cli {
    #[arg(
        short,
        long,
        env = KLAB_DAEMON_PORT,
        help = "Port of the klab-daemon gRPC server"
    )]
    port: Option<u16>,

    /// Reserved: run a headless server for UI agents instead of opening a window (not implemented yet)
    #[arg(long)]
    headless: bool,
}

// Not `#[tokio::main]`: the GPUI application loop must own the main thread.
fn main() -> ExitCode {
    let cli = Cli::parse();

    if cli.headless {
        eprintln!(
            "error: `--headless` is reserved for a future headless server mode and is not implemented yet"
        );
        return ExitCode::from(2);
    }

    ui::run(cli.port);
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::{CommandFactory, Parser};
    use klab_core::proto::*;

    #[test]
    fn cli_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn no_arguments_opens_the_ui() {
        let cli = Cli::try_parse_from(["klab"]).unwrap();
        assert!(!cli.headless);
    }

    #[test]
    fn headless_flag_is_accepted() {
        let cli = Cli::try_parse_from(["klab", "--headless"]).unwrap();
        assert!(cli.headless);
    }

    #[test]
    fn subcommands_are_rejected() {
        for removed in ["ui", "daemon-status", "js"] {
            assert!(Cli::try_parse_from(["klab", removed]).is_err(), "{removed}");
        }
    }

    #[test]
    fn test_proto_structs() {
        let req = CompileRequest {
            compiler: Compiler::KtToJsKlib as i32,
            compiler_version: Some(compile_request::CompilerVersion::FromRelease(
                "2.1.0".to_string(),
            )),
            args: vec!["-Xir-produce-js".to_string()],
            cwd: "/tmp".to_string(),
            inputs: vec!["/tmp/main.kt".to_string()],
            output_dir: "/tmp/out".to_string(),
        };

        assert_eq!(req.cwd, "/tmp");
        assert_eq!(req.args, vec!["-Xir-produce-js"]);
        assert_eq!(req.inputs, vec!["/tmp/main.kt"]);
        assert_eq!(req.output_dir, "/tmp/out");
    }
}
