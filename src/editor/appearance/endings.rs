use super::*;
use gpui_kit::{ContentMask, PathBuilder, point};

impl Editor {
    pub(in crate::editor) fn ending_marks(&self) -> impl IntoElement + use<> {
        let text = self.current().text.clone();
        canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                let state = text.read(cx);
                let (Some(mut bounds), Some(height), Some(visible)) = (
                    state.text_bounds(),
                    state.line_height(),
                    state.visible_row_range(),
                ) else {
                    return;
                };
                let gutter = state.line_number_width();
                bounds.origin.x += gutter;
                bounds.size.width -= gutter;
                // Draw a single path for the viewport. The return-arrow glyph is
                // absent from some Windows UI fonts.
                let unit = height / 24.;
                let mut marks = PathBuilder::stroke(unit.max(px(1.)));
                let mut row = visible.start;
                let map = state.display_map();
                // Skip whole folds. Only physical line breaks get a marker.
                while row < visible.end && row + 1 < state.text().lines_len() {
                    let end = state.text().line_end_offset(row);
                    if let Some(rect) = state.range_to_bounds(&(end..end)) {
                        let tip = rect.origin + point(unit * 3., unit * 14.);
                        marks.move_to(tip + point(unit * 8., -unit * 5.));
                        marks.line_to(tip + point(unit * 8., px(0.)));
                        marks.line_to(tip);
                        marks.move_to(tip + point(unit * 3., -unit * 3.));
                        marks.line_to(tip);
                        marks.line_to(tip + point(unit * 3., unit * 3.));
                    }
                    let Some(rows) = map.buffer_line_to_display_row_range(row) else {
                        break;
                    };
                    if rows.end >= map.display_row_count() {
                        break;
                    }
                    row = map.display_row_to_buffer_line(rows.end).max(row + 1);
                }
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if let Ok(path) = marks.build() {
                        window.paint_path(path, cx.theme().muted_foreground.opacity(0.8));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}
