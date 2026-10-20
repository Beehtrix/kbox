use gpui_kit::base::dock::{Panel as BasePanel, PanelEvent};
use gpui_kit::component::{
    dock::Panel,
    input::{Editor, EditorState},
};
use gpui_kit::*;

use crate::theme;

pub struct KlabLog {
    editor: Entity<EditorState>,
}

impl KlabLog {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .indent_guides(false)
                .soft_wrap(true)
                .default_value("")
                .placeholder("No logs yet...")
        });

        Self { editor }
    }

    pub fn editor_state(&self) -> &Entity<EditorState> {
        &self.editor
    }
}

impl EventEmitter<PanelEvent> for KlabLog {}

impl Focusable for KlabLog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle(cx)
    }
}

impl BasePanel for KlabLog {
    fn panel_name(&self) -> &'static str {
        "KlabLog"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }
}

impl Panel for KlabLog {
    fn title(
        &mut self,
        _window: &mut Window,
        _cx: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        "Log"
    }

    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for KlabLog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = Editor::new(&self.editor)
            .readonly(true)
            .bordered(false)
            .p_0()
            .h(relative(1.));
        theme::code_text(editor, cx).into_any_element()
    }
}
