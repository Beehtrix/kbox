use std::{
    ops::Range,
    sync::{Arc, RwLock},
};

use gpui_kit::component::{
    ActiveTheme,
    highlighter::{Diagnostic, Language},
    input::{Editor, EditorState, InputState, TabSize},
};
use gpui_kit::*;
use lsp_types::{CompletionItem, CompletionTextEdit, InsertReplaceEdit};

pub type CodeActionEntry = (Range<usize>, lsp_types::CodeAction);

#[allow(dead_code)]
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

#[allow(dead_code)]
#[derive(Clone)]
pub struct InMemoryLspStore {
    completions: Arc<Vec<CompletionItem>>,
    code_actions: Arc<RwLock<Vec<CodeActionEntry>>>,
    diagnostics: Arc<RwLock<Vec<Diagnostic>>>,
    dirty: Arc<RwLock<bool>>,
}

impl InMemoryLspStore {
    pub fn new() -> Self {
        Self {
            completions: Arc::new(vec![]),
            code_actions: Arc::new(RwLock::new(vec![])),
            diagnostics: Arc::new(RwLock::new(vec![])),
            dirty: Arc::new(RwLock::new(false)),
        }
    }

    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        let guard = self.diagnostics.read().unwrap();
        guard.clone()
    }

    pub fn update_diagnostics(&self, diagnostics: Vec<Diagnostic>) {
        let mut guard = self.diagnostics.write().unwrap();
        *guard = diagnostics;
        *self.dirty.write().unwrap() = true;
    }

    pub fn code_actions(&self) -> Vec<CodeActionEntry> {
        let guard = self.code_actions.read().unwrap();
        guard.clone()
    }

    pub fn update_code_actions(&self, code_actions: Vec<CodeActionEntry>) {
        let mut guard = self.code_actions.write().unwrap();
        *guard = code_actions;
        *self.dirty.write().unwrap() = true;
    }

    pub fn is_dirty(&self) -> bool {
        let guard = self.dirty.read().unwrap();
        *guard
    }
}

impl Default for InMemoryLspStore {
    fn default() -> Self {
        Self::new()
    }
}

pub fn completion_item(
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

        editor.update(cx, |_state, cx| {
            cx.notify();
        });

        // Focus the editor on startup so that actions (e.g. Open) can bubble
        // up through this view's element tree and reach their handlers.
        let focus_handle = editor.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });

        let go_to_line_state = cx.new(|cx| InputState::new(window, cx));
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

    pub fn editor_state(&self) -> &Entity<EditorState> {
        &self.editor
    }

    pub fn lsp_store(&self) -> &InMemoryLspStore {
        &self.lsp_store
    }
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
