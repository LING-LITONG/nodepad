//! Keep structural folds local to the editor view, including read-only files.
use super::*;
use gpui_kit::Focusable;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum FoldAction {
    Fold,
    Unfold,
    FoldAll,
    UnfoldAll,
}

impl Editor {
    pub(super) fn change_fold(
        &mut self,
        action: &FoldAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.current();
        let state = tab.text.read(cx);
        if !tab.language.is_code()
            || !state.focus_handle(cx).is_focused(window)
            || state.is_composing()
        {
            return;
        }
        if matches!(action, FoldAction::Fold | FoldAction::FoldAll) && state.selections().len() != 1
        {
            return;
        }
        tab.text.update(cx, |state, cx| match action {
            FoldAction::FoldAll => state.fold_all(cx),
            FoldAction::UnfoldAll => state.unfold_all(cx),
            FoldAction::Fold | FoldAction::Unfold => {
                let row = state.text().offset_to_point(state.cursor()).row;
                let folding = *action == FoldAction::Fold;
                // Candidates are in source order. Choose the innermost block
                // containing the caret, or its parent on a repeated fold.
                let candidate = state.fold_candidates().iter().rev().find(|f| {
                    f.start_line <= row
                        && row < f.end_line
                        && state.display_map().is_folded_at(f.start_line) != folding
                });
                if let Some(f) = candidate {
                    state.set_folded(f.start_line, folding, cx);
                }
            }
        });
    }
}

// Gutter clicks are handled inside GPUI. Keep their results consistent with
// keyboard folding and never let a user type at an invisible caret.
pub(super) fn reveal_targets(sender: &Entity<EditorState>, cx: &mut App) {
    let state = sender.read(cx);
    let folds = state.display_map().folded_ranges();
    if folds.is_empty() {
        return;
    }
    let search = state.search_session();
    let current = search
        .matcher
        .current()
        .filter(|_| search.is_active())
        .and_then(|i| search.matcher.matched_ranges().get(i).cloned());
    let row = state.text().offset_to_point(state.cursor()).row;
    let header = folds
        .iter()
        .find(|f| f.start_line < row && row < f.end_line)
        .map(|f| f.start_line);
    if current.is_none() && header.is_none() && state.selections().len() == 1 {
        return;
    }
    sender.update(cx, |state, cx| {
        if let Some(range) = current {
            state.unfold_at(state.text().offset_to_position(range.start), cx);
        }
        let selections = state.selections();
        if state.is_composing() || selections.len() > 1 || !state.selected_range().is_empty() {
            for (range, _) in selections {
                for offset in [range.start, range.end] {
                    state.unfold_at(state.text().offset_to_position(offset), cx);
                }
            }
        } else if let Some(header) = header
            && state.display_map().is_folded_at(header)
        {
            let start = state.text().line_start_offset(header);
            state.set_selected_range(start..start, cx);
        }
    });
}
