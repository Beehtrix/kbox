use gpui_kit::base::dock::{Panel as BasePanel, PanelEvent};
use gpui_kit::component::{
    ActiveTheme as _, Root, TitleBar,
    dock::{ClosePanel, DockArea, DockLayout, DockSkin, Panel, ToggleZoom, panel_handle},
};
use gpui_kit::*;

use crate::editor::KlabEditor;
use crate::log::KlabLog;

/// Fixed-tab marker (§5.4, §7): `◆` in `acc`, 9 px, 6 px before the label.
const FIXED_TAB_GLYPH_SIZE: f32 = 9.;
const FIXED_TAB_GLYPH_GAP: f32 = 6.;

impl EventEmitter<PanelEvent> for KlabEditor {}

impl Focusable for KlabEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor_state().read(cx).focus_handle(cx)
    }
}

impl BasePanel for KlabEditor {
    fn panel_name(&self) -> &'static str {
        "KlabEditor"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }
}

impl Panel for KlabEditor {
    fn title(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        let acc = cx.theme().primary;
        div()
            .flex()
            .items_center()
            .gap(px(FIXED_TAB_GLYPH_GAP))
            .child(
                div()
                    .text_size(px(FIXED_TAB_GLYPH_SIZE))
                    .text_color(acc)
                    .child("◆"),
            )
            .child("SOURCE · main.kt")
    }

    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    crate::theme::init(cx);

    cx.bind_keys(vec![
        KeyBinding::new("shift-escape", ToggleZoom, None),
        KeyBinding::new("ctrl-w", ClosePanel, None),
    ]);

    cx.activate(true);
}

pub struct KlabWorkspace {
    dock_area: Entity<DockArea>,
}

impl KlabWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dock_area, _) = DockSkin::dock_area("main-dock", None, window, cx);

        let editor = cx.new(|cx| KlabEditor::new(window, cx));
        let editor_panel = panel_handle(editor);

        let log = cx.new(|cx| KlabLog::new(window, cx));
        let log_panel = panel_handle(log);

        let editor_tab = DockLayout::tabs().panel_view(editor_panel, cx);
        let log_tab = DockLayout::tabs().panel_view(log_panel, cx);

        let center_layout = DockLayout::h_split()
            .child(editor_tab, Some(px(800.)))
            .child(log_tab, Some(px(200.)));

        dock_area.update(cx, |area, cx| {
            area.set_center(center_layout, window, cx);
        });

        Self { dock_area }
    }

    pub fn new_local(cx: &mut App) -> Task<anyhow::Result<WindowHandle<Root>>> {
        let mut window_size = size(px(1600.0), px(1200.0));
        if let Some(display) = cx.primary_display() {
            let display_size = display.bounds().size;
            window_size.width = window_size.width.min(display_size.width * 0.85);
            window_size.height = window_size.height.min(display_size.height * 0.85);
        }

        let window_bounds = Bounds::centered(None, window_size, cx);

        cx.spawn(async move |cx| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                window_min_size: Some(gpui_kit::Size {
                    width: px(640.),
                    height: px(480.),
                }),
                #[cfg(target_os = "linux")]
                window_background: gpui_kit::WindowBackgroundAppearance::Transparent,
                #[cfg(target_os = "linux")]
                window_decorations: Some(gpui_kit::WindowDecorations::Client),
                kind: WindowKind::Normal,
                ..gpui_kit::component::TitleBar::window_options()
            };

            let (window, _) = cx.update(|cx| {
                gpui_kit::open_window(options, cx, |window, cx| {
                    cx.new(|cx| KlabWorkspace::new(window, cx))
                })
            })?;
            let window = window.downcast::<Root>().expect("kit window has a Root");

            window
                .update(cx, |_, window, cx| {
                    window.activate_window();
                    window.set_window_title("klab");
                    cx.on_release(|_, cx| {
                        cx.quit();
                    })
                    .detach();
                })
                .expect("failed to update window");

            Ok(window)
        })
    }
}

pub fn open_new(
    cx: &mut App,
    init: impl FnOnce(&mut Root, &mut Window, &mut Context<Root>) + 'static + Send,
) -> Task<()> {
    let task = KlabWorkspace::new_local(cx);
    cx.spawn(async move |cx| {
        if let Ok(root) = task.await {
            root.update(cx, |workspace, window, cx| init(workspace, window, cx))
                .expect("failed to init workspace");
        }
    })
}

impl Render for KlabWorkspace {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("klab-workspace")
            .size_full()
            .flex()
            .flex_col()
            .child(TitleBar::new())
            .child(div().flex_1().min_h_0().child(self.dock_area.clone()))
    }
}
