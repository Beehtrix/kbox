use std::path::PathBuf;

use async_trait::async_trait;
use gpui_kit::AsyncApp;

use super::Command;
use crate::AppState;
use crate::file_view::Content;

/// Opens one file from the output folder as a readonly central tab.
///
/// The work mirrors [`super::CompileCommand`]: read the globals the model
/// layer owns, then update its entities. Reading is synchronous — output
/// artifacts are small, and the scan that lists them already runs on the
/// main thread.
pub struct OpenFileCommand {
    pub path: PathBuf,
}

#[async_trait(?Send)]
impl Command for OpenFileCommand {
    async fn execute(&self, cx: &mut AsyncApp) {
        let (open_documents, window) = cx.read_global(|state: &AppState, cx| {
            let open_documents = state.open_documents.clone();
            (open_documents.clone(), open_documents.read(cx).window())
        });

        // The workspace attaches these during `Workspace::new`; before that
        // there is nowhere a tab could go.
        let Some(window) = window else {
            log::warn!(
                "OpenFileCommand before the workspace attached: {}",
                self.path.display()
            );
            return;
        };

        if !self.path.is_file() {
            log::warn!("OpenFileCommand on a non-file: {}", self.path.display());
            return;
        }

        let content = match std::fs::read(&self.path) {
            Ok(bytes) => crate::file_view::classify(bytes),
            Err(error) => Content::Unreadable(error.to_string()),
        };

        // The panel and its tab need the window, so the whole placement runs
        // in one window update. A failure here means the window is gone;
        // there is nothing left to open into.
        let path = self.path.clone();
        let _ = window.update(cx, |_, window, cx| {
            open_documents.update(cx, |documents, cx| {
                documents.open(path, content, window, cx)
            })
        });
    }
}
