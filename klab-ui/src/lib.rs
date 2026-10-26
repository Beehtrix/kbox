//! klab's GPUI views. The desktop shell calls [`init`] and opens a [`Workspace`] window.

mod app_state;
mod log_panel;
mod model;
mod source_editor;
pub mod theme;
mod workspace;

pub use app_state::AppState;
pub use log_panel::LogPanel;
pub use model::DaemonModel;
pub use source_editor::{Diagnostics, SourceEditor};
pub use workspace::Workspace;

/// Initializes GPUI Kit, the klab theme and key bindings. Call once, before opening a window.
pub fn init(cx: &mut gpui_kit::App) {
    gpui_kit::init(cx);
    theme::init(cx);
    workspace::bind_keys(cx);
}
