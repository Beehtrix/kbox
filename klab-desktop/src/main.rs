use clap::{Parser, Subcommand};
use klab_core::daemon::DaemonHandle;
use klab_core::env::KLAB_DAEMON_PORT;
use klab_core::proto::LogsRequest;

#[derive(Parser, Debug)]
#[command(name = "klab", version, about = "Local Kotlin/JS compiler lab")]
struct Cli {
    #[arg(
        short,
        long,
        env = KLAB_DAEMON_PORT,
        help = "Port of the klab-daemon gRPC server"
    )]
    port: Option<u16>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Ping/connect to daemon and report status
    DaemonStatus,
    Js,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::DaemonStatus) => {
            println!("Spawning klab-daemon...");
            let mut connection = DaemonHandle::spawn(cli.port).await?;
            println!("Connected to klab-daemon successfully.");
            let response = connection.client.subscribe_logs(LogsRequest {}).await;
            match response {
                Ok(_) => println!("Daemon service is healthy and responding to gRPC calls."),
                Err(e) => println!("Daemon connected, but request returned status: {}", e),
            }
        }
        Some(Commands::Js) => {}
        None => {
            println!("klab ready. Run `klab daemon-status` or `--help` for options.");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use klab_core::proto::*;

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
