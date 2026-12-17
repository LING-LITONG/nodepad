//! A floating search surface over the editor's own per-buffer search session.
use super::*;
use gpui_kit::{
    Focusable,
    base::TestSupportExt as _,
    component::{
        Disableable, Selectable,
        input::{Escape, Input},
    },
};

pub(super) struct FindBar {
    query: Entity<InputState>,
    replacement: Entity<InputState>,
    expanded: bool,
}

#[derive(Clone, Copy)]
enum Command {
    Toggle,
    Case,
    Word,
    Previous,
    Next,
    One,
    All,
    Close,
}

impl Editor {
    pub(super) fn show_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let text = self.current().text.clone();
        let state = text.read(cx);
        if state.is_composing() {
            return;
        }
        let selected = state.selected_text().to_string();
        let session = state.search_session();
        let query = if selected.is_empty()
            || self.current().find.is_some() && !state.focus_handle(cx).is_focused(window)
        {
            session.query.clone()
        } else {
            selected
        };
        let insensitive = session.case_insensitive;
        let expanded = replace && state.is_replaceable();
        self.jump = None;
        self.appearance_open = false;
        let query_input = cx.new(|cx| InputState::new(window, cx).default_value(query.clone()));
        let replacement = self
            .current()
            .find
            .as_ref()
            .map(|bar| bar.replacement.clone())
            .unwrap_or_else(|| cx.new(|cx| InputState::new(window, cx)));
        let target = text.downgrade();
        cx.subscribe(&query_input, move |_, sender, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = sender.read(cx).value().to_string();
                let _ = target.update(cx, |text, cx| {
                    text.set_search_query(query, text.search_session().case_insensitive, cx);
                });
                cx.notify();
            }
        })
        .detach();
        text.update(cx, |state, cx| {
            state.set_search_query(query, insensitive, cx)
        });
        query_input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.tabs[self.active].find = Some(FindBar {
            query: query_input,
            replacement,
            expanded,
        });
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_command(Command::Close, window, cx);
    }

    fn cycle_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(bar) = &self.current().find else {
            return;
        };
        let field = if bar.expanded && bar.query.read(cx).focus_handle(cx).is_focused(window) {
            &bar.replacement
        } else {
            &bar.query
        };
        field.update(cx, |state, cx| state.focus(window, cx));
    }

    fn find_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[self.active];
        let Some(bar) = &mut tab.find else { return };
        let text = tab.text.clone();
        match command {
            Command::Close => {
                tab.find = None;
                text.update(cx, |state, cx| {
                    state.close_search(cx);
                    state.focus(window, cx);
                });
            }
            Command::Toggle => {
                bar.expanded = !bar.expanded;
                let field = if bar.expanded {
                    &bar.replacement
                } else {
                    &bar.query
                };
                field.update(cx, |state, cx| state.focus(window, cx));
            }
            _ => text.update(cx, |state, cx| {
                let session = state.search_session();
                match command {
                    Command::Case => {
                        state.set_search_query(session.query.clone(), !session.case_insensitive, cx)
                    }
                    Command::Word => state.set_search_whole_word(!session.is_whole_word(), cx),
                    Command::Previous => {
                        state.previous_search_match(cx);
                    }
                    Command::Next => {
                        state.next_search_match(cx);
                    }
                    Command::One | Command::All => {
                        let replacement = bar.replacement.read(cx).value();
                        if matches!(command, Command::One) {
                            state.replace_current_search_match(&replacement, window, cx);
                        } else {
                            state.replace_all_search_matches(&replacement, window, cx);
                        }
                    }
                    _ => unreachable!(),
                }
            }),
        }
        cx.notify();
    }

    pub(super) fn find_bar(&self, bar: &FindBar, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = self.ui;
        let state = self.current().text.read(cx);
        let session = state.search_session();
        let empty = session.matcher.is_empty();
        // A short window may put the entire first line behind the floating panel.
        // Use the current glyph bounds so long lines and folded code work too.
        let move_down = session
            .matcher
            .current()
            .and_then(|i| {
                let matches = session.matcher.matched_ranges();
                let hit = state.range_to_bounds(matches.get(i)?)?;
                let area = state.text_bounds()?;
                let panel_height = px(if bar.expanded { 64. } else { 36. });
                Some(
                    hit.right() > area.right() - px(426.)
                        && hit.top() < area.top() + panel_height + px(10.)
                        && hit.center().y < area.center().y,
                )
            })
            .unwrap_or(false);
        let button = |id, icon: IconName, label: &'static str, command: Command| {
            Button::new(id)
                .ghost()
                .small()
                .compact()
                .w(px(24.))
                .h(px(24.))
                .flex_shrink_0()
                .p_0()
                .child(Icon::new(icon).size(px(15.)))
                .accessibility_label(label)
                .tooltip(label)
                .on_click(cx.listener(move |editor, _, window, cx| {
                    editor.find_command(command, window, cx)
                }))
        };
        let field = |input: &Entity<InputState>, name| {
            div().min_w_0().flex_1().child(
                Input::new(input)
                    .small()
                    .focus_bordered(false)
                    .aria_label(name),
            )
        };
        let row = || div().flex().items_center().gap(px(2.));
        div()
            .absolute()
            .when(!move_down, |panel| panel.top(px(10.)))
            .when(move_down, |panel| panel.bottom(px(8.)))
            .right(px(12.))
            .w(px(414.))
            .max_w(relative(0.94))
            .id("search-panel")
            .test_support()
            .occlude()
            .flex()
            .flex_col()
            .gap_1()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .rounded_lg()
            .shadow_md()
            .p(px(5.))
            .capture_action(cx.listener(|editor, _: &Escape, window, cx| {
                cx.stop_propagation();
                editor.find_command(Command::Close, window, cx);
            }))
            .capture_action(cx.listener(|editor, action: &Enter, window, cx| {
                cx.stop_propagation();
                editor.find_command(
                    if action.shift {
                        Command::Previous
                    } else {
                        Command::Next
                    },
                    window,
                    cx,
                );
            }))
            .capture_action(
                cx.listener(|editor, _: &IndentInline, window, cx| editor.cycle_find(window, cx)),
            )
            .capture_action(
                cx.listener(|editor, _: &OutdentInline, window, cx| editor.cycle_find(window, cx)),
            )
            .child(
                row()
                    .when(state.is_replaceable(), |row| {
                        row.child(button(
                            "replace-mode",
                            if bar.expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            },
                            ui.replace(),
                            Command::Toggle,
                        ))
                    })
                    .child(field(&bar.query, ui.find()))
                    .child(
                        button(
                            "case-insensitive",
                            IconName::CaseSensitive,
                            ui.match_case(),
                            Command::Case,
                        )
                        .selected(!session.case_insensitive),
                    )
                    .child(
                        button(
                            "whole-word",
                            IconName::WholeWord,
                            ui.whole_word(),
                            Command::Word,
                        )
                        .selected(session.is_whole_word()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_center()
                            .min_w(px(34.))
                            .max_w(px(84.))
                            .truncate()
                            .child(session.matcher.label()),
                    )
                    .child(
                        button(
                            "prev",
                            IconName::ArrowUp,
                            ui.previous_match(),
                            Command::Previous,
                        )
                        .disabled(empty),
                    )
                    .child(
                        button("next", IconName::ArrowDown, ui.next_match(), Command::Next)
                            .disabled(empty),
                    )
                    .child(button(
                        "close",
                        IconName::X,
                        ui.close_find(),
                        Command::Close,
                    )),
            )
            .when(bar.expanded, |panel| {
                panel.child(
                    row()
                        .pl(px(26.))
                        .child(field(&bar.replacement, ui.replace()))
                        .child(
                            button("replace-one", IconName::Replace, ui.replace(), Command::One)
                                .disabled(empty),
                        )
                        .child(
                            button(
                                "replace-all",
                                IconName::ReplaceAll,
                                ui.replace_all(),
                                Command::All,
                            )
                            .disabled(empty),
                        ),
                )
            })
    }
}
