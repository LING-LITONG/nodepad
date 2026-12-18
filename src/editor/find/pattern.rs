//! Regular expressions use UTF-8 byte ranges, just like the editor's rope.
//! Only the final edit crosses GPUI's UTF-16 input boundary.
use super::*;
use gpui_kit::{
    EntityInputHandler,
    component::input::{RangeDecoration, RangeDecorationCollection},
};
use regex::{Regex, RegexBuilder};
use std::ops::Range;

const MAX_MATCHES: usize = 10_000;

// Resolve references before making any edits. Captures::expand would
// silently substitute empty text for a misspelled or missing capture.
enum Part<'a> {
    Literal(&'a str),
    Group(usize),
}

fn template<'a>(re: &Regex, mut input: &'a str) -> Option<Vec<Part<'a>>> {
    let mut parts = Vec::new();
    while let Some((literal, rest)) = input.split_once('$') {
        if !literal.is_empty() {
            parts.push(Part::Literal(literal));
        }
        if let Some(suffix) = rest.strip_prefix('$') {
            parts.push(Part::Literal("$"));
            input = suffix;
            continue;
        }
        let (name, suffix) = if let Some(braced) = rest.strip_prefix('{') {
            braced.split_once('}')?
        } else {
            let len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if len == 0 {
                parts.push(Part::Literal("$"));
                input = rest;
                continue;
            }
            rest.split_at(len)
        };
        let group = name
            .parse::<usize>()
            .ok()
            .filter(|&i| i < re.captures_len())
            .or_else(|| re.capture_names().position(|n| n == Some(name)))?;
        parts.push(Part::Group(group));
        input = suffix;
    }
    if !input.is_empty() {
        parts.push(Part::Literal(input));
    }
    Some(parts)
}

pub(super) struct Pattern {
    regex: Option<Regex>,
    ranges: Vec<Range<usize>>,
    index: usize,
    marks: RangeDecorationCollection,
    error: Option<fn(UiLanguage) -> &'static str>,
}

fn whole_word(text: &str, range: &Range<usize>) -> bool {
    let word = |c: char| c == '_' || c.is_alphanumeric();
    !text[..range.start].chars().next_back().is_some_and(word)
        && !text[range.end..].chars().next().is_some_and(word)
}

impl Pattern {
    pub(super) fn new(text: &Entity<EditorState>, cx: &mut App) -> Self {
        Self {
            regex: None,
            ranges: Vec::new(),
            index: 0,
            marks: text.update(cx, |state, cx| {
                state.create_range_decorations_collection(Vec::new(), cx)
            }),
            error: None,
        }
    }

    pub(super) fn dispose(self, cx: &mut App) {
        self.marks.dispose(cx);
    }

    pub(super) fn current(&self) -> Option<&Range<usize>> {
        self.ranges.get(self.index)
    }

