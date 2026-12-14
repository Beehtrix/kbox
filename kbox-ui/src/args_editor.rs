use crate::model::lsp::ArgsCompletionProvider;
use crate::{AppState, theme};
use gpui_kit::base::input::{EditorState, TabSize};
use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{Editor, InputEvent};
use gpui_kit::component::{ActiveTheme as _, Size};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, Pixels, Render, Styled,
    Subscription, Window,
};
use std::rc::Rc;

/// The editor shows at least this many rows, and at most `MAX_ROWS` before it scrolls.
const MIN_ROWS: usize = 2;
const MAX_ROWS: usize = 10;

pub struct ArgsEditor {
    pub(crate) editor: Entity<EditorState>,
    _subscription: Subscription,
}

impl ArgsEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> ArgsEditor {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(Language::Kotlin.name().to_string())
                .line_number(false)
                .indent_guides(false)
                .folding(false)
                .gutter_decorations_width(Pixels::ZERO)
                .scroll_beyond_last_line(Some(0))
                .tab_size(TabSize {
                    tab_size: 2,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .placeholder("Enter custom CLI arguments")
        });

        let compiler = AppState::global(cx).compiler.clone();

        editor.update(cx, |state, cx| {
            state.lsp_mut().completion_provider =
                Some(Rc::new(ArgsCompletionProvider::new(compiler)));
            cx.notify();
        });

        let _subscription = cx.subscribe(&editor, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });

        Self {
            editor,
            _subscription,
        }
    }

    pub fn text(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }
}

impl Focusable for ArgsEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle(cx)
    }
}

impl Render for ArgsEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line_count = self.editor.read(cx).value().split('\n').count();
        let height = editor_height(visible_rows(line_count), cx);
        let editor = Editor::new(&self.editor).bordered(false).p_0().h(height);
        theme::code_text(editor, cx)
    }
}

/// Rows the editor shows for `line_count` lines, clamped to `MIN_ROWS..=MAX_ROWS`.
fn visible_rows(line_count: usize) -> usize {
    line_count.clamp(MIN_ROWS, MAX_ROWS)
}

/// Height of `rows` code lines plus the editor's top and bottom padding.
fn editor_height(rows: usize, cx: &App) -> Pixels {
    let line_height = cx.theme().mono_font_size * theme::CODE_LINE_HEIGHT;
    line_height * rows as f32 + Size::Medium.input_py() * 2.
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        InteractiveElement as _, ParentElement as _, Render, TestAppContext, TestSupportExt as _,
        WindowOptions, div,
    };

    use super::*;

    /// Wraps the args editor so the test can measure it by element id.
    struct Host {
        args: Entity<ArgsEditor>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("args-host")
                .test_support()
                .child(self.args.clone())
        }
    }

    #[test]
    fn visible_rows_clamps_to_min_and_max() {
        assert_eq!(visible_rows(0), 2);
        assert_eq!(visible_rows(1), 2);
        assert_eq!(visible_rows(5), 5);
        assert_eq!(visible_rows(10), 10);
        assert_eq!(visible_rows(15), 10);
    }

    #[gpui_kit::test]
    fn editor_height_fits_the_visible_rows(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            crate::test_support::init_app_state(None, cx);
        });
        let opening = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let args = cx.new(|cx| ArgsEditor::new(window, cx));
                cx.new(|_| Host { args })
            })
        });
        cx.run_until_parked();
        let (window, host) = crate::test_support::ready(opening).expect("open test window");
        let args = cx.read(|cx| host.read(cx).args.clone());

        for (lines, rows) in [(1, 2), (5, 5), (15, 10)] {
            let text = vec!["x"; lines].join("\n");
            cx.update_window(window, |_, window, cx| {
                args.update(cx, |args, cx| {
                    args.editor
                        .update(cx, |state, cx| state.replace_all(text.as_str(), window, cx));
                    cx.notify();
                });
                window.render_frame(cx);
                let height = window.find("args-host").bounds().size.height;
                let expected = editor_height(rows, cx);
                assert!(
                    (f32::from(height) - f32::from(expected)).abs() < 1.,
                    "{lines} lines: {height:?} vs {expected:?}"
                );
            })
            .expect("window is still open");
        }
    }
}
