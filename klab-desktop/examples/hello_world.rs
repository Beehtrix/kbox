use gpui_kit::assets::Assets;
use gpui_kit::component::TitleBar;
use gpui_kit::{App, AppContext as _};
use klab_ui::Workspace;

fn main() {
    gpui_kit::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            klab_ui::init(cx);
            gpui_kit::open_window(TitleBar::window_options(), cx, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
            .expect("failed to open window");
            cx.on_window_closed(|cx, _| cx.quit()).detach();
        });
}
