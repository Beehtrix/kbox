use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tonic::transport::Channel;

use crate::env::KLAB_DAEMON_PORT;
use crate::paths::{self, current_exe_dir, daemon_binary_name, daemon_install_dir};
use crate::proto::daemon_service_client::DaemonServiceClient;

pub const DEFAULT_PORT: u16 = 50051;
pub const DEFAULT_STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub enum DaemonError {
    BinaryNotFound(String),
    SpawnFailed(std::io::Error),
    ProcessTerminated(String),
    TimeoutWaitingForPort { port: u16, timeout: Duration },
    TransportError(tonic::transport::Error),
    InvalidUri(tonic::codegen::http::uri::InvalidUri),
    IoError(std::io::Error),
}

impl std::fmt::Display for DaemonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DaemonError::BinaryNotFound(msg) => {
                write!(f, "{}", msg)
            }
            DaemonError::SpawnFailed(err) => {
                write!(f, "Failed to spawn klab-daemon process: {}", err)
            }
            DaemonError::ProcessTerminated(msg) => {
                write!(f, "Daemon process terminated unexpectedly: {}", msg)
            }
            DaemonError::TimeoutWaitingForPort { port, timeout } => {
                let log_path = resolve_log_path();
                let log_tail = read_log_tail(&log_path);
                write!(
                    f,
                    "Timed out after {:?} waiting for klab-daemon to start on port {} (log at {}):\n{}",
                    timeout,
                    port,
                    log_path.display(),
                    log_tail
                )
            }
            DaemonError::TransportError(err) => {
                write!(f, "gRPC transport error connecting to klab-daemon: {}", err)
            }
            DaemonError::InvalidUri(err) => {
                write!(f, "Invalid daemon URI: {}", err)
            }
            DaemonError::IoError(err) => {
                write!(f, "I/O error: {}", err)
            }
        }
    }
}

impl std::error::Error for DaemonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DaemonError::SpawnFailed(err) | DaemonError::IoError(err) => Some(err),
            DaemonError::TransportError(err) => Some(err),
            DaemonError::InvalidUri(err) => Some(err),
            _ => None,
        }
    }
}

impl From<tonic::codegen::http::uri::InvalidUri> for DaemonError {
    fn from(err: tonic::codegen::http::uri::InvalidUri) -> Self {
        DaemonError::InvalidUri(err)
    }
}

impl From<tonic::transport::Error> for DaemonError {
    fn from(err: tonic::transport::Error) -> Self {
        DaemonError::TransportError(err)
    }
}

impl From<std::io::Error> for DaemonError {
    fn from(err: std::io::Error) -> Self {
        DaemonError::IoError(err)
    }
}

/// Simple daemon manager that spawns a new daemon on start and shuts it down on stop
pub struct DaemonHandle {
    child: Child,
    pub port: u16,
}

pub struct DaemonConnection {
    pub handle: DaemonHandle,
    pub client: DaemonServiceClient<Channel>,
}

impl DaemonHandle {
    /// Spawn a new daemon and wait for it to be ready
    pub async fn spawn(custom_port: Option<u16>) -> Result<DaemonConnection, DaemonError> {
        let port = resolve_port(custom_port);
        let endpoint_str = format!("http://127.0.0.1:{}", port);

        // Spawn the daemon process
        let mut child = spawn_daemon(port)?;

        // Wait for the daemon to be ready
        let start = Instant::now();
        while start.elapsed() < DEFAULT_STARTUP_TIMEOUT {
            // Check if child exited prematurely
            if let Ok(Some(status)) = child.try_wait() {
                let log_path = resolve_log_path();
                let log_tail = read_log_tail(&log_path);
                return Err(DaemonError::ProcessTerminated(format!(
                    "exit code {:?} (log at {}):\n{}",
                    status.code(),
                    log_path.display(),
                    log_tail
                )));
            }

            // Check if port is open
            if is_port_open(port) {
                let channel = Channel::from_shared(endpoint_str)?.connect().await?;
                let client = DaemonServiceClient::new(channel);
                return Ok(DaemonConnection {
                    client,
                    handle: Self { child, port },
                });
            }

            tokio::time::sleep(DEFAULT_POLL_INTERVAL).await;
        }

        Err(DaemonError::TimeoutWaitingForPort {
            port,
            timeout: DEFAULT_STARTUP_TIMEOUT,
        })
    }
}

impl Drop for DaemonHandle {
    fn drop(&mut self) {
        // Kill the daemon process when the handle is dropped
        if let Err(e) = self.child.kill() {
            eprintln!("Failed to kill daemon process: {}", e);
        }
        if let Err(e) = self.child.wait() {
            eprintln!("Failed to wait for daemon process: {}", e);
        }
    }
}

