use std::rc::Rc;

use crate::log_panel::LogPanel;
use crate::outputs_panel::OutputsPanel;
use crate::source_editor::SourceEditor;
use crate::status_line::StatusLine;
use crate::{AppState, CommandDispatcher, CompileCommand};
use gpui_kit::base::v_flex;
use gpui_kit::component::{
    Icon, IconName, TitleBar,
    button::{Button, ButtonVariants},
    dock::{ClosePanel, DockArea, DockLayout, DockPlacement, DockSkin, ToggleZoom, panel_handle},
};
use gpui_kit::*;

/// Key context of the dock region; dock actions are bound only inside it.
const DOCK_CONTEXT: &str = "Dock";

/// Initial share of the window width given to the log panel. The splitter is user-resizable.
const LOG_WIDTH_FRACTION: f32 = 0.2;

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("shift-escape", ToggleZoom, Some(DOCK_CONTEXT)),
        // §5.4: ⌘W closes the active closable tab; the fixed panels refuse.
        KeyBinding::new("cmd-w", ClosePanel, Some(DOCK_CONTEXT)),
    ]);
}

/// The main window content: title bar above the dock with the OUTPUTS,
/// SOURCE and log panels.
pub struct Workspace {
    dock_area: Entity<DockArea>,
    source: Entity<SourceEditor>,
    status_line: Entity<StatusLine>,
    /// The dock skin draws tab close buttons only while this handle lives and
    /// [`DockSkin::set_close_button_visible`] was called on it.
    _skin: Rc<DockSkin>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dock_area, skin) = DockSkin::dock_area("main-dock", None, window, cx);
        // File tabs are closable; the fixed panels still refuse via `closable()`.
        skin.set_close_button_visible(true, cx);
        let status_line = cx.new(StatusLine::new);

        let source = cx.new(|cx| SourceEditor::new("main.kt", window, cx));
        let source_panel = panel_handle(source.clone());

        let log = panel_handle(cx.new(|cx| LogPanel::new(window, cx)));
        let center_layout =
            DockLayout::h_split().child(DockLayout::tabs().panel_view(source_panel, cx), None);
        let outputs = panel_handle(cx.new(|cx| OutputsPanel::new(window, cx)));

        dock_area.update(cx, |area, cx| {
            area.set_center(center_layout, window, cx);
            area.add_panel_view(outputs, DockPlacement::Left, Some(px(256.)), window, cx);
            area.add_panel_view(log, DockPlacement::Bottom, Some(px(256.)), window, cx);
        });

        // Commands place file tabs through this model; give it the dock and
        // the window they must place into. There is no close event to miss —
        // the model tracks panels by weak handle.
        AppState::global(cx)
            .open_documents
            .clone()
            .update(cx, |documents, cx| {
                documents.attach(dock_area.clone(), window.window_handle(), cx)
            });

        Self {
            dock_area,
            source,
            status_line,
            _skin: skin,
        }
    }

    fn workspace(&mut self) -> impl IntoElement {
        v_flex()
            .id("workspace")
            .size_full()
            .child(self.title_bar())
            .child(self.dock_area())
            .child(self.status_line.clone())
    }

    fn title_bar(&mut self) -> impl IntoElement {
        TitleBar::new()
            .child(div().flex_1().flex().justify_start().child("kbox"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(self.compile_button()),
            )
            .child(div().flex_1())
    }

    fn dock_area(&mut self) -> impl IntoElement {
        div()
            .key_context(DOCK_CONTEXT)
            .flex_1()
            .min_h_0()
            .child(self.dock_area.clone())
    }

    fn compile_button(&mut self) -> impl IntoElement {
        let source = self.source.clone();
        self.toolbar_button("compile", "Compile")
            .on_click(move |_, _, cx| {
                let code = source.read(cx).code(cx);
                CommandDispatcher::dispatch(CompileCommand { code, args: vec![] }, cx);
            })
            .success()
            .icon(Icon::new(IconName::Play).text_color(white()))
    }

    fn toolbar_button(
        &mut self,
        id: impl Into<ElementId>,
        tooltip: impl Into<SharedString>,
    ) -> Button {
        Button::new(id)
            .rounded(px(6.))
            .size(px(28.))
            .m(px(8.))
            .tooltip(tooltip)
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Self::workspace(self)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};
    use kbox_daemon_client::service::DaemonService;

    use super::Workspace;

    #[gpui_kit::test]
    fn workspace_window_opens(cx: &mut TestAppContext) {
        // crate::init installs the process-global Dispatchers; serialize
        // with the dispatchers tests while this test installs and resets it.
        let _guard = crate::dispatchers::TEST_MUTEX
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        cx.update(|cx| {
            crate::init(cx);
            crate::AppState::init(DaemonService::offline("test daemon unavailable"), None, cx);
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
        crate::dispatchers::Dispatchers::reset();
    }
}
