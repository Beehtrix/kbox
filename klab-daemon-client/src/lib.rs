use std::time::Duration;

pub mod proto;
mod connection;
pub mod service;
mod process;
pub mod error;

pub const DEFAULT_PORT: u16 = 50051;
pub const DEFAULT_STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(50);