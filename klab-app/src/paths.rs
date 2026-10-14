use std::path::{Path, PathBuf};

use crate::env::KLAB_DAEMON_LOG;

/// Returns the base directory for klab data (cache, logs, etc.).
///
/// Hierarchy:
/// 1. `~/.cache/klab` on Unix-like systems (uses `HOME`)
/// 2. `~\.cache\klab` on Windows (uses `USERPROFILE`)
/// 3. Falls back to `<temp_dir>/klab` if home directory is unavailable
pub fn klab_data_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".cache").join("klab"))
        .unwrap_or_else(|_| std::env::temp_dir().join("klab"))
}

/// Returns the path to the daemon log file.
///
/// Hierarchy:
/// 1. `KLAB_DAEMON_LOG` environment variable (if set and non-empty)
/// 2. `<klab_data_dir>/daemon.log`
pub fn daemon_log_path() -> PathBuf {
    if let Ok(path) = std::env::var(KLAB_DAEMON_LOG)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    klab_data_dir().join("daemon.log")
}

/// Returns the platform-specific daemon binary name.
///
/// - `"klab-daemon.bat"` on Windows
/// - `"klab-daemon"` on all other platforms
pub fn daemon_binary_name() -> &'static str {
    if cfg!(windows) {
        "klab-daemon.bat"
    } else {
        "klab-daemon"
    }
}

/// Returns the directory where the Gradle-installed daemon binary lives,
/// relative to the compile-time `CARGO_MANIFEST_DIR`.
///
/// This is the standard install location from `./gradlew installDist`:
/// `<manifest_dir>/../klab-daemon/build/install/klab-daemon/bin`
pub fn daemon_install_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../klab-daemon/build/install/klab-daemon/bin")
}

/// Returns the directory co-located with the current executable.
/// Returns `None` if the current executable path cannot be determined.
pub fn current_exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
}
