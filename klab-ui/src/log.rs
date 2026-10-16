use gpui_kit::base::dock::{Panel as BasePanel, PanelEvent};
use gpui_kit::component::{
    ActiveTheme,
    dock::Panel,
    input::{Editor, EditorState},
};
use gpui_kit::*;

pub struct KlabLog {
    editor: Entity<EditorState>,
}

impl KlabLog {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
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
}

impl Render for KlabLog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor)
            .readonly(true)
            .bordered(false)
            .p_0()
            .h(relative(1.))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .into_any_element()
    }
}
