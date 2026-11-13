use gpui_kit::{Context, EventEmitter};
use klab_core::DiagnosticSeverity;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Plain,
}

impl From<DiagnosticSeverity> for LogLevel {
    fn from(severity: DiagnosticSeverity) -> Self {
        match severity {
            DiagnosticSeverity::Error | DiagnosticSeverity::Exception => Self::Error,
            DiagnosticSeverity::Warning | DiagnosticSeverity::StrongWarning => Self::Warn,
            DiagnosticSeverity::Info | DiagnosticSeverity::Logging => Self::Info,
            DiagnosticSeverity::Output
            | DiagnosticSeverity::Other
            | DiagnosticSeverity::Unspecified => Self::Plain,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

pub enum LogEvent {
    Cleared,
    Appended(LogEntry),
}

#[derive(Default)]
pub struct LogModel {
    entries: Vec<LogEntry>,
}

impl EventEmitter<LogEvent> for LogModel {}

impl LogModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        cx.emit(LogEvent::Cleared);
    }

    pub fn append(&mut self, level: LogLevel, message: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(LogEvent::Appended(LogEntry {
            level,
            message: message.into(),
        }));
    }

    pub fn info(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.append(LogLevel::Info, message, cx);
    }

    pub fn warn(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.append(LogLevel::Warn, message, cx);
    }

    pub fn error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.append(LogLevel::Error, message, cx);
    }

    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }
}
