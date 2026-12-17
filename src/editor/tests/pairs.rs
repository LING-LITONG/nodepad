use super::*;

impl Harness {
    fn type_text(&self, cx: &mut TestAppContext, value: &str) {
        self.update(cx, |window, cx| window.input(value, cx));
    }

    fn syntax(&self, cx: &mut TestAppContext, file: &str) {
        self.update(cx, |window, cx| {
            self.editor.update(cx, |editor, cx| {
                editor.set_language(Language::detect(Some(Path::new(file))), window, cx);
            });
        });
    }
}

#[gpui_kit::test]
fn typing_pairs_keeps_caret_inside_and_skips_closer_without_an_extra_undo(cx: &mut TestAppContext) {
    for (name, open, close) in [
        ("test.c", "(", ")"),
        ("a.cpp", "[", "]"),
        ("a.cpp", "{", "}"),
        ("a.py", "'", "'"),
        ("a.py", "\"", "\""),
        ("a.json", "\"", "\""),
    ] {
        let h = Harness::new(cx, source(name, ""));
        h.type_text(cx, open);
        assert_eq!(h.value(cx), format!("{open}{close}"), "{name}");
        h.type_text(cx, "中文");
        h.type_text(cx, close);
        assert_eq!(h.value(cx), format!("{open}中文{close}"));
        h.type_text(cx, "x");
        assert_eq!(h.value(cx), format!("{open}中文{close}x"));
        h.press(cx, "ctrl-z");
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), format!("{open}{close}"));
        h.press(cx, "ctrl-z");
        assert_eq!(h.title(cx), name);
    }
}

#[gpui_kit::test]
fn pair_backspace_newlines_and_undo(cx: &mut TestAppContext) {
    for (file, open, pair, expanded) in [
        ("main.cpp", "{", "{}", "{\n    \n}"),
        ("hello.py", "(", "()", "(\n    \n)"),
        ("test.json", "[", "[]", "[\n  \n]"),
    ] {
        let h = Harness::new(cx, source(file, ""));
        h.type_text(cx, open);
        h.press(cx, "backspace");
        assert_eq!(h.title(cx), file);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), pair);
        h.press(cx, "enter");
        assert_eq!(h.value(cx), expanded);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), pair);
    }
}

#[gpui_kit::test]
fn automatic_pairs_respect_context_and_manual_language_changes(cx: &mut TestAppContext) {
    for (file, before, opener) in [
        ("a.txt", "", "("),
        ("a.md", "", "["),
        ("a.ini", "", "["),
        ("a.json", "", "("),
        ("a.json", "", "'"),
        ("a.py", "# hello ", "("),
        ("a.cpp", "// 注释 ", "{"),
        ("a.cpp", "word", "'"),
        ("a.py", "", "（"),
    ] {
        let h = Harness::new(cx, source(file, before));
        h.press(cx, "end");
        h.type_text(cx, opener);
        assert_eq!(h.value(cx), format!("{before}{opener}"), "{file}");
    }
    let h = Harness::new(cx, source("new.txt", ""));
    h.syntax(cx, "main.cpp");
    h.type_text(cx, "(");
    assert_eq!(h.value(cx), "()");
    h.press(cx, "ctrl-z");
    h.syntax(cx, "readme.md");
    h.type_text(cx, "(");
    assert_eq!(h.value(cx), "(");
}

#[gpui_kit::test]
fn multi_character_input_ime_and_selection_are_not_expanded(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler;
    let h = Harness::new(cx, source("main.cpp", ""));
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("if (".into())));
    h.press(cx, "ctrl-v");
    assert_eq!(h.value(cx), "if (");
    h.press(cx, "ctrl-a");
    h.type_text(cx, "[");
    assert_eq!(h.value(cx), "[");
    h.update(cx, |window, cx| {
        let text = h.editor.read(cx).current().text.clone();
        text.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            state.replace_text_in_range(None, "你", window, cx);
        });
    });
    assert_eq!(h.value(cx), "[你");
    h.type_text(cx, "(");
    assert_eq!(h.value(cx), "[你()");
}

