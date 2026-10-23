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
    let tokio_runtime = init_tokio_runtime();

    if cli.headless {
        eprintln!(
            "error: `--headless` is reserved for a future headless server mode and is not implemented yet"
        );
        return ExitCode::from(2);
    }

    ui::run(cli.port, tokio_runtime.handle().clone());
    ExitCode::SUCCESS
}

fn init_tokio_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Runtime::new().expect("tokio runtime")
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::{CommandFactory, Parser};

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
}