/// Resolves the effective daemon port.
fn resolve_port(custom_port: Option<u16>) -> u16 {
    if let Some(port) = custom_port {
        return port;
    }

    if let Some(port) = std::env::var(KLAB_DAEMON_PORT)
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return port;
    }

    DEFAULT_PORT
}

/// Check if a TCP port is active and accepting connections.
fn is_port_open(port: u16) -> bool {
    use std::net::{SocketAddr, TcpStream};
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(50)).is_ok()
}

/// Locates the daemon executable.
pub fn resolve_binary() -> Result<PathBuf, DaemonError> {
    use crate::env::KLAB_DAEMON_BIN;

    // 1. Explicit environment override
    if let Ok(env_path) =
        std::env::var(KLAB_DAEMON_BIN).or_else(|_| std::env::var("KLAB_DAEMON_PATH"))
    {
        let path = PathBuf::from(env_path);
        if path.exists() {
            return Ok(path);
        }
    }

    // 2. Compile-time discovered development binary from build.rs
    if let Some(compiled_bin) = option_env!("KLAB_COMPILED_DAEMON_BIN") {
        let path = PathBuf::from(compiled_bin);
        if path.exists() {
            return Ok(path);
        }
    }

    // 3. Fallback relative to compile-time manifest dir
    let bin_name = daemon_binary_name();
    let manifest_relative = daemon_install_dir().join(bin_name);
    if manifest_relative.exists() {
        return Ok(manifest_relative);
    }

    // 4. Co-located with current executable (for production packaging)
    if let Some(exe_dir) = current_exe_dir() {
        let local_bin = exe_dir.join(bin_name);
        if local_bin.exists() {
            return Ok(local_bin);
        }
    }

    Err(DaemonError::BinaryNotFound(format!(
        "klab-daemon binary not found. Set {} or run 'cargo build' / './gradlew installDist' in klab-daemon.",
        KLAB_DAEMON_BIN
    )))
}

/// Resolves the file path where daemon stdout and stderr should be written.
fn resolve_log_path() -> PathBuf {
    paths::daemon_log_path()
}

/// Reads the last lines of the log file for diagnostic messages when startup fails.
fn read_log_tail(log_path: &Path) -> String {
    match std::fs::read_to_string(log_path) {
        Ok(content) if !content.trim().is_empty() => {
            let lines: Vec<&str> = content.lines().collect();
            let start = lines.len().saturating_sub(25);
            lines[start..].join("\n")
        }
        Ok(_) => "<log file is empty>".to_string(),
        Err(e) => format!("<could not read log file: {}>", e),
    }
}

/// Spawns the daemon process in the background, redirecting stdout and stderr to the log file.
fn spawn_daemon(port: u16) -> Result<Child, DaemonError> {
    let log_path = resolve_log_path();
    spawn_with_log(port, &log_path)
}

/// Spawns the daemon process in the background with stdout and stderr redirected to the given log file.
fn spawn_with_log(port: u16, log_path: &Path) -> Result<Child, DaemonError> {
    let bin_path = resolve_binary()?;

    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    let err_file = log_file.try_clone()?;

    let mut cmd = Command::new(&bin_path);
    cmd.arg("--port")
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(err_file));

    cmd.spawn().map_err(DaemonError::SpawnFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn test_resolve_port() {
        assert_eq!(resolve_port(Some(54321)), 54321);
        assert_eq!(resolve_port(None), DEFAULT_PORT);
    }

    #[test]
    fn test_resolve_log_path() {
        let log_path = resolve_log_path();
        assert!(
            log_path.ends_with("daemon.log"),
            "Log path should end with daemon.log, got: {:?}",
            log_path
        );
    }

    #[test]
    fn test_spawn_with_custom_log() {
        let temp_dir = std::env::temp_dir().join(format!("klab-test-{}", std::process::id()));
        let log_file = temp_dir.join("test_daemon.log");

        let port = 59999;
        let spawn_res = spawn_with_log(port, &log_file);
        if let Ok(mut child) = spawn_res {
            let _ = child.kill();
            let _ = child.wait();
            assert!(log_file.exists(), "Log file should have been created");
        }
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_is_port_open() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("Failed to bind ephemeral port");
        let port = listener.local_addr().unwrap().port();

        assert!(is_port_open(port));

        drop(listener);

        assert!(!is_port_open(port));
    }

    #[test]
    fn test_resolve_binary() {
        let binary_res = resolve_binary();
        assert!(
            binary_res.is_ok(),
            "resolve_binary should succeed in workspace: {:?}",
            binary_res
        );
        let binary_path = binary_res.unwrap();
        assert!(binary_path.exists(), "binary must exist");
    }
}
