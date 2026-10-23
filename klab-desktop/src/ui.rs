//! Desktop shell: owns the GPUI application loop and the main window.

use gpui_kit::assets::Assets;
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use klab_ui::Workspace;

/// Runs the GPUI application on the current (main) thread until the window closes.
///
/// `_daemon_port` is the `--port` / `KLAB_DAEMON_PORT` override for the klab-daemon the
/// workbench will spawn; it isn't used until the window talks to the daemon.
pub fn run(_daemon_port: Option<u16>, tokio_handle: tokio::runtime::Handle) {
    application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            klab_ui::init(cx);

            let options = window_options(cx);
            open_window(options, cx, |window, cx| {
                window.set_window_title("klab");
                cx.new(|cx| Workspace::new(window, cx))
            })
            .expect("failed to open the klab window");

            // klab has a single window; closing it ends the app.
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.activate(true);
        });
}

fn window_options(cx: &App) -> WindowOptions {
    // Platform window sizes in logical pixels: a roomy default for the three-panel workbench,
    // clamped to the display, and the smallest size at which the panels stay usable.
    let mut window_size = size(px(1600.), px(1200.));
    if let Some(display) = cx.primary_display() {
        let display_size = display.bounds().size;
        window_size.width = window_size.width.min(display_size.width * 0.85);
        window_size.height = window_size.height.min(display_size.height * 0.85);
    }

    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            window_size,
            cx,
        ))),
        window_min_size: Some(size(px(640.), px(480.))),
        #[cfg(target_os = "linux")]
        window_background: WindowBackgroundAppearance::Transparent,
        #[cfg(target_os = "linux")]
        window_decorations: Some(WindowDecorations::Client),
        kind: WindowKind::Normal,
        ..TitleBar::window_options()
    }
}
