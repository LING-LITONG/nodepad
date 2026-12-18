use crate::{
    OpenError,
    document::{Document, Encoding, Endings, Format, Version},
    i18n::UiLanguage,
    language::{self, Language, PLAIN},
    settings::EditorSettings,
};
use gpui_kit::{
    App, Context, Entity, KeyBinding, PromptButton, PromptLevel, SharedString, Window,
    assets::IconName,
    base::input::{AddCursorAbove, AddCursorBelow},
    component::{
        ActiveTheme, Icon, Sizable, TitleBar, WindowExt,
        button::{Button, ButtonVariants},
        input::{
            Editor as CodeEditor, EditorState, Enter, Indent, IndentInline, InputEditsEvent,
            InputEvent, InputState, Outdent, OutdentInline, Rope, RopeExt,
        },
    },
    div,
    prelude::*,
    px, relative,
};
use std::path::{Path, PathBuf};

mod appearance;
mod brackets;
mod chrome;
mod close;
mod external;
mod files;
mod find;
mod folds;
mod indent;
mod lines;
mod multi;
mod navigation;
mod preferences;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod prompt;
mod save;
mod tabs;
mod themes;

use appearance::Zoom;
use folds::FoldAction;
use lines::LineAction;
use multi::SelectWord;

gpui_kit::actions!(
    nodepad,
    [
        Save,
        SaveAs,
        GoToLine,
        NewFile,
        OpenFile,
        OpenSettings,
        NextTab,
        PreviousTab,
        CloseTab,
        ToggleAppearance,
        ToggleAutoClose,
        ToggleIndentGuides
    ]
);

