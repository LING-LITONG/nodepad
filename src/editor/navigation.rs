//! In-document navigation and syntax controls. All UI positions are one-based.
use super::*;
use gpui_kit::{
    Anchor, Focusable,
    base::TestSupportExt as _,
    component::{
        Selectable,
        input::{Escape, Input, InputState, Position},
        menu::DropdownMenu,
    },
};

impl Editor {
    pub(super) fn open_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.activity, Activity::Prompt) {
            return;
        }
        self.close_find(window, cx);
        let current = self.current().text.read(cx).cursor_position().line + 1;
        let input = self.jump.get_or_insert_with(|| {
            cx.new(|cx| InputState::new(window, cx).default_value(current.to_string()))
        });
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    fn cancel_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.jump = None;
        self.current()
            .text
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn target_line(&self, cx: &App) -> Option<u32> {
        let value = self.jump.as_ref()?.read(cx).value();
        let value = value.trim();
        if !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let row = value.parse::<u32>().ok()?.checked_sub(1)?;
        ((row as usize) < self.current().text.read(cx).text().lines_len()).then_some(row)
    }

    fn confirm_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.target_line(cx) {
            self.jump = None;
            self.current().text.update(cx, |state, cx| {
                let target = Position::new(row, 0);
                state.unfold_at(target, cx);
                state.set_cursor_position(target, window, cx);
            });
            cx.notify();
        } else if let Some(input) = &self.jump {
            input.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
        }
    }

    pub(super) fn jump_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let input = self.jump.as_ref().expect("jump bar is open");
        let lines = self.current().text.read(cx).text().lines_len();
        let valid = self.target_line(cx).is_some();
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .px_3()
            .h(px(42.))
            .flex_shrink_0()
            .bg(theme.muted)
            .border_b_1()
            .border_color(theme.border)
            .text_sm()
            .capture_action(cx.listener(|editor, _: &Escape, window, cx| {
                cx.stop_propagation();
                editor.cancel_jump(window, cx);
            }))
            .capture_action(cx.listener(|editor, _: &Enter, window, cx| {
                cx.stop_propagation();
                editor.confirm_jump(window, cx);
            }))
            .on_mouse_down_out(cx.listener(|editor, _, window, cx| {
                editor.cancel_jump(window, cx);
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(if valid {
                        theme.muted_foreground
                    } else {
                        theme.danger
                    })
                    .child(format!("{}  1–{lines}", self.ui.line())),
            )
            .child(
                div()
                    .w(px(96.))
                    .child(Input::new(input).small().aria_label(self.ui.go_to_line())),
            )
            .child(
                Button::new("go")
                    .small()
                    .primary()
                    .label(self.ui.go())
                    .on_click(cx.listener(|editor, _, window, cx| editor.confirm_jump(window, cx))),
            )
            .child(
                Button::new("cancel-jump")
                    .small()
                    .ghost()
                    .icon(IconName::X)
                    .tooltip(format!("{}  Esc", self.ui.cancel()))
                    .on_click(cx.listener(|editor, _, window, cx| editor.cancel_jump(window, cx))),
            )
    }

    fn language_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        Button::new("language")
            .ghost()
            .small()
            .compact()
            .h(px(22.))
            .icon(IconName::Code)
            .label(self.current().language.label(self.ui))
            .tooltip(self.ui.syntax())
            .dropdown_menu_with_anchor(Anchor::BottomLeft, self.syntax_choices(cx))
    }

    pub(super) fn status_bar(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let format = self.current().save_format;
        let encoding = format.encoding.label();
        let endings = match format.endings {
            Endings::Lf => "LF",
            Endings::CrLf => "CRLF",
            Endings::Mixed => self.ui.mixed(),
        };
        let state = self.current().text.read(cx);
        let position = state.cursor_position();
        let (line, column) = (position.line + 1, position.character + 1);
        let cursors = state.selections().len();
        let width = window.viewport_size().width;
        let compact_large = self.current().large_file_wrap.is_some() && width < px(800.);
        let location = if cursors > 1 {
            self.ui.cursor_count(cursors)
        } else if width >= px(550.) && !compact_large {
            self.ui.position(line, column)
        } else {
            format!("{line}:{column}")
        };
        let tab = state.indent_tab_size();
        let indent = if tab.hard_tabs {
            "Tab"
        } else {
            self.ui.spaces()
        };
        let zoom = self.settings.appearance.font_size * 100 / crate::settings::DEFAULT_SIZE;
        let ui = self.ui;
        let item = |id| {
            Button::new(id)
                .small()
                .compact()
                .ghost()
                .h(px(22.))
                .text_xs()
        };
        let divider = || chrome::divider(cx);
        let focus = state.focus_handle(cx);
        div()
            .id("status-bar")
            .test_support()
            .flex()
            .items_center()
            .h(px(24.))
            .px_2()
            .flex_shrink_0()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(chrome::surface(cx))
            .text_xs()
            .child(self.language_menu(cx))
            .child(divider())
            .child(
                item("location")
                    .label(location)
                    .tooltip(format!("{}  Ctrl+G", ui.go_to_line()))
                    .on_click(cx.listener(|editor, _, window, cx| editor.open_jump(window, cx))),
            )
            .when_some(self.current().large_file_wrap, |bar, wrap| {
                let label = if wrap {
                    ui.large_wrapped()
                } else {
                    ui.large_unwrapped()
                };
                bar.child(divider()).child(
                    item("large-wrap")
                        .icon(IconName::TextWrap)
                        .when(width >= px(1024.), |button| button.label(label))
                        .selected(wrap)
                        .accessibility_label(label)
                        .tooltip(format!("{} · {}", label, ui.wrap_this_file()))
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.change_layout(&chrome::ViewAction::Wrap, window, cx)
                        })),
                )
            })
            .child(div().flex_1())
            .when(
                matches!(self.activity, Activity::Saving { .. }) && width >= px(650.),
                |bar| bar.child(ui.saving()).child(divider()),
            )
            .when(width >= px(730.), |bar| {
                bar.child(
                    item("indent-status")
                        .label(format!("{indent}: {}", tab.tab_size))
                        .tooltip(ui.tab_width())
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.toggle_appearance(window, cx)
                        })),
                )
                .child(divider())
            })
            .when(width >= px(540.), |bar| {
                bar.child(
                    item("encoding-status")
                        .label(encoding)
                        .tooltip(ui.encoding())
                        .dropdown_menu_with_anchor(Anchor::BottomRight, self.encoding_choices(cx)),
                )
                .child(divider())
                .child(
                    item("endings-status")
                        .label(endings)
                        .tooltip(ui.line_endings())
                        .dropdown_menu_with_anchor(Anchor::BottomRight, self.endings_choices(cx)),
                )
                .child(divider())
            })
            .when(format.read_only(), |bar| {
                bar.child(Icon::new(IconName::Lock).small())
                    .when(width >= px(460.) && !compact_large, |bar| {
                        bar.child(ui.read_only())
                    })
            })
            .when(!format.read_only() && width >= px(730.), |bar| {
                bar.child(div().px_2().child(ui.insert_mode()))
            })
            .when(width >= px(460.), |bar| {
                bar.when(width >= px(730.) || format.read_only(), |bar| {
                    bar.child(divider())
                })
                .child(
                    item("zoom-status")
                        .label(format!("{zoom}%"))
                        .tooltip(ui.font_size())
                        .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                            menu.action_context(focus.clone())
                                .menu(ui.zoom_in(), Box::new(Zoom::In))
                                .menu(ui.zoom_out(), Box::new(Zoom::Out))
                                .menu(ui.zoom_reset(), Box::new(Zoom::Reset))
                        }),
                )
            })
    }
}
