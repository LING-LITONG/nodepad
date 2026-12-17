//! Highlight the two structural tokens at the caret without changing the text.
use super::*;
use gpui_kit::component::{
    highlighter::LanguageRegistry,
    input::{InputEditsEvent, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle},
};
use std::{
    ops::ControlFlow,
    time::{Duration, Instant},
};
use tree_sitter::{Node, ParseOptions, Parser, Tree};

pub(super) struct BracketMatch {
    pub(super) ranges: RangeDecorationCollection,
    tree: Option<Tree>,
    stale: bool,
}

impl BracketMatch {
    pub(super) fn new(
        text: &Entity<EditorState>,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Self {
        let ranges = text.update(cx, |state, cx| {
            state.create_range_decorations_collection(Vec::new(), cx)
        });
        cx.subscribe(text, |editor, sender, event: &InputEditsEvent, _| {
            if let Some(tab) = editor.tabs.iter_mut().find(|tab| tab.text == sender) {
                tab.brackets.edited(event);
            }
        })
        .detach();
        cx.observe_in(text, window, |_, sender, window, cx| {
            // Finish all edits in this turn before querying the syntax tree.
            cx.defer_in(window, move |editor, _, cx| {
                if let Some(tab) = editor.tabs.iter_mut().find(|tab| tab.text == sender) {
                    tab.brackets.update(&sender, tab.language, cx);
                }
            });
        })
        .detach();
        Self {
            ranges,
            tree: None,
            stale: true,
        }
    }

    pub(super) fn reset(&mut self) {
        self.tree = None;
        self.stale = true;
    }

    fn edited(&mut self, event: &InputEditsEvent) {
        self.stale = true;
        if let Some(tree) = &mut self.tree {
            for (edit, _) in event.edits() {
                let point =
                    |p: gpui_kit::component::input::Point| tree_sitter::Point::new(p.row, p.column);
                tree.edit(&tree_sitter::InputEdit {
                    start_byte: edit.start_byte,
                    old_end_byte: edit.old_end_byte,
                    new_end_byte: edit.new_end_byte,
                    start_position: point(edit.start_position),
                    old_end_position: point(edit.old_end_position),
                    new_end_position: point(edit.new_end_position),
                });
            }
        }
    }

    pub(super) fn update(&mut self, text: &Entity<EditorState>, language: Language, cx: &mut App) {
        let state = text.read(cx);
        let pair = if language.is_code()
            && !state.is_composing()
            && state.selected_range().is_empty()
            && state.selections().len() == 1
        {
            self.at_cursor(state.text(), state.cursor(), language)
        } else {
            None
        };
        // Updating the collection notifies the editor too. Only paint actual changes.
        let ranges: Vec<_> = pair.into_iter().flatten().map(|i| i..i + 1).collect();
        if self.ranges.get_ranges(cx) != ranges {
            self.ranges.set(
                ranges
                    .into_iter()
                    .map(|range| {
                        RangeDecoration::new(range)
                            .with_style(RangeDecorationStyle::Fill)
                            .with_color(gpui_kit::rgb(0x3197ed).opacity(0.32).into())
                    })
                    .collect(),
                cx,
            );
        }
    }

    fn at_cursor(&mut self, text: &Rope, cursor: usize, language: Language) -> Option<[usize; 2]> {
        // Between two closing tokens, the outer pair still contains the caret.
        let left = cursor.checked_sub(1);
        let adjacent = if text.get_byte(cursor).is_some_and(|c| b")]}".contains(&c)) {
            [Some(cursor), left]
        } else {
            [left, Some(cursor)]
        };
        let mut candidates = adjacent
            .into_iter()
            .flatten()
            .filter(|&i| text.get_byte(i).is_some_and(|c| b"()[]{}".contains(&c)))
            .peekable();
        candidates.peek()?;
        if self.stale {
            self.tree = parse(text, language, self.tree.as_ref());
            self.stale = false;
        }
        let root = self.tree.as_ref()?.root_node();
        candidates.find_map(|offset| match_at(root, offset))
    }
}

// GPUI doesn't expose its highlighter tree. Parse only when the caret touches
// a bracket, reuse the previous tree and cap synchronous work on large files.
fn parse(text: &Rope, language: Language, previous: Option<&Tree>) -> Option<Tree> {
    let grammar = LanguageRegistry::singleton()
        .language(language.id)?
        .language?;
    let mut parser = Parser::new();
    parser.set_language(&grammar).ok()?;
    let start = Instant::now();
    let mut budget = |_: &tree_sitter::ParseState| {
        if start.elapsed() > Duration::from_millis(5) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    parser.parse_with_options(
        &mut |offset, _| {
            if offset >= text.len() {
                return &[][..];
            }
            let (chunk, base) = text.chunk(offset);
            &chunk.as_bytes()[offset - base..]
        },
        previous,
        Some(ParseOptions::new().progress_callback(&mut budget)),
    )
}

fn match_at(root: Node<'_>, offset: usize) -> Option<[usize; 2]> {
    let node = root.descendant_for_byte_range(offset, offset + 1)?;
    // A bracket inside a string or comment belongs to a different token.
    let (target, forward) = match node.kind() {
        "(" => (")", true),
        "[" => ("]", true),
        "{" => ("}", true),
        ")" => ("(", false),
        "]" => ("[", false),
        "}" => ("{", false),
        _ => return None,
    };
    let parent = node.parent()?;
    if parent.is_error() {
        return None;
    }
    let valid = |n: Node<'_>| !n.is_missing() && n.kind() == target;
    // Most bracketed nodes have both delimiters at their edges. Avoid
    // traversing every statement of a large function or element of an array.
    let edge = parent.child(if forward { parent.child_count() - 1 } else { 0 })?;
    let other = if valid(edge) {
        edge
    } else {
        // e.g. a C for-statement also contains the 'for' keyword and body.
        let mut sibling = node;
        loop {
            sibling = if forward {
                sibling.next_sibling()?
            } else {
                sibling.prev_sibling()?
            };
            if valid(sibling) {
                break sibling;
            }
            if matches!(sibling.kind(), "(" | ")" | "[" | "]" | "{" | "}") {
                return None;
            }
        }
    };
    let partner = other.start_byte();
    Some([offset.min(partner), offset.max(partner)])
}
