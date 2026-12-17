//! A line command replaces one contiguous span in the active buffer.
//! All offsets are UTF-8 bytes until the GPUI input boundary.
use super::*;
use gpui_kit::{EntityInputHandler, Focusable};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum LineAction {
    Comment,
    Up,
    Down,
    Duplicate,
    Delete,
    Indent,
    Outdent,
}

struct LineEdit {
    range: Range<usize>,
    replacement: String,
    selection: Range<usize>,
}

impl Editor {
    pub(super) fn edit_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        use gpui_kit::{Anchor, component::menu::DropdownMenu};
        let tab = self.current();
        let state = tab.text.read(cx);
        let focus = state.focus_handle(cx);
        let disabled =
            tab.document.format.read_only() || state.is_composing() || state.selections().len() > 1;
        let no_comment = disabled || tab.language.line_comment().is_none();
        let ui = self.ui;
        let EditorSettings {
            auto_close,
            indent_guides,
            ..
        } = self.settings;
        let composing = state.is_composing();
        let no_folds = !tab.language.is_code() || composing || state.fold_candidates().is_empty();
        let cannot_fold = no_folds || state.selections().len() > 1;
        let cannot_unfold = no_folds || state.display_map().folded_ranges().is_empty();
        Button::new("edit-menu")
            .ghost()
            .small()
            .compact()
            .label(ui.edit())
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
                menu.action_context(focus.clone())
                    .scrollable(true)
                    .min_w(px(260.))
                    .max_h(window.viewport_size().height - px(60.))
                    .menu_with_disabled(
                        ui.toggle_comment(),
                        Box::new(LineAction::Comment),
                        no_comment,
                    )
                    .separator()
                    .menu_with_disabled(ui.move_up(), Box::new(LineAction::Up), disabled)
                    .menu_with_disabled(ui.move_down(), Box::new(LineAction::Down), disabled)
                    .menu_with_disabled(
                        ui.duplicate_lines(),
                        Box::new(LineAction::Duplicate),
                        disabled,
                    )
                    .menu_with_disabled(ui.delete_lines(), Box::new(LineAction::Delete), disabled)
                    .separator()
                    .menu_with_disabled(ui.indent_lines(), Box::new(Indent), disabled)
                    .menu_with_disabled(ui.outdent_lines(), Box::new(Outdent), disabled)
                    .separator()
                    .menu_with_disabled(ui.select_next(), Box::new(SelectWord::Next), composing)
                    .menu_with_disabled(ui.select_all_words(), Box::new(SelectWord::All), composing)
                    .menu_with_disabled(ui.cursor_above(), Box::new(AddCursorAbove), composing)
                    .menu_with_disabled(ui.cursor_below(), Box::new(AddCursorBelow), composing)
                    .separator()
                    .submenu(ui.folding(), window, cx, move |sub, _, _| {
                        sub.min_w(px(238.))
                            .menu_with_disabled(ui.fold(), Box::new(FoldAction::Fold), cannot_fold)
                            .menu_with_disabled(
                                ui.unfold(),
                                Box::new(FoldAction::Unfold),
                                cannot_unfold,
                            )
                            .separator()
                            .menu_with_disabled(
                                ui.fold_all(),
                                Box::new(FoldAction::FoldAll),
                                cannot_fold,
                            )
                            .menu_with_disabled(
                                ui.unfold_all(),
                                Box::new(FoldAction::UnfoldAll),
                                cannot_unfold,
                            )
                    })
                    .separator()
                    .menu_with_check(ui.auto_close(), auto_close, Box::new(ToggleAutoClose))
                    .menu_with_check(
                        ui.indent_guides(),
                        indent_guides,
                        Box::new(ToggleIndentGuides),
                    )
            })
    }

    pub(super) fn edit_lines(
        &mut self,
        action: &LineAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.current();
        let state = tab.text.read(cx);
        if tab.document.format.read_only()
            || !state.focus_handle(cx).is_focused(window)
            || !state.is_editable()
            || state.is_composing()
            || state.selections().len() != 1
        {
            return;
        }
        let Some(edit) = action.plan(
            state.text(),
            state.selected_range(),
            tab.language,
            state.indent_tab_size().tab_size,
        ) else {
            return;
        };
        let reversed = state.is_selection_reversed();
        tab.text.update(cx, |state, cx| {
            let text = state.text();
            // An explicit range keeps the user's original selection in undo history.
            if text.slice(edit.range.clone()) != edit.replacement.as_str() {
                let range = text.offset_to_offset_utf16(edit.range.start)
                    ..text.offset_to_offset_utf16(edit.range.end);
                state.replace_text_in_range(Some(range), &edit.replacement, window, cx);
            }
            state.set_selected_range_with_direction(edit.selection, reversed, cx);
        });
    }

    pub(super) fn indent_lines(
        &mut self,
        action: LineAction,
        inline: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.current().text.read(cx);
        if !state.focus_handle(cx).is_focused(window) {
            return;
        }
        // Native Tab would commit an active IME composition as an indent.
        if state.is_composing() {
            cx.stop_propagation();
            return;
        }
        if (inline && state.selected_range().is_empty()) || state.selections().len() != 1 {
            return;
        }
        cx.stop_propagation();
        self.edit_lines(&action, window, cx);
    }
}

