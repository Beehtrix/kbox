use std::path::{Path, PathBuf};

use crate::env::{
    KBOX_COMPILERS_DIR, KBOX_LOG, KBOX_SELECTED_COMPILER_TARGET_FILE,
    KBOX_SELECTED_COMPILER_VERSION_FILE, KBOX_SESSION_RUNNER_LOG, KBOX_SNIPPET_FILE,
};

/// Returns the base directory for kbox data (cache, logs, etc.).
///
/// Hierarchy:
/// 1. `~/.cache/kbox` on Unix-like systems (uses `HOME`)
/// 2. `~\.cache\kbox` on Windows (uses `USERPROFILE`)
/// 3. Falls back to `<temp_dir>/kbox` if home directory is unavailable
pub fn kbox_data_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".cache").join("kbox"))
        .unwrap_or_else(|_| std::env::temp_dir().join("kbox"))
}

/// Returns the path to the session runner log file.
///
/// Hierarchy:
/// 1. `KBOX_SESSION_RUNNER_LOG` environment variable (if set and non-empty)
/// 2. `<kbox_data_dir>/session-runner.log`
pub fn session_runner_log_path() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_SESSION_RUNNER_LOG)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("session-runner.log")
}

/// Returns the path to kbox's own log file.
///
/// Hierarchy:
/// 1. `KBOX_LOG` environment variable (if set and non-empty)
/// 2. `<kbox_data_dir>/kbox.log`
pub fn kbox_log_path() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_LOG)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("kbox.log")
}

/// Returns the platform-specific session runner binary name.
///
/// - `"kbox-session-runner.bat"` on Windows
/// - `"kbox-session-runner"` on all other platforms
pub fn session_runner_binary_name() -> &'static str {
    if cfg!(windows) {
        "kbox-session-runner.bat"
    } else {
        "kbox-session-runner"
    }
}

/// Returns the directory where the Gradle-installed session runner binary lives,
/// relative to the compile-time `CARGO_MANIFEST_DIR`.
///
/// This is the standard install location from `./gradlew installDist`:
/// `<manifest_dir>/../kbox-session-runner/build/install/kbox-session-runner/bin`
pub fn session_runner_install_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kbox-session-runner/build/install/kbox-session-runner/bin")
}

/// Returns the directory co-located with the current executable, with symlinks resolved.
/// Returns `None` if the current executable path cannot be determined.
///
/// The executable path is canonicalized, so a launch through a link (a winget `Links`
/// entry, or a user symlink) still resolves to the directory holding `session-runner/`.
/// If canonicalization fails, the raw path is used.
pub fn current_exe_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    exe.parent().map(strip_verbatim_prefix)
}

/// Removes the `\\?\` verbatim prefix that `canonicalize` adds on Windows.
///
/// `\\?\C:\a` becomes `C:\a`, which `cmd.exe` and the Gradle `.bat` launcher accept.
/// `\\?\UNC\` paths and paths without the prefix are returned unchanged.
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    if let Some(rest) = path.to_str().and_then(|s| s.strip_prefix(r"\\?\"))
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(rest);
    }

    path.to_path_buf()
}

/// Returns the session-runner `bin` directories for packaged layouts, in lookup order:
///
/// 1. `<exe_dir>/session-runner/bin` — release archives run in place, including the
///    winget portable install (the extracted folder holds `kbox.exe` and `session-runner/`),
///    and the `~/.local/share/kbox` install (the `~/.local/bin` symlink resolves before this runs)
/// 2. `<exe_dir>/../Resources/session-runner/bin` — macOS `.app` bundle
pub fn packaged_session_runner_dirs(exe_dir: &Path) -> [PathBuf; 2] {
    [
        exe_dir.join("session-runner").join("bin"),
        exe_dir
            .join("..")
            .join("Resources")
            .join("session-runner")
            .join("bin"),
    ]
}

pub fn last_snippet_file_path() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_SNIPPET_FILE)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("snippet")
}

/// Returns the directory holding downloaded Kotlin compiler releases.
///
/// Hierarchy:
/// 1. `KBOX_COMPILERS_DIR` environment variable (if set and non-empty)
/// 2. `<kbox_data_dir>/compilers`
pub fn compilers_dir() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_COMPILERS_DIR)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("compilers")
}

/// Returns the path to the file storing the last selected compiler version.
///
/// Hierarchy:
/// 1. `KBOX_SELECTED_COMPILER_FILE` environment variable (if set and non-empty)
/// 2. `<kbox_data_dir>/selected-compiler`
pub fn selected_compiler_version_file_path() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_SELECTED_COMPILER_VERSION_FILE)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("selected-compiler")
}

/// Returns the path to the file storing the last selected compiler target.
///
/// Hierarchy:
/// 1. `KBOX_SELECTED_COMPILER_TARGET_FILE` environment variable (if set and non-empty)
/// 2. `<kbox_data_dir>/selected-target`
pub fn selected_compiler_target_file_path() -> PathBuf {
    if let Ok(path) = std::env::var(KBOX_SELECTED_COMPILER_TARGET_FILE)
        && !path.trim().is_empty()
    {
        return PathBuf::from(path);
    }

    kbox_data_dir().join("selected-target")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_session_runner_dirs_covers_archive_and_bundle_layouts() {
        let dirs = packaged_session_runner_dirs(Path::new("/opt/kbox/bin"));
        assert_eq!(dirs[0], Path::new("/opt/kbox/bin/session-runner/bin"));
        assert_eq!(
            dirs[1],
            Path::new("/opt/kbox/bin/../Resources/session-runner/bin")
        );
    }

    #[test]
    fn strip_verbatim_prefix_removes_prefix_from_drive_paths() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\C:\a\kbox.exe")),
            PathBuf::from(r"C:\a\kbox.exe")
        );
    }

    #[test]
    fn strip_verbatim_prefix_keeps_unc_paths() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\srv\share\x")),
            PathBuf::from(r"\\?\UNC\srv\share\x")
        );
    }

    #[test]
    fn strip_verbatim_prefix_keeps_plain_paths() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"C:\a\kbox.exe")),
            PathBuf::from(r"C:\a\kbox.exe")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new("/opt/kbox/bin")),
            PathBuf::from("/opt/kbox/bin")
        );
    }
}
