use std::{
    ops::Range,
    path::PathBuf,
    rc::Rc,
    str::FromStr,
    sync::{Arc, RwLock},
    time::Duration,
};

use gpui_kit::assets::Assets;
use gpui_kit::component::{
    ActiveTheme, IconName, Sizable, WindowExt,
    button::{Button, ButtonVariants as _},
    h_flex,
    highlighter::{Diagnostic, DiagnosticSeverity, Language, LanguageConfig, LanguageRegistry},
    input::{
        self, DefinitionProvider, DocumentColorProvider, Editor, EditorState, HoverProvider, Input,
        InputEvent, InputState, Position, Rope, RopeExt, TabSize,
    },
    list::ListItem,
    resizable::{h_resizable, resizable_panel},
    status_bar::StatusBar,
    tree::{TreeItem, TreeState, tree},
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder, *};
use lsp_types::{
    CodeAction, CodeActionKind, CompletionContext, CompletionItem, CompletionResponse,
    CompletionTextEdit, InlineCompletionContext, InlineCompletionItem, InlineCompletionResponse,
    InsertReplaceEdit, InsertTextFormat, TextEdit, WorkspaceEdit,
};

fn init() {
    // TODO: Registed new languages using LanguageRegistry
}

pub struct KlabEditor {
    editor: Entity<EditorState>,
    go_to_line_state: Entity<InputState>,
    language: Language,
    line_number: bool,
    indent_guides: bool,
    soft_wrap: bool,
    show_whitespaces: bool,
    folding: bool,
    readonly: bool,
    scroll_beyond_last_line: Option<usize>,
    cursor_surrounding_lines: Option<usize>,
    lsp_store: InMemoryLspStore,
    _subscriptions: Vec<Subscription>,
    _lint_task: Task<()>,
}

#[derive(Clone)]
pub struct InMemoryLspStore {
    completions: Arc<Vec<CompletionItem>>,
    code_actions: Arc<RwLock<Vec<(Range<usize>, CodeAction)>>>,
    diagnostics: Arc<RwLock<Vec<Diagnostic>>>,
    dirty: Arc<RwLock<bool>>,
}

impl InMemoryLspStore {
    pub fn new() -> Self {
        // TODO: Custom completions
        // let completions = serde_json::from_slice::<Vec<CompletionItem>>(include_bytes!(
        //     "../fixtures/completion_items.json"
        // ))
        // .unwrap();

        Self {
            completions: Arc::new(vec![]), // Arc::new(completions),
            code_actions: Arc::new(RwLock::new(vec![])),
            diagnostics: Arc::new(RwLock::new(vec![])),
            dirty: Arc::new(RwLock::new(false)),
        }
    }

    fn diagnostics(&self) -> Vec<Diagnostic> {
        let guard = self.diagnostics.read().unwrap();
        guard.clone()
    }

    fn update_diagnostics(&self, diagnostics: Vec<Diagnostic>) {
        let mut guard = self.diagnostics.write().unwrap();
        *guard = diagnostics;
        *self.dirty.write().unwrap() = true;
    }

    fn code_actions(&self) -> Vec<(Range<usize>, CodeAction)> {
        let guard = self.code_actions.read().unwrap();
        guard.clone()
    }

    fn update_code_actions(&self, code_actions: Vec<(Range<usize>, CodeAction)>) {
        let mut guard = self.code_actions.write().unwrap();
        *guard = code_actions;
        *self.dirty.write().unwrap() = true;
    }

    fn is_dirty(&self) -> bool {
        let guard = self.dirty.read().unwrap();
        *guard
    }
}

fn completion_item(
    replace_range: &lsp_types::Range,
    label: &str,
    replace_text: &str,
    documentation: &str,
) -> CompletionItem {
    CompletionItem {
        label: label.to_string(),
        kind: Some(lsp_types::CompletionItemKind::FUNCTION),
        text_edit: Some(CompletionTextEdit::InsertAndReplace(InsertReplaceEdit {
            new_text: replace_text.to_string(),
            insert: *replace_range,
            replace: *replace_range,
        })),
        documentation: Some(lsp_types::Documentation::String(documentation.to_string())),
        insert_text: None,
        ..Default::default()
    }
}