    pub(super) fn message(
        &self,
        ui: UiLanguage,
        replacement: Option<&str>,
    ) -> Option<&'static str> {
        if let Some(error) = self.error {
            return Some(error(ui));
        }
        if let (Some(re), Some(value)) = (&self.regex, replacement)
            && value.contains('$')
            && template(re, value).is_none()
        {
            return Some(ui.invalid_capture());
        }
        None
    }

    pub(super) fn label(&self) -> String {
        if self.ranges.is_empty() {
            return "0/0".into();
        }
        format!("{}/{}", self.index + 1, self.ranges.len())
    }

    pub(super) fn compile(&mut self, query: &str, text: &Entity<EditorState>, cx: &mut App) {
        self.error = None;
        self.regex = if query.is_empty() {
            None
        } else {
            match RegexBuilder::new(query)
                .multi_line(true)
                .case_insensitive(text.read(cx).search_session().case_insensitive)
                .build()
            {
                Ok(re) => Some(re),
                Err(_) => {
                    self.error = Some(UiLanguage::invalid_regex);
                    None
                }
            }
        };
        self.scan(text, 0, true, cx);
    }

    pub(super) fn replacement_changed(&mut self) {
        if self.current().is_some() {
            self.error = None;
        }
    }

    pub(super) fn edited(&mut self, text: &Entity<EditorState>, cx: &mut App) {
        let start = self.current().map_or(0, |r| r.start);
        self.scan(text, start, false, cx);
    }

    fn scan(&mut self, text: &Entity<EditorState>, start: usize, reveal: bool, cx: &mut App) {
        self.index = 0;
        self.ranges.clear();
        if let Some(re) = &self.regex {
            self.error = None;
            let state = text.read(cx);
            let source = state.text().to_string();
            let word = state.search_session().is_whole_word();
            self.ranges.extend(
                re.find_iter(&source)
                    .map(|m| m.range())
                    .filter(|r| !word || whole_word(&source, r))
                    .take(MAX_MATCHES + 1),
            );
            if self.ranges.len() > MAX_MATCHES {
                // Never let Replace All silently operate on a truncated result set.
                self.ranges.clear();
                self.error = Some(UiLanguage::regex_limit);
            }
            self.index = self
                .ranges
                .iter()
                .position(|r| r.start >= start)
                .unwrap_or(0);
        }
        self.paint(cx);
        if reveal {
            self.reveal(text, cx);
        }
    }

    pub(super) fn paint(&self, cx: &mut App) {
        let colors = cx.global::<themes::Colors>();
        let mut marks: Vec<_> = self
            .ranges
            .iter()
            .filter(|range| !range.is_empty())
            .map(|range| themes::mark(range.clone(), colors.word_match))
            .collect();
        if let Some(current) = self.current() {
            marks.push(RangeDecoration::new(current.clone()).with_color(colors.accent));
        }
        self.marks.set(marks, cx);
    }

    fn reveal(&self, text: &Entity<EditorState>, cx: &mut App) {
        let Some(range) = self.current() else { return };
        text.update(cx, |state, cx| {
            if !state.is_composing() {
                state.unfold_at(state.text().offset_to_position(range.start), cx);
                state.set_selected_range(range.clone(), cx);
            }
        });
    }

    pub(super) fn navigate(&mut self, previous: bool, text: &Entity<EditorState>, cx: &mut App) {
        let count = self.ranges.len();
        if count == 0 {
            return;
        }
        self.index = (self.index + if previous { count - 1 } else { 1 }) % count;
        self.paint(cx);
        self.reveal(text, cx);
    }

    pub(super) fn replace(
        &mut self,
        all: bool,
        replacement: &str,
        text: &Entity<EditorState>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(re) = &self.regex else { return };
        let Some(current) = self.current() else {
            return;
        };
        let state = text.read(cx);
        if !state.is_replaceable() || state.is_composing() {
            return;
        }
        let source = state.text().to_string();
        let Some(parts) = template(re, replacement) else {
            return;
        };
        let hits = if all {
            self.ranges.as_slice()
        } else {
            std::slice::from_ref(current)
        };
        let span = hits[0].start..hits[hits.len() - 1].end;
        let mut result = String::new();
        let mut from = span.start;
        let mut expanded = 0;
        for hit in hits {
            // Keep anchor and boundary assertions in their original context.
            let Some(caps) = re.captures_at(&source, hit.start) else {
                return;
            };
            if caps.get(0).unwrap().range() != *hit {
                return;
            }
            result.push_str(&source[from..hit.start]);
            for part in &parts {
                let piece = match part {
                    Part::Literal(s) => *s,
                    Part::Group(i) => caps.get(*i).map_or("", |m| m.as_str()),
                };
                // Keep repeated references from multiplying the buffer without bound.
                expanded += piece.len();
                if expanded > span.len() + 16 * 1024 * 1024 {
                    self.error = Some(UiLanguage::replacement_limit);
                    return;
                }
                result.push_str(piece);
            }
            from = hit.end;
        }
        // Progress past empty insertions as well, wrapping after the last hit.
        let next = if all {
            0
        } else {
            span.start + result.len() + usize::from(span.is_empty())
        };
        if source[span.clone()] != result {
            let rope = state.text();
            let utf16 =
                rope.offset_to_offset_utf16(span.start)..rope.offset_to_offset_utf16(span.end);
            text.update(cx, |state, cx| {
                state.replace_text_in_range(Some(utf16), &result, window, cx);
            });
        }
        self.scan(text, next, true, cx);
    }
}