impl LineAction {
    fn plan(
        self,
        text: &Rope,
        selection: Range<usize>,
        language: Language,
        width: usize,
    ) -> Option<LineEdit> {
        let first = text.offset_to_point(selection.start).row;
        // The end of a nonempty selection is exclusive, even at column zero.
        let last_byte = selection.end.saturating_sub(1).max(selection.start);
        let last = text.offset_to_point(last_byte).row;
        let start = text.line_start_offset(first);
        let end = text.line_end_offset(last);
        let block = text.slice(start..end);
        let shifted = |to: usize| {
            let offset = |n: usize| (to + (n - start)).min(text.len());
            offset(selection.start)..offset(selection.end)
        };
        Some(match self {
            Self::Up => {
                if first == 0 || start == text.len() {
                    return None;
                }
                let prev = text.line_start_offset(first - 1);
                let above = text.slice(prev..start - 1);
                LineEdit {
                    range: prev..end,
                    replacement: format!("{block}\n{above}"),
                    selection: shifted(prev),
                }
            }
            Self::Down => {
                // A final LF terminates the last line. Do not swap it into the file.
                if end + 1 >= text.len() {
                    return None;
                }
                let next = text.line_end_offset(last + 1);
                let below = text.slice(end + 1..next);
                LineEdit {
                    range: start..next,
                    replacement: format!("{below}\n{block}"),
                    selection: shifted(start + below.len() + 1),
                }
            }
            Self::Duplicate => {
                let delta = block.len() + 1;
                LineEdit {
                    range: end..end,
                    replacement: format!("\n{block}"),
                    selection: selection.start + delta..selection.end + delta,
                }
            }
            Self::Delete => {
                let range = if end < text.len() {
                    start..end + 1
                } else {
                    start.saturating_sub(1)..end
                };
                LineEdit {
                    selection: range.start..range.start,
                    range,
                    replacement: String::new(),
                }
            }
            Self::Comment | Self::Indent | Self::Outdent => {
                self.prefix_edit(start..end, &block.to_string(), selection, language, width)?
            }
        })
    }

    fn prefix_edit(
        self,
        range: Range<usize>,
        block: &str,
        selection: Range<usize>,
        language: Language,
        width: usize,
    ) -> Option<LineEdit> {
        let lines = || block.split('\n');
        let indent_len = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
        let marker = match self {
            Self::Comment => language.line_comment()?,
            _ => "",
        };
        let uncomment = self == Self::Comment
            && lines()
                .map(|line| &line[indent_len(line)..])
                .all(|body| body.is_empty() || body.starts_with(marker));
        let hard_tabs = lines()
            .find(|s| s.starts_with([' ', '\t']))
            .is_some_and(|s| s.starts_with('\t'));
        let indent = if language.tab_size(hard_tabs).hard_tabs {
            "\t".to_owned()
        } else {
            " ".repeat(width)
        };
        let comment = format!("{marker} ");
        let mut replacement = String::with_capacity(block.len());
        let mut mapped = selection.clone();
        let mut line_start = range.start;
        for line in lines() {
            if line_start != range.start {
                replacement.push('\n');
            }
            let leading = indent_len(line);
            let body = &line[leading..];
            let (at, remove, insert) = match self {
                Self::Comment if body.is_empty() && !selection.is_empty() => (0, 0, ""),
                Self::Comment if uncomment && !body.is_empty() => {
                    let count = if body.starts_with(&comment) {
                        comment.len()
                    } else {
                        marker.len()
                    };
                    (leading, count, "")
                }
                Self::Comment => (leading, 0, comment.as_str()),
                Self::Indent if line.is_empty() && !selection.is_empty() => (0, 0, ""),
                Self::Indent => (0, 0, indent.as_str()),
                Self::Outdent => {
                    let count = if line.starts_with('\t') {
                        1
                    } else {
                        line.bytes().take(width).take_while(|&b| b == b' ').count()
                    };
                    (0, count, "")
                }
                _ => unreachable!(),
            };
            let map = |offset: usize| {
                let col = offset - line_start;
                let new_col = if col < at || (col == 0 && !selection.is_empty()) {
                    col
                } else {
                    at + insert.len() + col.saturating_sub(at + remove)
                };
                range.start + replacement.len() + new_col
            };
            let row = line_start..=line_start + line.len();
            if row.contains(&selection.start) {
                mapped.start = map(selection.start);
            }
            if row.contains(&selection.end) {
                mapped.end = map(selection.end);
            }
            replacement.push_str(&line[..at]);
            replacement.push_str(insert);
            replacement.push_str(&line[at + remove..]);
            line_start += line.len() + 1;
        }
        if selection.end > range.end {
            mapped.end = range.start + replacement.len() + 1;
        }
        Some(LineEdit {
            range,
            replacement,
            selection: mapped,
        })
    }
}
