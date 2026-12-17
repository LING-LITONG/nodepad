//! In-document navigation and language controls. All UI positions are one-based.
use super::*;
use gpui_kit::{
    Anchor,
    component::{
        input::{Escape, Input, InputState, Position},
        menu::{DropdownMenu, PopupMenuItem},
    },
};

impl Editor {
    pub(super) fn open_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.activity, Activity::Prompt) {
            return;
        }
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

    pub(super) fn set_ui_language(
        &mut self,
        ui: UiLanguage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        self.focus_text(window, cx);
        if ui == self.ui {
            return;
        }
        self.ui = ui;
        gpui_kit::component::set_locale(ui.code());
        self.refresh(window, cx);
        window.refresh();
        if let Err(error) = ui.persist() {
            self.show_error(ui.preference_failed(), &error.to_string(), window, cx);
        }
    }

    pub(super) fn ui_language_menu(
        &self,
        compact: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let handle = cx.weak_entity();
        let selected = self.ui;
        Button::new("ui-language")
            .ghost()
            .small()
            .compact()
            .label(if compact {
                match selected {
                    UiLanguage::Chinese => "中",
                    UiLanguage::English => "EN",
                }
            } else {
                selected.name()
            })
            .dropdown_caret(!compact)
            .tooltip(selected.ui_language())
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let mut menu = menu.min_w(px(144.));
                for ui in UiLanguage::ALL {
                    let handle = handle.clone();
                    menu = menu.item(
                        PopupMenuItem::new(ui.name())
                            .checked(selected == ui)
                            .on_click(move |_, window, cx| {
                                let _ = handle.update(cx, |editor, cx| {
                                    editor.set_ui_language(ui, window, cx);
                                });
                            }),
                    );
                }
                menu
            })
    }

    fn language_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let handle = cx.weak_entity();
        let selected = self.current().language;
        let ui = self.ui;
        Button::new("language")
            .ghost()
            .small()
            .compact()
            .label(selected.label(ui))
            .dropdown_caret(true)
            .tooltip(ui.syntax())
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, window, _| {
                let max_height = (window.viewport_size().height - px(88.)).min(px(360.));
                let mut menu = menu.scrollable(true).min_w(px(160.)).max_h(max_height);
                for &language in language::LANGUAGES {
                    let handle = handle.clone();
                    menu = menu.item(
                        PopupMenuItem::new(language.label(ui))
                            .checked(selected == language)
                            .on_click(move |_, window, cx| {
                                let _ = handle.update(cx, |editor, cx| {
                                    editor.set_language(language, window, cx);
                                    editor
                                        .current()
                                        .text
                                        .update(cx, |state, cx| state.focus(window, cx));
                                });
                            }),
                    );
                }
                menu
            })
    }

    pub(super) fn status_bar(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let format = self.current().document.format;
        let encoding = if format.bom { "UTF-8 BOM" } else { "UTF-8" };
        let endings = match format.endings {
            Endings::Lf => "LF",
            Endings::CrLf => "CRLF",
            Endings::Mixed => self.ui.mixed(),
        };
        let wide = window.viewport_size().width >= px(550.);
        let position = self.current().text.read(cx).cursor_position();
        let (line, column) = (position.line + 1, position.character + 1);
        let cursors = self.current().text.read(cx).selections().len();
        let location = if cursors > 1 {
            self.ui.cursor_count(cursors)
        } else if wide {
            self.ui.position(line, column)
        } else {
            format!("{line}:{column}")
        };
        let saving = matches!(self.activity, Activity::Saving { .. });

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(34.))
            .px_2()
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.4))
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(format.read_only(), |row| {
                        row.child(Icon::new(IconName::Lock))
                            .child(self.ui.read_only())
                    })
                    .when(!format.read_only(), |row| {
                        row.child(
                            Button::new("save")
                                .ghost()
                                .small()
                                .compact()
                                .icon(IconName::Save)
                                .when(wide, |btn| {
                                    btn.label(if saving {
                                        self.ui.saving()
                                    } else {
                                        self.ui.save()
                                    })
                                })
                                .tooltip(format!("{}  Ctrl+S", self.ui.save()))
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.save(SaveMode::Current, window, cx)
                                })),
                        )
                        .child(
                            Button::new("save-as")
                                .ghost()
                                .small()
                                .compact()
                                .when(wide, |btn| btn.label(self.ui.save_as()))
                                .when(!wide, |btn| btn.icon(IconName::SavePen))
                                .tooltip(format!("{}  Ctrl+Shift+S", self.ui.save_as()))
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.save(SaveMode::As, window, cx)
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("location")
                            .ghost()
                            .small()
                            .compact()
                            .label(location)
                            .tooltip(format!("{}  Ctrl+G", self.ui.go_to_line()))
                            .on_click(
                                cx.listener(|editor, _, window, cx| editor.open_jump(window, cx)),
                            ),
                    )
                    .child(self.language_menu(cx))
                    .when(wide, |row| {
                        row.child(
                            div()
                                .ml_1()
                                .pl_3()
                                .pr_2()
                                .border_l_1()
                                .border_color(theme.border)
                                .child(format!("{encoding}  ·  {endings}")),
                        )
                    }),
            )
    }
}
