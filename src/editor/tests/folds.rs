use super::*;

impl Harness {
    fn folded(&self, cx: &TestAppContext) -> Vec<usize> {
        self.editor.read_with(cx, |e, cx| {
            e.current()
                .text
                .read(cx)
                .display_map()
                .folded_ranges()
                .iter()
                .map(|f| f.start_line)
                .collect()
        })
    }
}

#[gpui_kit::test]
fn fold_and_unfold_keep_text_clean_in_cpp_python_and_json(cx: &mut TestAppContext) {
    for (file, code) in [
        ("a.cpp", "int main() {\n    return 0;\n}\n"),
        ("a.py", "def f():\n    x = 0\n    return x\n"),
        ("a.json", "{\n  \"值\": 1\n}\n"),
    ] {
        let h = Harness::new(cx, source(file, code));
        h.press(cx, "ctrl-shift-[");
        assert_eq!(h.folded(cx), vec![0], "{file}");
        assert_eq!(h.title(cx), file);
        h.press(cx, "ctrl-shift-]");
        assert!(h.folded(cx).is_empty());
        assert_eq!(h.value(cx), code);
    }
}

#[gpui_kit::test]
fn jumping_to_folded_line_reveals_it_and_leaves_other_block_closed(cx: &mut TestAppContext) {
    let h = Harness::new(
        cx,
        source(
            "t.cpp",
            "void f() {\n    x();\n}\nvoid g() {\n    y();\n}\n",
        ),
    );
    h.press(cx, "ctrl-shift-[");
    h.press(cx, "ctrl-g");
    h.press(cx, "4");
    h.press(cx, "enter");
    h.press(cx, "ctrl-shift-[");
    assert_eq!(h.folded(cx), vec![0, 3]);
    h.press(cx, "ctrl-n");
    assert!(h.folded(cx).is_empty());
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-g");
    h.press(cx, "2");
    h.press(cx, "enter");
    assert_eq!(h.folded(cx), vec![3]);
    h.press(cx, "z");
    assert_eq!(
        h.value(cx),
        "void f() {\nz    x();\n}\nvoid g() {\n    y();\n}\n"
    );
}

#[gpui_kit::test]
fn word_selection_and_search_reveal_a_hidden_match(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("t.py", "item = 0\ndef f():\n    return item\n"));
    h.press(cx, "down");
    h.press(cx, "ctrl-shift-[");
    assert_eq!(h.folded(cx), vec![1]);
    h.press(cx, "ctrl-home");
    h.press(cx, "ctrl-d");
    h.press(cx, "ctrl-d");
    assert!(h.folded(cx).is_empty());
    h.press(cx, "q");
    assert_eq!(h.value(cx), "q = 0\ndef f():\n    return q\n");
    h.press(cx, "escape");
    h.press(cx, "ctrl-home");
    h.press(cx, "down");
    h.press(cx, "ctrl-shift-[");
    assert_eq!(h.folded(cx), vec![1]);
    h.press(cx, "ctrl-f");
    h.update(cx, |window, cx| window.input("return", cx));
    assert!(h.folded(cx).is_empty());
}

#[gpui_kit::test]
fn fold_inside_the_block_does_not_leave_an_invisible_caret(cx: &mut TestAppContext) {
    let h = Harness::new(
        cx,
        source(
            "t.cpp",
            "void f() {\n    if (ok) {\n        run();\n    }\n}\n",
        ),
    );
    h.press(cx, "down");
    h.press(cx, "down");
    h.press(cx, "ctrl-shift-[");
    assert_eq!(h.folded(cx), vec![1]);
    h.press(cx, "home");
    h.press(cx, "x");
    assert_eq!(
        h.value(cx),
        "void f() {\nx    if (ok) {\n        run();\n    }\n}\n"
    );
}

#[gpui_kit::test]
fn switching_to_plain_text_reveals_all_lines_and_readonly_can_fold(cx: &mut TestAppContext) {
    let mut doc = source("data.json", "{\n   \"ok\": true\n}\n");
    doc.format.endings = Endings::Mixed;
    let h = Harness::new(cx, doc);
    h.press(cx, "ctrl-shift-[");
    assert_eq!(h.folded(cx), vec![0]);
    h.update(cx, |window, cx| {
        h.editor
            .update(cx, |editor, cx| editor.set_language(PLAIN, window, cx));
    });
    h.press(cx, "ctrl-shift-[");
    assert!(h.folded(cx).is_empty());
    h.press(cx, "x");
    assert_eq!(h.value(cx), "{\n   \"ok\": true\n}\n");
}

#[gpui_kit::test]
fn fold_menu_folds_and_reopens_both_blocks_without_dirtying_the_document(cx: &mut TestAppContext) {
    let code = "void f() {\n    x();\n}\nvoid g() {\n    y();\n}\n";
    let h = Harness::new(cx, source("t.cpp", code));
    for expected in [vec![0, 3], vec![]] {
        h.update(cx, |window, cx| window.click("edit-menu", cx));
        for key in ["up", "up", "up", "right"] {
            h.press(cx, key);
        }
        // Right initially selects Fold. Up wraps to the last enabled action:
        // Fold All first, then Unfold All once there is a closed block.
        h.press(cx, "up");
        h.press(cx, "enter");
        assert_eq!(h.folded(cx), expected);
        assert_eq!(h.title(cx), "t.cpp");
        assert_eq!(h.value(cx), code);
    }
}

#[gpui_kit::test]
fn shifted_bracket_symbols_also_fold_without_reindenting(cx: &mut TestAppContext) {
    let code = "int main() {\n    return 0;\n}\n";
    let h = Harness::new(cx, source("file.cpp", code));
    h.press(cx, "ctrl-{");
    assert_eq!(h.folded(cx), vec![0]);
    h.press(cx, "ctrl-}");
    assert!(h.folded(cx).is_empty());
    assert_eq!(h.value(cx), code);
}
