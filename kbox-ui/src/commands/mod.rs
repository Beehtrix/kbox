//! UI commands and the dispatcher that runs them serially on the GPUI main thread.

pub mod compile_command;
mod lib;
pub mod open_file_command;

pub use compile_command::CompileCommand;
pub use lib::{Command, CommandDispatcher};
pub use open_file_command::OpenFileCommand;