#[gpui_kit::test]
fn menu_pair_setting_applies_to_existing_and_new_code_tabs(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("main.cpp", ""));
    h.update(cx, |window, cx| window.click("edit-menu", cx));
    h.press(cx, "up");
    h.press(cx, "up");
    h.press(cx, "enter");
    h.type_text(cx, "(");
    assert_eq!(h.value(cx), "(");
    h.press(cx, "ctrl-n");
    h.syntax(cx, "data.json");
    h.type_text(cx, "[");
    assert_eq!(h.value(cx), "[");
    h.press(cx, "ctrl-tab");
    h.update(cx, |window, cx| window.click("edit-menu", cx));
    h.press(cx, "up");
    h.press(cx, "up");
    h.press(cx, "enter");
    h.type_text(cx, "(");
    assert_eq!(h.value(cx), "(()");
}

impl Harness {
    fn pair_ranges(&self, cx: &TestAppContext) -> Vec<std::ops::Range<usize>> {
        self.editor.read_with(cx, |editor, cx| {
            editor.current().brackets.ranges.get_ranges(cx)
        })
    }

    fn select_bytes(&self, cx: &mut TestAppContext, range: std::ops::Range<usize>) {
        self.update(cx, |_, cx| {
            let text = self.editor.read(cx).current().text.clone();
            text.update(cx, |s, cx| s.set_selected_range(range, cx));
        });
    }
}

#[gpui_kit::test]
fn matching_brackets_track_nested_code_and_ignore_comments_and_strings(cx: &mut TestAppContext) {
    let code = "int main() {\n  // }\n  f(\"中)\", a[1]);\n}\n";
    let h = Harness::new(cx, source("main.cpp", code));
    for (open, close) in [("{", "\n}"), ("f(", ");"), ("[", "]")] {
        let left = code.find(open).unwrap() + open.len() - 1;
        let right = code.find(close).unwrap() + usize::from(close == "\n}");
        for caret in [left + 1, right] {
            h.select_bytes(cx, caret..caret);
            assert_eq!(
                h.pair_ranges(cx),
                vec![left..left + 1, right..right + 1],
                "{open} at {caret}"
            );
        }
    }
    for offset in [code.find('}').unwrap(), code.find(")\"").unwrap(), 0] {
        h.select_bytes(cx, offset..offset);
        assert!(h.pair_ranges(cx).is_empty());
    }
    h.select_bytes(cx, 8..10);
    assert!(h.pair_ranges(cx).is_empty());
    assert_eq!(h.title(cx), "main.cpp");
}

#[gpui_kit::test]
fn bracket_markers_update_on_edits_undo_and_syntax_changes(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("data.json", ""));
    h.type_text(cx, "[");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 1..2]);
    h.type_text(cx, "42");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 3..4]);
    h.press(cx, "delete");
    assert!(h.pair_ranges(cx).is_empty());
    h.press(cx, "ctrl-z");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 3..4]);
    h.syntax(cx, "demo.txt");
    assert!(h.pair_ranges(cx).is_empty());
    h.syntax(cx, "test.py");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 3..4]);
    h.press(cx, "ctrl-n");
    assert!(h.pair_ranges(cx).is_empty());
    h.press(cx, "ctrl-tab");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 3..4]);
}

#[gpui_kit::test]
fn matching_read_only_and_unmatched_brackets_do_not_edit_text(cx: &mut TestAppContext) {
    let mut doc = source("data.json", "[\n    1\n]");
    doc.format.endings = Endings::Mixed;
    let h = Harness::new(cx, doc);
    h.press(cx, "right");
    assert_eq!(h.pair_ranges(cx), vec![0..1, 8..9]);
    h.type_text(cx, "{");
    assert_eq!(h.value(cx), "[\n    1\n]");
    let h = Harness::new(cx, source("test.py", "fn(42"));
    h.press(cx, "ctrl-end");
    h.select_bytes(cx, 3..3);
    assert!(h.pair_ranges(cx).is_empty());
}
