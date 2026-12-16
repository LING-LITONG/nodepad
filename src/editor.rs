use crate::{
    document::{Document, Endings, Version},
    language::{self, Language, PLAIN},
};
use gpui_kit::{
    App, Context, Entity, KeyBinding, PromptButton, PromptLevel, SharedString, Window,
    assets::IconName,
    component::{
        ActiveTheme, Icon, Sizable, TitleBar,
        button::{Button, ButtonVariants},
        input::{Editor as CodeEditor, EditorState, Enter, InputEvent, InputState, Rope, RopeExt},
    },
    div,
    prelude::*,
    px, relative,
};
use std::path::{Path, PathBuf};

mod external;
mod files;
mod indent;
mod navigation;
mod save;

gpui_kit::actions!(nodepad, [Save, SaveAs, GoToLine, NewFile, OpenFile]);

pub fn init(cx: &mut App) {
    language::register_grammars();
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewFile, None),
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

enum Transition {
    New,
    Open(PathBuf),
    Close,
}

enum Activity {
    Idle,
    Opening,
    Prompt,
    Saving { next: Option<Rope> },
}

struct Buffer {
    document: Document,
    text: Entity<EditorState>,
    language: Language,
    dirty: bool,
    external: Option<Version>,
    dismissed: Option<Version>,
}

pub struct Editor {
    buffer: Buffer,
    recent: crate::recent::RecentFiles,
    dragging: Option<gpui_kit::ExternalPaths>,
    startup_error: Option<String>,
    code_font: SharedString,
    jump: Option<Entity<InputState>>,
    activity: Activity,
}

impl Buffer {
    fn new(document: Document, window: &mut Window, cx: &mut Context<Editor>) -> Self {
        let language = Language::detect(document.path.as_deref());
        let text = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .language(language.id)
                .tab_size(language.tab_size(false))
                .auto_close(false)
                .smart_indent(language.smart_indent())
                .folding(false)
                .default_value(document.text.clone());
            state.focus(window, cx);
            state
        });
        cx.subscribe_in(&text, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) && this.is_dirty(cx) != this.buffer.dirty {
                this.refresh(window, cx);
            }
        })
        .detach();

        Self {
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
        initial: Result<Document, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        match initial {
            Ok(doc) => Self::new(doc, window, cx),
            Err(reason) => {
                let mut editor = Self::new(Document::default(), window, cx);
                editor.startup_error = Some(reason);
                window.set_window_title("无法打开文件 — Nodepad");
                editor
            }
        }
    }

    fn new(document: Document, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let handle = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            handle
                .update(cx, |editor, cx| editor.should_close(window, cx))
                .unwrap_or(true)
        });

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
        let mut editor = Self {
            recent,
            dragging: None,
            buffer: Buffer::new(document, window, cx),
            startup_error: None,
            code_font: crate::code_font::select(cx),
            jump: None,
            activity: Activity::Idle,
        };
        editor.refresh(window, cx);
        editor
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.language == language {
            return;
        }
        self.buffer.language = language;
        self.buffer.text.update(cx, |text, cx| {
            text.set_highlighter(language.id, cx);
            text.set_tab_size(language.tab_size(false), cx);
            text.set_smart_indent(language.smart_indent(), window, cx);
        });
        cx.notify();
    }

    fn name(&self) -> Option<&str> {
        self.buffer.document.path.as_deref()?.file_name()?.to_str()
    }

    fn label(&self) -> String {
        let name = self.name().unwrap_or("未命名");
        if self.buffer.document.format.read_only() {
            format!("{name}（只读）")
        } else if self.buffer.dirty {
            format!("{name} *")
        } else {
            name.to_owned()
        }
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.buffer.text.read(cx).text() != self.buffer.document.text.as_str()
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.dirty = self.is_dirty(cx);
        if self.buffer.dirty {
            self.startup_error = None;
        }
        window.set_window_title(&format!("{} — Nodepad", self.label()));
        cx.notify();
    }

    fn focus_text(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer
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
            &[PromptButton::ok("确定")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let _ = alert.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                editor.focus_text(window, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let format = self.buffer.document.format;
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
            .on_action(cx.listener(|editor, _: &NewFile, window, cx| {
                editor.request(Transition::New, window, cx)
            }))
            .on_action(
                cx.listener(|editor, _: &OpenFile, window, cx| editor.choose_file(window, cx)),
            )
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
                    .child(
                        // Keep the filename out of the bar's intrinsic width so
                        // a long name cannot push the window controls off screen.
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pr_2()
                            .min_w_0()
                            .child(self.file_menu(cx))
                            .child(div().w(px(1.)).h(px(15.)).bg(theme.border).flex_shrink_0())
                            .child(
                                Icon::new(if self.buffer.language == PLAIN {
                                    IconName::FileText
                                } else {
                                    IconName::FileCode
                                })
                                .text_color(theme.primary),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .child(self.name().unwrap_or("未命名").to_owned()),
                            )
                            .when(self.buffer.dirty, |row| {
                                row.child(div().flex_shrink_0().child("*"))
                            }),
                    ),
            )
            .when_some(self.startup_error.clone(), |column, reason| {
                column.child(
                    div()
                        .p_3()
                        .bg(theme.muted)
                        .text_sm()
                        .child("无法打开文件")
                        .child(div().text_color(theme.danger).child(reason)),
                )
            })
            .when_some(self.buffer.external, |column, version| {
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
                    .capture_action(cx.listener(Self::before_enter))
                    .child(
                        CodeEditor::new(&self.buffer.text)
                            .aria_label("正文")
                            .w_full()
                            .h(relative(1.))
                            .appearance(false)
                            .bordered(false)
                            .readonly(format.read_only())
                            .font_family(self.code_font.clone())
                            .text_size(crate::code_font::SIZE),
                    ),
            )
            .child(self.status_bar(window, cx))
    }
}

#[cfg(test)]
mod tests;
