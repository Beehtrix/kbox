use crate::log_panel::LogPanel;
use crate::source_editor::SourceEditor;
use crate::status_line::StatusLine;
use gpui_kit::base::v_flex;
use gpui_kit::component::{
    IconName, TitleBar,
    button::{Button, ButtonRounded, ButtonVariants},
    dock::{DockArea, DockLayout, DockSkin, ToggleZoom, panel_handle},
};
use gpui_kit::*;

/// Key context of the dock region; dock actions are bound only inside it.
const DOCK_CONTEXT: &str = "Dock";

/// Initial share of the window width given to the log panel. The splitter is user-resizable.
const LOG_WIDTH_FRACTION: f32 = 0.2;

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "shift-escape",
        ToggleZoom,
        Some(DOCK_CONTEXT),
    )]);
}

/// The main window content: title bar above the dock with the SOURCE and log panels.
pub struct Workspace {
    dock_area: Entity<DockArea>,
    status_line: Entity<StatusLine>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dock_area, _) = DockSkin::dock_area("main-dock", None, window, cx);
        let status_line = cx.new(StatusLine::new);

        let source = panel_handle(cx.new(|cx| SourceEditor::new("main.kt", window, cx)));
        let log = panel_handle(cx.new(|cx| LogPanel::new(window, cx)));

        let log_width = window.viewport_size().width * LOG_WIDTH_FRACTION;
        let center_layout = DockLayout::h_split()
            .child(DockLayout::tabs().panel_view(source, cx), None)
            .child(DockLayout::tabs().panel_view(log, cx), Some(log_width));

        dock_area.update(cx, |area, cx| {
            area.set_center(center_layout, window, cx);
        });

        Self {
            dock_area,
            status_line,
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("workspace")
            .size_full()
            .child(
                TitleBar::new()
                    .child(div().flex_1().flex().justify_start().child("klab"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("run")
                                    .success()
                                    .icon(IconName::Play)
                                    .rounded(ButtonRounded::Small)
                                    .size(px(32.))
                                    .tooltip("Run"),
                            )
                    )
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .key_context(DOCK_CONTEXT)
                    .flex_1()
                    .min_h_0()
                    .child(self.dock_area.clone()),
            )
            .child(self.status_line.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};
    use klab_daemon_client::service::DaemonService;

    use super::Workspace;

    #[gpui_kit::test]
    fn workspace_window_opens(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            crate::AppState::init(DaemonService::offline("test daemon unavailable"), cx);
        });
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
            .expect("open test window")
        });
        cx.run_until_parked();
        cx.update_window(window, |_, window, _| window.refresh())
            .expect("window is still open");
    }
}
