//! Select complete identifiers by UTF-8 byte range, independent of Find.
use super::*;
use gpui_kit::{
    Focusable,
    component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle},
};
use std::{collections::HashSet, ops::Range};
use unicode_ident::is_xid_continue as word_char;

const MAX_MATCHES: usize = 1_000;
const AUTO_HIGHLIGHT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum SelectWord {
    Next,
    All,
}

fn word_at(text: &Rope, caret: usize) -> Option<Range<usize>> {
    let width = |c: char| c.len_utf8();
    let left: usize = text
        .chars_at(caret)
        .reversed()
        .take_while(|&c| word_char(c))
        .map(width)
        .sum();
    let right: usize = text
        .chars_at(caret)
        .take_while(|&c| word_char(c))
        .map(width)
        .sum();
    (left + right > 0).then_some(caret - left..caret + right)
}

// Start and end are word boundaries. Walk the rope lazily so Ctrl+D can stop
// at the next match, including across chunks, without copying the document.
fn matches_in<'a>(
    text: &'a Rope,
    span: Range<usize>,
    word: &'a str,
) -> impl Iterator<Item = Range<usize>> + 'a {
    let mut start = span.start;
    let mut offset = start;
    text.slice(span)
        .chars()
        .chain(std::iter::once(' '))
        .filter_map(move |ch| {
            let end = offset;
            offset += ch.len_utf8();
            if word_char(ch) {
                return None;
            }
            let range = start..end;
            start = offset;
            (range.len() == word.len() && text.slice(range.clone()) == word).then_some(range)
        })
}

pub(super) struct WordHighlights {
    pub(super) ranges: RangeDecorationCollection,
    selection: Option<Range<usize>>,
}

impl WordHighlights {
    pub(super) fn new(text: &Entity<EditorState>, cx: &mut App) -> Self {
        Self {
            ranges: text.update(cx, |state, cx| {
                state.create_range_decorations_collection(Vec::new(), cx)
            }),
            selection: None,
        }
    }

    pub(super) fn edited(&mut self, cx: &mut App) {
        if self.selection.take().is_some() {
            self.ranges.clear(cx);
        }
    }

    pub(super) fn update(&mut self, sender: &Entity<EditorState>, cx: &mut App) {
        let state = sender.read(cx);
        let text = state.text();
        let selection = state.selected_range();
        let selected = (!selection.is_empty()
            && !state.is_composing()
            && !state.search_session().is_active()
            && text.len() <= AUTO_HIGHLIGHT_BYTES
            && state.selections().len() == 1)
            .then_some(selection);
        if self.selection == selected {
            return;
        }
        self.selection = selected.clone();
        let Some(range) = selected.filter(|r| word_at(text, r.start).as_ref() == Some(r)) else {
            self.ranges.clear(cx);
            return;
        };
        let word = text.slice(range.clone()).to_string();
        let marks = matches_in(text, 0..text.len(), &word)
            .filter(|r| *r != range)
            .take(MAX_MATCHES)
            .map(|r| {
                RangeDecoration::new(r)
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(gpui_kit::rgb(0x598d9a).opacity(0.26).into())
            })
            .collect();
        self.ranges.set(marks, cx);
    }
}

impl Editor {
    pub(super) fn select_word(
        &mut self,
        action: &SelectWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.current();
        let state = tab.text.read(cx);
        if !state.focus_handle(cx).is_focused(window) || state.is_composing() {
            return;
        }
        let text = state.text();
        let mut selections = state.selections();
        let primary = state.selected_range();
        let Some(word_range) = word_at(text, primary.start) else {
            return;
        };
        let word = text.slice(word_range.clone()).to_string();
        if primary.is_empty() {
            if selections.len() != 1 {
                return;
            }
            if *action == SelectWord::Next {
                tab.text
                    .update(cx, |state, cx| state.set_selected_range(word_range, cx));
                return;
            }
        } else if selections.iter().any(|(r, _)| {
            r.is_empty()
                || text.slice(r.clone()) != word.as_str()
                || word_at(text, r.start).as_ref() != Some(r)
        }) {
            // Never replace unrelated Alt-click selections or expand a partial selection.
            return;
        }
        match action {
            SelectWord::Next => {
                let taken: HashSet<_> = selections.iter().map(|(r, _)| r.start).collect();
                let Some(next) = matches_in(text, primary.end..text.len(), &word)
                    .chain(matches_in(text, 0..primary.start, &word))
                    .find(|r| !taken.contains(&r.start))
                else {
                    return;
                };
                selections.insert(0, (next, false));
            }
            SelectWord::All => {
                selections = matches_in(text, 0..text.len(), &word)
                    .take(MAX_MATCHES + 1)
                    .map(|r| (r, false))
                    .collect();
                if let Some(i) = selections.iter().position(|(r, _)| *r == word_range) {
                    selections.swap(0, i);
                }
            }
        }
        if selections.len() > MAX_MATCHES {
            self.show_error(
                self.ui.too_many_matches(),
                &self.ui.match_limit(MAX_MATCHES),
                window,
                cx,
            );
            return;
        }
        tab.text.update(cx, |state, cx| {
            if !state.display_map().folded_ranges().is_empty() {
                for (r, _) in &selections {
                    state.unfold_at(state.text().offset_to_position(r.start), cx);
                }
            }
            state.set_selections(selections, cx);
        });
    }
}
