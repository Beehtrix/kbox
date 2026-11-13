/// Port of the klab-daemon gRPC server.
pub const KLAB_DAEMON_PORT: &str = "KLAB_DAEMON_PORT";

/// Skips building the klab-daemon distribution during build.
pub const KLAB_SKIP_DAEMON_BUILD: &str = "KLAB_SKIP_DAEMON_BUILD";

/// Path to the klab-daemon executable binary.
pub const KLAB_DAEMON_BIN: &str = "KLAB_DAEMON_BIN";

/// Path to the log file for klab-daemon output.
pub const KLAB_DAEMON_LOG: &str = "KLAB_DAEMON_LOG";

/// Compile-time path to the built klab-daemon executable.
pub const KLAB_COMPILED_DAEMON_BIN: &str = "KLAB_COMPILED_DAEMON_BIN";

/// Path to the Kotlin repository root containing compiler sources/dist.
pub const KOTLINC_SOURCES: &str = "KOTLINC_SOURCES";
