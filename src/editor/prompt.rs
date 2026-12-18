//! In-window prompts on Linux. Other desktops keep their native dialogs.
use super::*;
use gpui_kit::{
    EventEmitter, FocusHandle, Focusable, KeyDownEvent, PromptResponse, ScrollHandle,
    base::{FocusTrapElement, StyledExt, TestSupportExt as _},
    component::scroll::ScrollableElement,
    rgba,
};

pub(crate) fn install(cx: &mut App) {
    cx.set_prompt_builder(|_, title, detail, actions, handle, window, cx| {
        let prompt = cx.new(|cx| FilePrompt {
            title: title.to_owned(),
            detail: detail.unwrap_or_default().to_owned(),
            actions: actions.to_vec(),
            container: cx.focus_handle(),
            focus: actions.iter().map(|_| cx.focus_handle()).collect(),
            scroll: ScrollHandle::new(),
        });
        handle.with_view(prompt, window, cx)
    });
}

struct FilePrompt {
    title: String,
    detail: String,
    actions: Vec<PromptButton>,
    container: FocusHandle,
    focus: Vec<FocusHandle>,
    scroll: ScrollHandle,
}

impl EventEmitter<PromptResponse> for FilePrompt {}

impl Focusable for FilePrompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        // The first action is Save, OK, or Cancel for destructive conflicts.
        self.focus[0].clone()
    }
}

impl FilePrompt {
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let key = &event.keystroke;
        // The focus trap handles Tab and Shift+Tab. Ctrl+Space can switch IMEs.
        if key.modifiers.modified() {
            return;
        }
        let current = self
            .focus
            .iter()
            .position(|f| f.is_focused(window))
            .unwrap_or(0);
        let count = self.actions.len();
        match key.key.as_str() {
            "escape" => {
                if let Some(i) = self.actions.iter().position(PromptButton::is_cancel) {
                    cx.emit(PromptResponse(i));
                } else if count == 1 {
                    cx.emit(PromptResponse(0));
                }
            }
            "enter" | "space" if !event.is_held => cx.emit(PromptResponse(current)),
            "left" | "right" => {
                let next = if key.key == "left" {
                    current + count - 1
                } else {
                    current + 1
                };
                window.focus(&self.focus[next % count], cx);
                cx.notify();
            }
            "pageup" | "pagedown" => {
                let mut offset = self.scroll.offset();
                let step = self.scroll.bounds().size.height * 0.8;
                offset.y += if key.key == "pageup" { step } else { -step };
                self.scroll.set_offset(offset);
                cx.notify();
            }
            _ => {}
        }
    }
}

impl Render for FilePrompt {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let theme = cx.theme();
        let buttons = self.actions.iter().enumerate().map(|(i, action)| {
            Button::new(("prompt-button", i))
                .label(action.label().clone())
                .small()
                .min_w(px(72.))
                .track_focus(&self.focus[i])
                .when(self.focus[i].is_focused(window), |b| b.primary())
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(PromptResponse(i))))
        });
        div()
            .size_full()
            .occlude()
            .bg(rgba(0x10182055))
            .flex()
            .items_center()
            .justify_center()
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .id("file-prompt")
                    .role(gpui_kit::Role::AlertDialog)
                    .aria_label(self.title.clone())
                    .aria_description(self.detail.clone())
                    .test_support()
                    .w((size.width - px(24.)).min(px(508.)))
                    .rounded_lg()
                    .shadow_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .text_color(theme.foreground)
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().font_semibold().child(self.title.clone()))
                    .child(
                        div()
                            .id("prompt-detail")
                            .test_support()
                            .w_full()
                            .max_h(size.height - px(152.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .vertical_scrollbar(&self.scroll)
                            .pr_3()
                            .text_sm()
                            .whitespace_normal()
                            .child(
                                div()
                                    .id("prompt-text")
                                    .test_support()
                                    .w_full()
                                    .child(self.detail.clone()),
                            ),
                    )
                    .child(div().flex().justify_end().gap_2().children(buttons))
                    .focus_trap("file-prompt", &self.container),
            )
    }
}
