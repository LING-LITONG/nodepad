use super::*;

impl Editor {
    // Use the current line's indentation convention for the next level.
    pub(super) fn before_enter(
        &mut self,
        action: &Enter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if action.secondary || self.current().document.format.read_only() {
            return;
        }
        if self.current().language == PLAIN {
            self.current()
                .text
                .update(cx, |text, cx| text.replace("\n", window, cx));
            cx.stop_propagation();
            return;
        }
        let state = self.current().text.read(cx);
        if self.current().language.id == "json" && state.selections().len() == 1 {
            let (newline, caret) = json_newline(state);
            self.current().text.update(cx, |text, cx| {
                text.replace(newline, window, cx);
                if text.cursor() != caret {
                    text.set_selected_range(caret..caret, cx);
                }
            });
            cx.stop_propagation();
            return;
        }
        let rope = state.text();
        let line = rope.slice_line(rope.offset_to_point(state.cursor()).row);
        let mut indent = line.chars().take_while(|c| *c == ' ' || *c == '\t');
        let hard_tabs = indent.next() == Some('\t') && indent.all(|c| c == '\t');
        let size = self.settings.tab_size(self.current().language, hard_tabs);
        if state.indent_tab_size().hard_tabs != size.hard_tabs {
            self.current()
                .text
                .update(cx, |text, cx| text.set_tab_size(size, cx));
        }
    }
}

// The kit checks the last character on the line. A compact JSON line can
// contain several levels, and a comma can be inside any of them. Scan the
// prefix without copying it, including when the document is incomplete.
fn json_newline(state: &EditorState) -> (String, usize) {
    let selection = state.selected_range();
    let text = state.text();
    let before = text.slice(..selection.start);
    let width = state.indent_tab_size().tab_size;
    let mut depth = 0usize;
    let mut line_depth = 0;
    let mut quoted = false;
    let mut escaped = false;
    for byte in before.chunks().flat_map(str::bytes) {
        match byte {
            b'\n' => {
                line_depth = depth;
                quoted = false;
                escaped = false;
            }
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    // Keep any extra indentation of a pasted fragment or a wider-indented file.
    let start = text.line_start_offset(text.offset_to_point(selection.start).row);
    let leading = text
        .slice(start..selection.start)
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    let base = leading.saturating_sub(line_depth * width);
    let inner = base + depth * width;
    let outer = base + depth.saturating_sub(1) * width;
    // Reuse spaces already to the right of a comma and put the caret at the
    // end of the indentation. Never consume or rewrite the surrounding text.
    let spaces = if quoted {
        0
    } else {
        text.slice(selection.end..)
            .bytes()
            .take_while(|b| *b == b' ')
            .count()
    };
    let next = text.get_byte(selection.end + spaces);
    let closes = !quoted && matches!(next, Some(b'}' | b']'));
    let prev = selection.start.checked_sub(1).map(|i| text.byte(i));
    if closes
        && selection.is_empty()
        && matches!(
            (prev, next),
            (Some(b'{'), Some(b'}')) | (Some(b'['), Some(b']'))
        )
    {
        let closing = " ".repeat(outer.saturating_sub(spaces));
        let newline = format!("\n{}\n{closing}", " ".repeat(inner));
        return (newline, selection.start + 1 + inner);
    }
    let indent = if closes { outer } else { inner };
    let newline = format!("\n{}", " ".repeat(indent.saturating_sub(spaces)));
    (newline, selection.start + 1 + indent)
}