impl KlabEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let default_language = Language::Kotlin;
        let lsp_store = InMemoryLspStore::new();

        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(default_language.name().to_string())
                .line_number(true)
                .indent_guides(true)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .default_value("fun main() {\n  println(\"Hello, world!\")\n}")
                .placeholder("Enter your code here...")
        });

        editor.update(cx, |state, cx| {
            let lsp_store = Rc::new(lsp_store.clone());
            // state.lsp_mut().completion_provider = Some(lsp_store.clone());
            // state.lsp_mut().code_action_providers = vec![lsp_store.clone(), Rc::new(TextConvertor)];
            // state.lsp_mut().hover_provider = Some(lsp_store.clone());
            // state.lsp_mut().definition_provider = Some(lsp_store.clone());
            // state.lsp_mut().document_color_provider = Some(lsp_store);
            cx.notify();
        });

        // Focus the editor on startup so that actions (e.g. Open) can bubble
        // up through this view's element tree and reach their handlers.
        let focus_handle = editor.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });

        let go_to_line_state = cx.new(|cx| InputState::new(window, cx));

        // Self::load_files(tree_state.clone(), PathBuf::from("./"), cx);

        // let _subscriptions = vec![cx.subscribe(&editor, |this, _editor, _: &InputEvent, cx| {
        //     this.lint_document(cx);
        // })];
        let _subscriptions = vec![];

        Self {
            editor,
            go_to_line_state,
            language: default_language,
            line_number: true,
            indent_guides: true,
            soft_wrap: false,
            show_whitespaces: false,
            folding: true,
            readonly: false,
            scroll_beyond_last_line: None,
            cursor_surrounding_lines: None,
            lsp_store,
            _subscriptions,
            _lint_task: Task::ready(()),
        }
    }

    // fn load_files(state: Entity<TreeState>, path: PathBuf, cx: &mut App) {
    //     cx.spawn(async move |cx| {
    //         let ignorer = Ignorer::new(&path.to_string_lossy());
    //         let items = build_file_items(&ignorer, &path, &path);
    //         _ = state.update(cx, |state, cx| {
    //             state.set_items(items, cx);
    //         });
    //     })
    //     .detach();
    // }

    fn go_to_line(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editor.clone();
        let input_state = self.go_to_line_state.clone();

        window.open_alert_dialog(cx, move |dialog, window, cx| {
            input_state.update(cx, |state, cx| {
                let cursor_pos = editor.read(cx).cursor_position();
                state.set_placeholder(
                    format!("{}:{}", cursor_pos.line, cursor_pos.character),
                    window,
                    cx,
                );
                state.focus(window, cx);
            });

            dialog
                .title("Go to line")
                .child(Input::new(&input_state))
                .on_ok({
                    let editor = editor.clone();
                    let input_state = input_state.clone();
                    move |_, window, cx| {
                        let query = input_state.read(cx).value();
                        let mut parts = query
                            .split(':')
                            .map(|s| s.trim().parse::<usize>().ok())
                            .collect::<Vec<_>>()
                            .into_iter();
                        let Some(line) = parts.next().and_then(|l| l) else {
                            return false;
                        };
                        let column = parts.next().and_then(|c| c).unwrap_or(1);
                        let position = input::Position::new(
                            line.saturating_sub(1) as u32,
                            column.saturating_sub(1) as u32,
                        );

                        editor.update(cx, |state, cx| {
                            state.set_cursor_position(position, window, cx);
                        });

                        true
                    }
                })
        });
    }

    // fn lint_document(&mut self, cx: &mut Context<Self>) {
    //     let language = self.language.name().to_string();
    //     let lsp_store = self.lsp_store.clone();
    //     let text = self.editor.read(cx).text().clone();
    //
    //     self._lint_task = cx.background_spawn(async move {
    //         let value = text.to_string();
    //         let result = autocorrect::lint_for(value.as_str(), &language);
    //
    //         let mut code_actions = vec![];
    //         let mut diagnostics = vec![];
    //
    //         for item in result.lines.iter() {
    //             let severity = match item.severity {
    //                 autocorrect::Severity::Error => DiagnosticSeverity::Warning,
    //                 autocorrect::Severity::Warning => DiagnosticSeverity::Hint,
    //                 autocorrect::Severity::Pass => DiagnosticSeverity::Info,
    //             };
    //
    //             let line = item.line.saturating_sub(1); // Convert to 0-based index
    //             let col = item.col.saturating_sub(1); // Convert to 0-based index
    //
    //             let start = Position::new(line as u32, col as u32);
    //             let end = Position::new(line as u32, (col + item.old.chars().count()) as u32);
    //             let message = format!("AutoCorrect: {}", item.new);
    //             diagnostics.push(Diagnostic::new(start..end, message).with_severity(severity));
    //
    //             let range = text.position_to_offset(&start)..text.position_to_offset(&end);
    //
    //             let text_edit = TextEdit {
    //                 range: lsp_types::Range { start, end },
    //                 new_text: item.new.clone(),
    //             };
    //
    //             let edit = WorkspaceEdit {
    //                 changes: Some(
    //                     std::iter::once((
    //                         lsp_types::Uri::from_str("file://example").unwrap(),
    //                         vec![text_edit],
    //                     ))
    //                     .collect(),
    //                 ),
    //                 ..Default::default()
    //             };
    //
    //             code_actions.push((
    //                 range,
    //                 CodeAction {
    //                     title: format!("Change to '{}'", item.new),
    //                     kind: Some(CodeActionKind::QUICKFIX),
    //                     edit: Some(edit),
    //                     ..Default::default()
    //                 },
    //             ));
    //         }
    //
    //         lsp_store.update_code_actions(code_actions.clone());
    //         lsp_store.update_diagnostics(diagnostics.clone());
    //     });
    // }

    // fn on_action_open(&mut self, _: &Open, window: &mut Window, cx: &mut Context<Self>) {
    //     let path = cx.prompt_for_paths(PathPromptOptions {
    //         files: true,
    //         directories: true,
    //         multiple: false,
    //         prompt: Some("Select a source file".into()),
    //     });
    //
    //     let view = cx.entity();
    //     cx.spawn_in(window, async move |_, window| {
    //         let path = path.await.ok()?.ok()??.iter().next()?.clone();
    //
    //         window
    //             .update(|window, cx| Self::open_file(view, path, window, cx))
    //             .ok()
    //     })
    //     .detach();
    // }

    // fn open_file(
    //     view: Entity<Self>,
    //     path: PathBuf,
    //     window: &mut Window,
    //     cx: &mut App,
    // ) -> Result<()> {
    //     let language = path
    //         .extension()
    //         .and_then(|ext| ext.to_str())
    //         .unwrap_or_default();
    //     let language = Lang::from_extension(&language);
    //     let content = std::fs::read_to_string(&path)?;
    //
    //     window
    //         .spawn(cx, async move |window| {
    //             _ = view.update_in(window, |this, window, cx| {
    //                 _ = this.editor.update(cx, |this, cx| {
    //                     this.set_highlighter(language.name().to_string(), cx);
    //                     this.set_value(content, window, cx);
    //                 });
    //
    //                 this.language = language;
    //                 cx.notify();
    //             });
    //         })
    //         .detach();
    //
    //     Ok(())
    // }

    // fn render_file_tree(&self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    //     let view = cx.entity();
    //     tree(
    //         &self.tree_state,
    //         move |ix, entry, _selected, _window, cx| {
    //             view.update(cx, |_, cx| {
    //                 let item = entry.item();
    //                 let icon = if !entry.is_folder() {
    //                     IconName::File
    //                 } else if entry.is_expanded() {
    //                     IconName::FolderOpen
    //                 } else {
    //                     IconName::Folder
    //                 };
    //
    //                 ListItem::new(ix)
    //                     .w_full()
    //                     .rounded(cx.theme().radius)
    //                     .py_0p5()
    //                     .px_2()
    //                     .pl(px(16.) * entry.depth() + px(8.))
    //                     .child(h_flex().gap_2().child(icon).child(item.label.clone()))
    //                     .on_click(cx.listener({
    //                         let item = item.clone();
    //                         move |_, _, _window, cx| {
    //                             if item.is_folder() {
    //                                 return;
    //                             }
    //
    //                             Self::open_file(
    //                                 cx.entity(),
    //                                 PathBuf::from(item.id.as_str()),
    //                                 _window,
    //                                 cx,
    //                             )
    //                             .ok();
    //
    //                             cx.notify();
    //                         }
    //                     }))
    //             })
    //         },
    //     )
    //     .text_sm()
    //     .p_1()
    //     .bg(cx.theme().sidebar)
    //     .text_color(cx.theme().sidebar_foreground)
    //     .h_full()
    // }
}

impl Render for KlabEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Update diagnostics
        if self.lsp_store.is_dirty() {
            let diagnostics = self.lsp_store.diagnostics();
            self.editor.update(cx, |state, cx| {
                if let Some(set) = state.diagnostics_mut() {
                    set.clear();
                    set.extend(diagnostics);
                }
                cx.notify();
            });
        }

        Editor::new(&self.editor)
            .readonly(self.readonly)
            .bordered(false)
            .p_0()
            .h(relative(1.))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .into_any_element()
    }
}
