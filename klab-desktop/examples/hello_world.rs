use gpui_kit::App;
use gpui_kit::assets::Assets;
use klab_ui::workspace;

fn main() {
    let app = gpui_kit::application().with_assets(Assets);

    app.run(move |cx: &mut App| {
        workspace::init(cx);

        workspace::open_new(cx, |_, _, _| {}).detach();
    });
}
