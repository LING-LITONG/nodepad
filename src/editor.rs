use crate::{
    document::{Document, Endings},
    language::{self, Language, PLAIN},
};
use gpui_kit::{
    App, Context, Entity, KeyBinding, PromptButton, PromptLevel, SharedString, Window,
    assets::IconName,
    component::{
        ActiveTheme, Icon, Sizable, TitleBar,
        button::{Button, ButtonVariants},
        input::{Editor as CodeEditor, EditorState, Enter, InputEvent, Rope, RopeExt},
    },
    div,
    prelude::*,
    px, relative,
};
use std::path::Path;

gpui_kit::actions!(nodepad, [Save, SaveAs]);

pub fn init(cx: &mut App) {
    language::register_grammars();
    cx.bind_keys([
        KeyBinding::new("ctrl-s", Save, None),
        KeyBinding::new("ctrl-shift-s", SaveAs, None),
    ]);
}

pub enum Page {
    Text(Entity<Editor>),
    Error(SharedString),
}

impl Page {
    pub fn new(
        initial: Result<Document, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        match initial {
            Ok(doc) => Self::Text(cx.new(|cx| Editor::new(doc, window, cx))),
            Err(message) => {
                window.set_window_title("无法打开文件 — Nodepad");
                Self::Error(message.into())
            }
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Text(editor) => editor.clone().into_any_element(),
            Self::Error(message) => div()
                .size_full()
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .child(TitleBar::new().child("Nodepad"))
                .child(
                    div()
                        .p_6()
                        .child("无法打开文件")
                        .child(div().mt_2().text_sm().child(message.clone())),
                )
                .into_any_element(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum SaveMode {
    Current,
    As,
    BeforeClose,
}

enum Activity {
    Idle,
    Prompt,
    Saving { next: Option<Rope> },
}

pub struct Editor {
    document: Document,
    text: Entity<EditorState>,
    language: Language,
    dirty: bool,
    activity: Activity,
}

impl Editor {
    fn new(document: Document, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let language = Language::detect(document.path.as_deref());
        let text = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .language(language.id)
                .tab_size(language.tab_size(false))
                .auto_close(false)
                .smart_indent(language != PLAIN)
                .folding(false)
                .default_value(document.text.clone());
            state.focus(window, cx);
            state
        });
        cx.subscribe_in(&text, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) && this.is_dirty(cx) != this.dirty {
                this.refresh(window, cx);
            }
        })
        .detach();

        let handle = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            handle
                .update(cx, |editor, cx| editor.should_close(window, cx))
                .unwrap_or(true)
        });

        let mut editor = Self {
            document,
            text,
            language,
            dirty: false,
            activity: Activity::Idle,
        };
        editor.refresh(window, cx);
        editor
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        if self.language == language {
            return;
        }
        self.language = language;
        self.text.update(cx, |text, cx| {
            text.set_highlighter(language.id, cx);
            text.set_tab_size(language.tab_size(false), cx);
            text.set_smart_indent(language != PLAIN, window, cx);
        });
        cx.notify();
    }

    // Use the current line's indentation convention for the next level.
    fn before_enter(&mut self, action: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if action.secondary || self.document.format.read_only() {
            return;
        }
        if self.language == PLAIN {
            self.text
                .update(cx, |text, cx| text.replace("\n", window, cx));
            cx.stop_propagation();
            return;
        }
        let state = self.text.read(cx);
        let rope = state.text();
        let line = rope.slice_line(rope.offset_to_point(state.cursor()).row);
        let mut indent = line.chars().take_while(|c| *c == ' ' || *c == '\t');
        let hard_tabs = indent.next() == Some('\t') && indent.all(|c| c == '\t');
        let size = self.language.tab_size(hard_tabs);
        if state.indent_tab_size().hard_tabs != size.hard_tabs {
            self.text.update(cx, |text, cx| text.set_tab_size(size, cx));
        }
    }

    fn name(&self) -> Option<&str> {
        self.document.path.as_deref()?.file_name()?.to_str()
    }

    fn label(&self) -> String {
        let name = self.name().unwrap_or("未命名");
        if self.document.format.read_only() {
            format!("{name}（只读）")
        } else if self.dirty {
            format!("{name} *")
        } else {
            name.to_owned()
        }
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.text.read(cx).text() != self.document.text.as_str()
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dirty = self.is_dirty(cx);
        window.set_window_title(&format!("{} — Nodepad", self.label()));
        cx.notify();
    }

    // System close (including Alt+F4) and the Linux title-bar button share this guard.
    fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(self.activity, Activity::Idle) {
            return false;
        }
        if !self.is_dirty(cx) {
            return true;
        }

        self.activity = Activity::Prompt;
        let name = self.name().unwrap_or("未命名");
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("要保存对“{name}”的修改吗？"),
            Some("选择放弃将丢失未保存的修改。"),
            &[
                PromptButton::ok("保存"),
                PromptButton::new("放弃"),
                PromptButton::cancel("取消"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match choice {
                    Ok(0) => editor.save(SaveMode::BeforeClose, window, cx),
                    Ok(1) => window.remove_window(),
                    _ => editor.text.update(cx, |text, cx| text.focus(window, cx)),
                }
            });
        })
        .detach();
        false
    }

    fn save(&mut self, mode: SaveMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.format.read_only() {
            return;
        }
        // Share the buffer at the moment of the request, excluding later edits.
        let snapshot = self.text.read(cx).text().clone();
        match &mut self.activity {
            Activity::Saving { next } if mode == SaveMode::Current => *next = Some(snapshot),
            Activity::Idle => self.save_snapshot(snapshot, mode, window, cx),
            _ => {}
        }
    }

    fn save_snapshot(
        &mut self,
        snapshot: Rope,
        mode: SaveMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = self.document.path.clone();
        let chooser = if mode == SaveMode::As || path.is_none() {
            let directory = path
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or_else(|| Path::new(""));
            Some(cx.prompt_for_new_path(directory, Some(self.name().unwrap_or("未命名.txt"))))
        } else {
            if snapshot == self.document.text {
                if mode == SaveMode::BeforeClose && !self.is_dirty(cx) {
                    window.remove_window();
                }
                return;
            }
            None
        };
        self.activity = Activity::Saving { next: None };
        cx.notify();
        let format = self.document.format;
        cx.spawn_in(window, async move |this, cx| {
            let result: Result<Option<Document>, String> = async {
                let destination = match chooser {
                    Some(choice) => choice
                        .await
                        .map_err(|_| "无法打开保存对话框。".to_owned())?
                        .map_err(|err| err.to_string())?,
                    None => path,
                };
                let Some(path) = destination else {
                    return Ok(None);
                };
                cx.background_spawn(async move {
                    let text = snapshot.to_string();
                    format
                        .write(&path, &text)
                        .map_err(|err| format!("{}\n{err}", path.display()))?;
                    Ok(Some(Document {
                        path: Some(path),
                        text,
                        format,
                    }))
                })
                .await
            }
            .await;
            let _ = this.update_in(cx, |editor, window, cx| {
                let activity = std::mem::replace(&mut editor.activity, Activity::Idle);
                match result {
                    Ok(Some(saved)) => {
                        let changed_path = editor.document.path != saved.path;
                        editor.document = saved;
                        if changed_path {
                            editor.set_language(
                                Language::detect(editor.document.path.as_deref()),
                                window,
                                cx,
                            );
                        }
                        // Serialize writes to the newly committed path, including after Save As.
                        if let Activity::Saving { next: Some(next) } = activity
                            && next != editor.document.text
                        {
                            let follow_up = if mode == SaveMode::BeforeClose {
                                SaveMode::BeforeClose
                            } else {
                                SaveMode::Current
                            };
                            editor.refresh(window, cx);
                            editor.save_snapshot(next, follow_up, window, cx);
                            return;
                        }
                        if mode == SaveMode::BeforeClose && !editor.is_dirty(cx) {
                            window.remove_window();
                            return;
                        }
                    }
                    Ok(None) => (),
                    Err(reason) => editor.show_error(&reason, window, cx),
                }
                editor.refresh(window, cx);
            });
        })
        .detach();
    }

    fn show_error(&mut self, reason: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.activity = Activity::Prompt;
        let alert = window.prompt(
            PromptLevel::Critical,
            "保存失败，请重试或另存为。",
            Some(reason),
            &[PromptButton::ok("确定")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let _ = alert.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                editor.text.update(cx, |text, cx| text.focus(window, cx));
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let format = self.document.format;
        let encoding = if format.bom { "UTF-8 BOM" } else { "UTF-8" };
        let endings = match format.endings {
            Endings::Lf => "LF",
            Endings::CrLf => "CRLF",
            Endings::Mixed => "混合换行",
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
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
                            .child(Icon::new(IconName::FileText).text_color(theme.primary))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .child(self.name().unwrap_or("未命名").to_owned()),
                            )
                            .when(self.dirty, |row| {
                                row.child(div().flex_shrink_0().child("*"))
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .capture_action(cx.listener(Self::before_enter))
                    .child(
                        CodeEditor::new(&self.text)
                            .aria_label("正文")
                            .w_full()
                            .h(relative(1.))
                            .appearance(false)
                            .bordered(false)
                            .readonly(format.read_only())
                            .text_size(px(16.)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .h(px(36.))
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .when(format.read_only(), |row| {
                                row.child(Icon::new(IconName::Lock)).child("只读")
                            })
                            .when(!format.read_only(), |row| {
                                row.child(
                                    Button::new("save")
                                        .ghost()
                                        .small()
                                        .label(
                                            if matches!(self.activity, Activity::Saving { .. }) {
                                                "保存中…"
                                            } else {
                                                "保存"
                                            },
                                        )
                                        .tooltip("保存  Ctrl+S")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save(SaveMode::Current, window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("save-as")
                                        .ghost()
                                        .small()
                                        .label("另存为")
                                        .tooltip("另存为  Ctrl+Shift+S")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save(SaveMode::As, window, cx)
                                        })),
                                )
                            }),
                    )
                    .child(format!("{encoding}  ·  {endings}")),
            )
    }
}

#[cfg(test)]
mod tests;
