use crate::document::Document;
use gpui_kit::{
    Context, Entity, SharedString, Window,
    assets::IconName,
    component::{
        ActiveTheme, Icon, TitleBar,
        input::{Textarea, TextareaState},
    },
    div,
    prelude::*,
    px, relative,
};

const TRIAL: &str = "仅试用，修改不会保存";
const READ_ONLY: &str = "混合换行，只读";

fn window_title(name: &str, read_only: bool) -> String {
    format!("{name} — {}", if read_only { READ_ONLY } else { TRIAL })
}

pub enum Page {
    Text(Entity<Editor>),
    Error(SharedString),
}

impl Page {
    pub fn new(
        initial: Result<(String, Document), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        match initial {
            Ok((name, doc)) => Self::Text(cx.new(|cx| Editor::new(name, doc, window, cx))),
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

pub struct Editor {
    name: SharedString,
    text: Entity<TextareaState>,
    read_only: bool,
}

impl Editor {
    pub fn new(name: String, doc: Document, window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title(&window_title(&name, doc.format.read_only()));
        let text = cx.new(|cx| {
            let state = TextareaState::new(window, cx).default_value(doc.text);
            state.focus(window, cx);
            state
        });
        Self {
            name: name.into(),
            text,
            read_only: doc.format.read_only(),
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                TitleBar::new().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(Icon::new(IconName::FileText).text_color(theme.primary))
                        .child(div().truncate().text_sm().child(self.name.clone())),
                ),
            )
            .child(
                div().flex_1().min_h_0().px_5().py_4().child(
                    Textarea::new(&self.text)
                        .aria_label("正文")
                        .w_full()
                        .h(relative(1.))
                        .appearance(false)
                        .bordered(false)
                        .readonly(self.read_only)
                        .text_size(px(16.)),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(if self.read_only {
                                IconName::Lock
                            } else {
                                IconName::Info
                            }))
                            .child(if self.read_only { READ_ONLY } else { TRIAL }),
                    )
                    .child("UTF-8"),
            )
    }
}

#[cfg(test)]
mod tests;