pub fn init(cx: &mut App) {
    language::register_grammars();
    cx.bind_keys([
        // Desktop backends can report shifted brackets as the resulting symbols.
        KeyBinding::new("ctrl-{", FoldAction::Fold, None),
        KeyBinding::new("ctrl-}", FoldAction::Unfold, None),
        KeyBinding::new("ctrl-shift-[", FoldAction::Fold, None),
        KeyBinding::new("ctrl-shift-]", FoldAction::Unfold, None),
        KeyBinding::new("f11", chrome::ViewAction::Focus, None),
        KeyBinding::new("ctrl-d", SelectWord::Next, None),
        KeyBinding::new("ctrl-shift-l", SelectWord::All, None),
        #[cfg(not(target_os = "windows"))]
        KeyBinding::new("ctrl-alt-up", AddCursorAbove, None),
        #[cfg(not(target_os = "windows"))]
        KeyBinding::new("ctrl-alt-down", AddCursorBelow, None),
        KeyBinding::new("ctrl-/", LineAction::Comment, None),
        KeyBinding::new("alt-up", LineAction::Up, None),
        KeyBinding::new("alt-down", LineAction::Down, None),
        KeyBinding::new("ctrl-shift-d", LineAction::Duplicate, None),
        KeyBinding::new("ctrl-shift-k", LineAction::Delete, None),
        KeyBinding::new("ctrl-,", ToggleAppearance, None),
        KeyBinding::new("ctrl-=", Zoom::In, None),
        KeyBinding::new("ctrl-shift-=", Zoom::In, None),
        KeyBinding::new("ctrl-+", Zoom::In, None),
        KeyBinding::new("ctrl--", Zoom::Out, None),
        KeyBinding::new("ctrl-0", Zoom::Reset, None),
        KeyBinding::new("ctrl-n", NewFile, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-o", OpenFile, None),
        KeyBinding::new("ctrl-g", GoToLine, None),
        KeyBinding::new("ctrl-s", Save, None),
        KeyBinding::new("ctrl-shift-s", SaveAs, None),
    ]);
}

#[derive(Clone, Copy, PartialEq)]
enum SaveMode {
    Current,
    As,
    Confirmed(Version),
}

enum Closing {
    Tab,
    Window(Vec<(gpui_kit::EntityId, Rope)>),
}

enum Activity {
    Idle,
    Opening,
    Prompt,
    Saving { next: Option<Rope> },
}

// GPUI lays out soft wrapping for the entire buffer before the first frame.
// Classify the decoded text once, so typing and saving never change its layout.
const LARGE_FILE_BYTES: usize = 2 * 1024 * 1024;

struct Buffer {
    // None follows the shared preference. Large files have a tab-local choice.
    large_file_wrap: Option<bool>,
    untitled: usize,
    document: Document,
    save_format: Format,
    find: Option<find::FindBar>,
    last_regex: Option<String>,
    text: Entity<EditorState>,
    language: Language,
    brackets: brackets::BracketMatch,
    words: multi::WordHighlights,
    dirty: bool,
    external: Option<Version>,
    dismissed: Option<Version>,
}

pub struct Editor {
    tabs: Vec<Buffer>,
    active: usize,
    placeholder: bool,
    tab_scroll: gpui_kit::ScrollHandle,
    recent: crate::recent::RecentFiles,
    dragging: Option<gpui_kit::ExternalPaths>,
    ui: UiLanguage,
    settings: EditorSettings,
    themes: themes::Library,
    startup_error: Option<OpenError>,
    code_font: SharedString,
    appearance_open: bool,
    focus_mode: bool,
    collapsed_folders: std::collections::HashSet<PathBuf>,
    wheel_delta: f32,
    jump: Option<Entity<InputState>>,
    activity: Activity,
}

impl EditorSettings {
    fn apply(
        &self,
        state: &mut EditorState,
        language: Language,
        window: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        state.set_auto_close(self.auto_close && language.is_code(), window, cx);
        state.set_indent_guides(self.indent_guides && language.is_code(), window, cx);
    }
}

impl Buffer {
    fn new(
        document: Document,
        settings: &EditorSettings,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Self {
        let language = Language::detect(document.path.as_deref());
        let large_file_wrap = (document.text.len() >= LARGE_FILE_BYTES).then_some(false);
        let text = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language.id)
                .line_number(!settings.layout.hide_numbers)
                .tab_size(settings.tab_size(language, false))
                .soft_wrap(large_file_wrap.unwrap_or(settings.appearance.soft_wrap))
                .show_whitespaces(settings.appearance.show_spaces)
                .auto_close(settings.auto_close && language.is_code())
                .indent_guides(settings.indent_guides && language.is_code())
                .smart_indent(language.is_code())
                .folding(language.is_code())
                .default_value(document.text.clone())
        });
        cx.subscribe_in(
            &text,
            window,
            |editor, sender, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                if let Some(index) = editor.tabs.iter().position(|tab| tab.text == *sender) {
                    let tab = &mut editor.tabs[index];
                    if let Some(bar) = &mut tab.find {
                        bar.edited(sender, cx);
                    }
                    let dirty = tab.is_dirty(cx);
                    if dirty != tab.dirty {
                        tab.dirty = dirty;
                        editor.placeholder = false;
                        if index == editor.active {
                            editor.refresh(window, cx);
                        } else {
                            cx.notify();
                        }
                    }
                }
            },
        )
        .detach();

        cx.subscribe(&text, |editor, sender, event: &InputEditsEvent, cx| {
            if let Some(tab) = editor.tabs.iter_mut().find(|tab| tab.text == sender) {
                tab.brackets.edited(event);
                tab.words.edited(cx);
            }
        })
        .detach();
        cx.observe_in(&text, window, |_, sender, window, cx| {
            // Finish all edits in this turn before querying the syntax tree.
            cx.defer_in(window, move |editor, _, cx| {
                if let Some(tab) = editor.tabs.iter_mut().find(|tab| tab.text == sender) {
                    folds::reveal_targets(&sender, cx);
                    tab.brackets.update(&sender, tab.language, cx);
                    tab.words.update(&sender, cx);
                    if tab.find.is_some() {
                        cx.notify();
                    }
                }
            });
        })
        .detach();

        Self {
            untitled: 1,
            large_file_wrap,
            brackets: brackets::BracketMatch::new(&text, cx),
            words: multi::WordHighlights::new(&text, cx),
            save_format: document.format,
            find: None,
            last_regex: None,
            document,
            text,
            language,
            dirty: false,
            external: None,
            dismissed: None,
        }
    }
}

