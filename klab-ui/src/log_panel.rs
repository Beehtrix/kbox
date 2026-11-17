use gpui_kit::base::dock::{Panel as BasePanel, PanelEvent};
use gpui_kit::component::{
    dock::Panel,
    input::{Editor, EditorState},
};
use gpui_kit::*;

use crate::model::log::LogEvent;
use crate::{AppState, theme};

/// Read-only log output.
pub struct LogPanel {
    editor: Entity<EditorState>,
    _subscription: Subscription,
}

impl LogPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .indent_guides(false)
                .soft_wrap(true)
                .default_value("")
                .placeholder("No logs yet…")
        });

        let logs = AppState::global(cx).logs.clone();
        let _subscription = cx.subscribe_in(&logs, window, |this, _, event, window, cx| {
            this.editor.update(cx, |state, cx| match event {
                LogEvent::Cleared => state.set_value("", window, cx),
                LogEvent::Appended(entry) => {
                    let end = state.text().len();
                    state.set_selected_range(end..end, cx);
                    state.insert(format!("{}\n", entry.message), window, cx);
                }
            });
            // Entries arrive from background tasks (the compile command); the
            // dock can reuse this panel's rendered element, so notify the
            // panel itself to reliably mark the window dirty (see
            // docs/gpui-macos-schedule-frame-bug.md).
            cx.notify();
        });

        Self {
            editor,
            _subscription,
        }
    }
}

impl EventEmitter<PanelEvent> for LogPanel {}

impl Focusable for LogPanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle(cx)
    }
}

impl BasePanel for LogPanel {
    fn panel_name(&self) -> &'static str {
        "LogPanel"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }
}

impl Panel for LogPanel {
    fn title(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle(cx).contains_focused(window, cx);
        div()
            .text_color(theme::panel_title_color(focused, cx))
            .child("Log")
    }

    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for LogPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = Editor::new(&self.editor)
            .readonly(true)
            .bordered(false)
            .p_0()
            .h_full();
        theme::code_text(editor, cx)
    }
}
