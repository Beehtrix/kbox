use gpui_kit::base::dock::{Panel as BasePanel, PanelEvent};
use gpui_kit::component::{
    dock::Panel,
    input::{Editor, EditorState},
};
use gpui_kit::*;

use crate::theme;

/// Read-only log output.
pub struct LogPanel {
    editor: Entity<EditorState>,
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

        Self { editor }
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
