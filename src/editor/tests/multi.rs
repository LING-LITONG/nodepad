use super::*;
use std::ops::Range;

impl Harness {
    fn ranges(&self, cx: &TestAppContext) -> Vec<Range<usize>> {
        self.editor.read_with(cx, |e, cx| {
            let mut ranges: Vec<_> = e
                .current()
                .text
                .read(cx)
                .selections()
                .into_iter()
                .map(|(range, _)| range)
                .collect();
            ranges.sort_by_key(|r| r.start);
            ranges
        })
    }
}

#[gpui_kit::test]
fn next_word_wraps_skips_partial_identifiers_and_stops_at_existing_ranges(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.cpp", "id ID id2 _id\nid + id"));
    h.press(cx, "down");
    h.press(cx, "ctrl-d");
    assert_eq!(h.ranges(cx), vec![14..16]);
    h.press(cx, "ctrl-d");
    assert_eq!(h.ranges(cx), vec![14..16, 19..21]);
    h.press(cx, "ctrl-d");
    h.press(cx, "ctrl-d");
    assert_eq!(h.ranges(cx), vec![0..2, 14..16, 19..21]);
    assert_eq!(h.title(cx), "a.cpp");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x ID id2 _id\nx + x");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "id ID id2 _id\nid + id");
    assert_eq!(h.title(cx), "a.cpp");
    h.press(cx, "escape");
    assert_eq!(h.ranges(cx).len(), 1);
}

#[gpui_kit::test]
fn chinese_word_replacement_survives_tab_switch_and_saves_original_format(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("测试.py");
    fs::write(&path, "\u{feff}总数 = 3\r\nprint(总数, 总数_1)\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "right");
    h.press(cx, "ctrl-shift-l");
    assert_eq!(h.ranges(cx), vec![0..6, 17..23]);
    h.press(cx, "ctrl-n");
    assert_eq!(h.ranges(cx), vec![0..0]);
    h.press(cx, "ctrl-tab");
    h.press(cx, "x");
    assert_eq!(h.title(cx), "测试.py *");
    h.press(cx, "ctrl-s");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}x = 3\r\nprint(x, 总数_1)\r\n"
    );
    assert_eq!(h.title(cx), "测试.py");
}

#[gpui_kit::test]
fn vertical_cursors_edit_and_escape_returns_to_one(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.txt", "one\ntwo\nxyz"));
    h.press(cx, "ctrl-alt-down");
    assert_eq!(h.ranges(cx), vec![0..0, 4..4]);
    h.press(cx, "z");
    assert_eq!(h.value(cx), "zone\nztwo\nxyz");
    h.press(cx, "escape");
    assert_eq!(h.ranges(cx).len(), 1);
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "one\ntwo\nxyz");
}

#[gpui_kit::test]
fn read_only_keeps_selections_without_allowing_a_batch_edit(cx: &mut TestAppContext) {
    let mut doc = source("read.py", "name\nname");
    doc.format.endings = Endings::Mixed;
    let h = Harness::new(cx, doc);
    h.press(cx, "ctrl-shift-l");
    assert_eq!(h.ranges(cx), vec![0..4, 5..9]);
    h.press(cx, "x");
    h.press(cx, "backspace");
    assert_eq!(h.value(cx), "name\nname");
    assert_eq!(h.title(cx), "read.py（只读）");
}

#[gpui_kit::test]
fn end_of_file_and_combining_marks_are_part_of_the_word(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("t.py", "e e\u{301} _e e"));
    h.press(cx, "ctrl-end");
    h.press(cx, "ctrl-shift-l");
    assert_eq!(h.ranges(cx), vec![0..1, 9..10]);
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x e\u{301} _e x");
}

#[gpui_kit::test]
fn select_all_refuses_excess_matches_instead_of_editing_a_subset(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("data.txt", &"x ".repeat(1001)));
    h.press(cx, "ctrl-shift-l");
    assert!(cx.has_pending_prompt());
    answer(cx, "确定");
    assert_eq!(h.ranges(cx), vec![0..0]);
    assert_eq!(h.title(cx), "data.txt");
}

#[gpui_kit::test]
fn shortcuts_ignore_partial_words_search_fields_and_preedit(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler;
    with_editor(cx, source("t.py", "item item it"), |window, cx, text| {
        window.press("shift-right", cx);
        window.press("shift-right", cx);
        window.press("ctrl-d", cx);
        assert_eq!(text.read(cx).selections(), vec![(0..2, false)]);
        window.press("home", cx);
        window.press("ctrl-f", cx);
        window.press("ctrl-shift-l", cx);
        assert_eq!(text.read(cx).selections(), vec![(0..0, false)]);
        window.press("escape", cx);
        text.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx)
        });
        for key in ["ctrl-d", "ctrl-shift-l", "ctrl-alt-down"] {
            window.press(key, cx);
            assert!(text.read(cx).is_composing());
            assert_eq!(text.read(cx).selections(), vec![(2..2, false)]);
        }
    });
}

#[gpui_kit::test]
fn full_word_highlights_do_not_leak_to_search_or_after_edits(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.cpp", "id id id2 ID id"));
    let marks = |cx: &TestAppContext| {
        h.editor.read_with(cx, |editor, cx| {
            editor.current().words.ranges.get_ranges(cx)
        })
    };
    h.press(cx, "shift-right");
    assert!(marks(cx).is_empty());
    h.press(cx, "shift-right");
    assert_eq!(marks(cx), vec![3..5, 13..15]);
    h.press(cx, "ctrl-f");
    assert!(marks(cx).is_empty());
    h.press(cx, "escape");
    h.press(cx, "ctrl-home");
    h.press(cx, "ctrl-d");
    assert_eq!(marks(cx), vec![3..5, 13..15]);
    h.press(cx, "x");
    assert!(marks(cx).is_empty());
}

#[gpui_kit::test]
fn replacing_a_selection_and_continuing_to_type_undo_together_across_carets(
    cx: &mut TestAppContext,
) {
    for code in ["total", "total total"] {
        let h = Harness::new(cx, source("t.cpp", code));
        h.press(cx, "ctrl-shift-l");
        for key in ["s", "u", "m"] {
            h.press(cx, key);
        }
        assert_eq!(h.value(cx), code.replace("total", "sum"));
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), code.replace("total", "s"));
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), code);
        assert_eq!(h.title(cx), "t.cpp");
    }
}