impl Editor {
    pub fn start(
        initial: Result<Document, OpenError>,
        ui: UiLanguage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (document, startup_error) = match initial {
            Ok(doc) => (doc, None),
            Err(err) => (Document::default(), Some(err)),
        };
        let handle = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            handle
                .update(cx, |editor, cx| editor.should_close(window, cx))
                .unwrap_or(true)
        });

        cx.observe_window_bounds(window, |editor, _, cx| {
            editor.tab_scroll.scroll_to_item(editor.active);
            cx.notify();
        })
        .detach();

        cx.observe_window_activation(window, |editor, window, cx| {
            if window.is_window_active() {
                editor.check_disk(window, cx);
            }
        })
        .detach();

        let mut recent = crate::recent::RecentFiles::new();
        if let Some(path) = &document.path {
            recent.record(path);
        }
        let mut settings = EditorSettings::load();
        let themes =
            themes::Library::restore(EditorSettings::theme_folder(), &mut settings.appearance);
        themes.apply(&settings.appearance, window, cx);
        cx.observe_window_appearance(window, |editor, window, cx| {
            if editor.settings.appearance.theme == crate::settings::ColorMode::System {
                editor.refresh_theme(window, cx);
            }
        })
        .detach();
        let mut editor = Self {
            recent,
            dragging: None,
            placeholder: document.path.is_none() && document.text.is_empty(),
            code_font: crate::code_font::select(settings.appearance.font.as_deref(), cx),
            tabs: vec![Buffer::new(document, &settings, window, cx)],
            settings,
            themes,
            active: 0,
            tab_scroll: gpui_kit::ScrollHandle::new(),
            ui,
            startup_error,
            appearance_open: false,
            focus_mode: false,
            collapsed_folders: Default::default(),
            wheel_delta: 0.,
            jump: None,
            activity: Activity::Idle,
        };
        editor.focus_text(window, cx);
        editor.refresh(window, cx);
        editor
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().language == language {
            return;
        }
        self.tabs[self.active].language = language;
        self.tabs[self.active].brackets.reset();
        self.current().text.update(cx, |text, cx| {
            text.unfold_all(cx);
            text.set_folding(language.is_code(), window, cx);
            text.set_highlighter(language.id, cx);
            text.set_tab_size(self.settings.tab_size(language, false), cx);
            text.set_smart_indent(language.is_code(), window, cx);
            self.settings.apply(text, language, window, cx);
        });
        cx.notify();
    }

    fn apply_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            tab.text.update(cx, |text, cx| {
                self.settings.apply(text, tab.language, window, cx)
            });
        }
        self.save_settings(window, cx);
    }

    fn save_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = self.settings.persist() {
            self.show_error(self.ui.settings_failed(), &err.to_string(), window, cx);
        }
        cx.notify();
    }

    fn current(&self) -> &Buffer {
        &self.tabs[self.active]
    }

    fn label(&self) -> String {
        if self.startup_error.is_some() {
            return self.ui.open_failed().to_owned();
        }
        self.current().label(self.ui)
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.current().is_dirty(cx)
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs[self.active].dirty = self.is_dirty(cx);
        // Saving under another name or showing a dirty indicator changes tab width.
        self.tab_scroll.scroll_to_item(self.active);
        if self.current().dirty {
            self.startup_error = None;
        }
        window.set_window_title(&format!("{} — Nodepad", self.label()));
        cx.notify();
    }

    fn focus_text(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.current()
            .text
            .update(cx, |text, cx| text.focus(window, cx));
    }

    fn show_error(
        &mut self,
        title: &str,
        reason: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activity = Activity::Prompt;
        let alert = window.prompt(
            PromptLevel::Critical,
            title,
            Some(reason),
            &[PromptButton::ok(self.ui.ok())],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let _ = alert.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                if !window.has_active_dialog(cx) {
                    editor.focus_text(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let format = self.current().document.format;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            // GPUI suppresses hover (and therefore on_drop) after a keypress.
            // Native FileDrop events don't reset that state like mouse moves do.
            .on_drag_move(cx.listener(
                |editor, event: &gpui_kit::DragMoveEvent<gpui_kit::ExternalPaths>, _, cx| {
                    editor.dragging = Some(event.drag(cx).clone());
                },
            ))
            .on_file_drop_exit(cx.listener(|editor, _, _, _| editor.dragging = None))
            .on_mouse_up_out(
                gpui_kit::MouseButton::Left,
                cx.listener(|editor, _, window, cx| {
                    if let Some(paths) = editor.dragging.take()
                        && cx.has_active_drag()
                    {
                        editor.drop_files(&paths, window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .on_drop(cx.listener(Self::drop_files))
            .on_action(cx.listener(Self::zoom))
            .on_action(cx.listener(Self::change_layout))
            .capture_action(cx.listener(
                |editor, _: &gpui_kit::component::input::Search, window, cx| {
                    editor.show_find(false, window, cx)
                },
            ))
            .capture_action(cx.listener(
                |editor, _: &gpui_kit::component::input::Replace, window, cx| {
                    editor.show_find(true, window, cx)
                },
            ))
            .on_action(cx.listener(|editor, _: &ToggleAppearance, window, cx| {
                editor.toggle_appearance(window, cx)
            }))
            .on_action(cx.listener(|editor, _: &ToggleAutoClose, window, cx| {
                editor.settings.auto_close = !editor.settings.auto_close;
                editor.apply_settings(window, cx);
            }))
            .on_action(cx.listener(|editor, _: &ToggleIndentGuides, window, cx| {
                editor.settings.indent_guides = !editor.settings.indent_guides;
                editor.apply_settings(window, cx);
            }))
            .on_action(cx.listener(|editor, _: &NextTab, window, cx| {
                editor.switch_to((editor.active + 1) % editor.tabs.len(), window, cx)
            }))
            .on_action(cx.listener(|editor, _: &PreviousTab, window, cx| {
                editor.switch_to(
                    (editor.active + editor.tabs.len() - 1) % editor.tabs.len(),
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|editor, _: &CloseTab, window, cx| {
                editor.close_tab(editor.active, window, cx)
            }))
            .on_action(cx.listener(|editor, _: &NewFile, window, cx| editor.new_tab(window, cx)))
            .on_action(
                cx.listener(|editor, _: &OpenFile, window, cx| editor.choose_file(window, cx)),
            )
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(|editor, _: &GoToLine, window, cx| editor.open_jump(window, cx)))
            .on_action(cx.listener(|editor, _: &Save, window, cx| {
                editor.save(SaveMode::Current, window, cx)
            }))
            .on_action(
                cx.listener(|editor, _: &SaveAs, window, cx| editor.save(SaveMode::As, window, cx)),
            )
            .child(
                TitleBar::new()
                    .on_close_window(cx.listener(|this, _, window, cx| {
                        if this.should_close(window, cx) {
                            window.remove_window();
                        }
                    }))
                    .h(px(32.))
                    .child(self.menu_bar(window, cx)),
            )
            .when(self.toolbar() == crate::settings::Toolbar::Full, |column| {
                column.child(self.full_toolbar(window, cx))
            })
            .when(
                !self.focus_mode && !self.settings.layout.hide_tabs,
                |column| column.child(self.tab_bar(cx)),
            )
            .when_some(self.startup_error.as_ref(), |column, reason| {
                column.child(
                    div()
                        .p_3()
                        .bg(theme.muted)
                        .text_sm()
                        .child(self.ui.open_failed())
                        .child(
                            div()
                                .text_color(theme.danger)
                                .child(reason.message(self.ui)),
                        ),
                )
            })
            .when_some(self.current().external, |column, version| {
                column.child(self.external_bar(version, cx))
            })
            .when(self.jump.is_some(), |column| {
                column.child(self.jump_bar(cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .flex()
                    .relative()
                    .when(
                        self.settings.layout.file_tree && !self.focus_mode && !self.appearance_open,
                        |body| body.child(self.file_tree(window, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .relative()
                            .overflow_hidden()
                            .child(self.zoom_layer(cx))
                            .when(self.current().find.is_some(), |area| {
                                area.capture_action(cx.listener(
                                    |editor, _: &gpui_kit::component::input::Escape, window, cx| {
                                        if !editor.current().text.read(cx).is_composing() {
                                            cx.stop_propagation();
                                            editor.close_find(window, cx);
                                        }
                                    },
                                ))
                            })
                            .on_action(cx.listener(Self::edit_lines))
                            .on_action(cx.listener(Self::select_word))
                            .on_action(cx.listener(Self::change_fold))
                            .capture_action(cx.listener(|editor, _: &AddCursorAbove, _, cx| {
                                if editor.current().text.read(cx).is_composing() {
                                    cx.stop_propagation();
                                }
                            }))
                            .capture_action(cx.listener(|editor, _: &AddCursorBelow, _, cx| {
                                if editor.current().text.read(cx).is_composing() {
                                    cx.stop_propagation();
                                }
                            }))
                            .capture_action(cx.listener(|editor, _: &IndentInline, window, cx| {
                                editor.indent_lines(LineAction::Indent, true, window, cx)
                            }))
                            .capture_action(cx.listener(|editor, _: &OutdentInline, window, cx| {
                                editor.indent_lines(LineAction::Outdent, false, window, cx)
                            }))
                            .capture_action(cx.listener(|editor, _: &Indent, window, cx| {
                                editor.indent_lines(LineAction::Indent, false, window, cx)
                            }))
                            .capture_action(cx.listener(|editor, _: &Outdent, window, cx| {
                                editor.indent_lines(LineAction::Outdent, false, window, cx)
                            }))
                            .capture_action(cx.listener(Self::before_enter))
                            .child(
                                CodeEditor::new(&self.current().text)
                                    .aria_label(self.ui.contents())
                                    .w_full()
                                    .h(relative(1.))
                                    .appearance(false)
                                    .bordered(false)
                                    .readonly(format.read_only())
                                    .font_family(self.code_font.clone())
                                    .gutter_style(self.gutter(cx))
                                    .line_height(relative(1.375))
                                    .text_size(px(self.settings.appearance.font_size as f32)),
                            )
                            .when(self.settings.appearance.show_endings, |area| {
                                area.child(self.ending_marks())
                            }),
                    )
                    .when_some(self.current().find.as_ref(), |area, bar| {
                        area.child(self.find_bar(bar, cx))
                    })
                    .when(self.appearance_open, |row| {
                        row.child(self.appearance_panel(window, cx))
                    }),
            )
            .when(
                !self.focus_mode && !self.settings.layout.hide_status,
                |column| column.child(self.status_bar(window, cx)),
            )
    }
}

#[cfg(test)]
#[path = "../tests/ui/mod.rs"]
mod tests;
