use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::init;
use gpui_kit::{
    App, Context, IntoElement, Render, Window, WindowOptions, application, div, open_window,
    prelude::*,
};

pub struct HelloWorld;

impl Render for HelloWorld {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .v_flex()
            .gap_2()
            .size_full()
            .items_center()
            .justify_center()
            .child("Hello, World!")
            .child(Button::new("ok").primary().label("Let's Go!").on_click(
                |_event, _window, _cx| {
                    println!("Clicked!");
                },
            ))
    }
}

fn main() {
    application().run(move |cx: &mut App| {
        init(cx);
        cx.activate(true);
        open_window(WindowOptions::default(), cx, |_window, cx| {
            cx.new(|_| HelloWorld)
        })
        .expect("Failed to open window");
    });
}
