use clap::{Parser, Subcommand};
use klab::daemon::DaemonManager;
use klab::env::KLAB_DAEMON_PORT;
use klab::proto::LogsRequest;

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
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::DaemonStatus) => {
            println!("Connecting to klab-daemon (probing or spawning if necessary)...");
            let mut client = DaemonManager::connect_or_spawn(cli.port).await?;
            println!("Connected to klab-daemon successfully.");
            let response = client.subscribe_logs(LogsRequest {}).await;
            match response {
                Ok(_) => println!("Daemon service is healthy and responding to gRPC calls."),
                Err(e) => println!("Daemon connected, but request returned status: {}", e),
            }
        }
        None => {
            println!("klab ready. Run `klab daemon-status` or `--help` for options.");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use klab::proto::*;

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
