use gpui_kit::base::StyledExt;
use gpui_kit::component::init;
use gpui_kit::{
    App, Context, Entity, IntoElement, Render, Window, WindowOptions, application, div,
    open_window, prelude::*,
};
use klab::editor::KlabEditor;

pub struct HelloWorld {
    editor: Entity<KlabEditor>,
}

impl HelloWorld {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| KlabEditor::new(window, cx));
        Self { editor }
    }
}

impl Render for HelloWorld {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .v_flex()
            .gap_2()
            .size_full()
            .items_center()
            .justify_center()
            .child(self.editor.clone())
    }
}

fn main() {
    application().run(move |cx: &mut App| {
        init(cx);
        cx.activate(true);
        open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| HelloWorld::new(window, cx))
        })
        .expect("Failed to open window");
    });
}
