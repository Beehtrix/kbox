use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tonic::transport::Channel;

use crate::env::{KLAB_DAEMON_BIN, KLAB_DAEMON_LOG, KLAB_DAEMON_PORT};
use crate::proto::daemon_service_client::DaemonServiceClient;

pub const DEFAULT_PORT: u16 = 50051;
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_millis(50);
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
                let log_path = DaemonManager::resolve_log_path();
                write!(
                    f,
                    "Timed out after {:?} waiting for klab-daemon to start on port {} (check log at {})",
                    timeout,
                    port,
                    log_path.display()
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

pub struct DaemonManager;

impl DaemonManager {
    /// Resolves the effective daemon port.
    /// Hierarchy:
    /// 1. Explicitly provided `custom_port`
    /// 2. `KLAB_DAEMON_PORT` environment variable
    /// 3. Default port (50051)
    pub fn resolve_port(custom_port: Option<u16>) -> u16 {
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

    /// Fast probe to check if a TCP port is active and accepting connections.
    pub fn is_port_open(port: u16, timeout: Duration) -> bool {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        TcpStream::connect_timeout(&addr, timeout).is_ok()
    }

    /// Locates the daemon executable.
    /// Hierarchy:
    /// 1. `KLAB_DAEMON_BIN` environment variable (or `KLAB_DAEMON_PATH`) at runtime
    /// 2. Compile-time compiled daemon binary from `build.rs` (`KLAB_COMPILED_DAEMON_BIN`)
    /// 3. Fallback relative to compile-time manifest dir (`CARGO_MANIFEST_DIR`)
    /// 4. Co-located with current executable
    pub fn resolve_binary() -> Result<PathBuf, DaemonError> {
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
        let bin_name = if cfg!(windows) {
            "klab-daemon.bat"
        } else {
            "klab-daemon"
        };
        let manifest_relative = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../klab-daemon/build/install/klab-daemon/bin")
            .join(bin_name);
        if manifest_relative.exists() {
            return Ok(manifest_relative);
        }

        // 4. Co-located with current executable (for production packaging)
        if let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        {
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
    /// Hierarchy:
    /// 1. `KLAB_DAEMON_LOG` environment variable
    /// 2. `~/.cache/klab/daemon.log` (or system temporary directory if home is unavailable)
    pub fn resolve_log_path() -> PathBuf {
        if let Ok(path) = std::env::var(KLAB_DAEMON_LOG)
            && !path.trim().is_empty()
        {
            return PathBuf::from(path);
        }

        let base_dir = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .map(|h| PathBuf::from(h).join(".cache").join("klab"))
            .unwrap_or_else(|_| std::env::temp_dir().join("klab"));

        base_dir.join("daemon.log")
    }

    /// Spawns the daemon process in the background, redirecting stdout and stderr to the log file.
    pub fn spawn(port: u16) -> Result<Child, DaemonError> {
        let log_path = Self::resolve_log_path();
        Self::spawn_with_log(port, &log_path)
    }

    /// Spawns the daemon process in the background with stdout and stderr redirected to the given log file.
    pub fn spawn_with_log(port: u16, log_path: &Path) -> Result<Child, DaemonError> {
        let bin_path = Self::resolve_binary()?;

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

    /// Connects to an existing daemon or spawns one and waits until ready.
    pub async fn connect_or_spawn(
        custom_port: Option<u16>,
    ) -> Result<DaemonServiceClient<Channel>, DaemonError> {
        let (channel, _port) = Self::connect_or_spawn_channel(custom_port).await?;
        Ok(DaemonServiceClient::new(channel))
    }

    /// Connects to an existing daemon or spawns one and returns the connected gRPC Channel and port.
    pub async fn connect_or_spawn_channel(
        custom_port: Option<u16>,
    ) -> Result<(Channel, u16), DaemonError> {
        let port = Self::resolve_port(custom_port);
        let endpoint_str = format!("http://127.0.0.1:{}", port);

        // 1. Fast probe: is daemon already running?
        if Self::is_port_open(port, DEFAULT_PROBE_TIMEOUT) {
            let channel = Channel::from_shared(endpoint_str)?.connect().await?;
            return Ok((channel, port));
        }

        // 2. Daemon not running: spawn it in the background
        let mut child = Self::spawn(port)?;

        // 3. Poll until port opens or timeout is reached
        let start = Instant::now();
        while start.elapsed() < DEFAULT_STARTUP_TIMEOUT {
            // Check if child exited prematurely with an error
            if let Ok(Some(status)) = child.try_wait() {
                let log_path = Self::resolve_log_path();
                return Err(DaemonError::ProcessTerminated(format!(
                    "exit code {:?} (check log at {})",
                    status.code(),
                    log_path.display()
                )));
            }

            if Self::is_port_open(port, DEFAULT_PROBE_TIMEOUT) {
                let channel = Channel::from_shared(endpoint_str)?.connect().await?;
                return Ok((channel, port));
            }

            tokio::time::sleep(DEFAULT_POLL_INTERVAL).await;
        }

        Err(DaemonError::TimeoutWaitingForPort {
            port,
            timeout: DEFAULT_STARTUP_TIMEOUT,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn test_resolve_port() {
        assert_eq!(DaemonManager::resolve_port(Some(54321)), 54321);
        assert_eq!(DaemonManager::resolve_port(None), DEFAULT_PORT);
    }

    #[test]
    fn test_resolve_log_path() {
        let log_path = DaemonManager::resolve_log_path();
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
        let spawn_res = DaemonManager::spawn_with_log(port, &log_file);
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

        assert!(DaemonManager::is_port_open(
            port,
            Duration::from_millis(200)
        ));

        drop(listener);

        assert!(!DaemonManager::is_port_open(
            port,
            Duration::from_millis(50)
        ));
    }

    #[test]
    fn test_resolve_binary() {
        let binary_res = DaemonManager::resolve_binary();
        assert!(
            binary_res.is_ok(),
            "resolve_binary should succeed in workspace: {:?}",
            binary_res
        );
        let binary_path = binary_res.unwrap();
        assert!(binary_path.exists(), "binary must exist");
    }
}
