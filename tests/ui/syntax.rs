use super::*;

#[gpui_kit::test]
fn source_newlines_obey_language_and_undo(cx: &mut TestAppContext) {
    for (file, code, indent) in [
        ("demo.cpp", "int main() {", "    "),
        ("demo.c", "\tif (ready) {", "\t\t"),
        ("demo.py", "def main():", "    "),
        ("demo.json", "  \"names\": [", "    "),
        ("demo.json", "    {", "      "),
        ("demo.py", "\tif active:", "\t\t"),
        ("demo.yaml", "  - value", "  "),
        ("demo.json", "\"literal {\": \"{\"", ""),
        ("demo.py", "# comment:", ""),
        ("demo.cpp", "// test {", ""),
        ("demo.txt", "  regular {", ""),
    ] {
        with_editor(cx, source(file, code), |window, cx, text| {
            window.press("end", cx);
            window.press("enter", cx);
            assert_eq!(
                text.read(cx).value().as_ref(),
                format!("{code}\n{indent}"),
                "{file}"
            );
            window.press("ctrl-z", cx);
            assert_eq!(text.read(cx).value().as_ref(), code);
        });
    }
}

#[gpui_kit::test]
fn source_shows_gutter(cx: &mut TestAppContext) {
    with_editor(cx, source("demo.cpp", "// hello\nint x;"), |_, cx, text| {
        assert!(text.read(cx).line_number_width() > px(0.));
    });
}

#[gpui_kit::test]
fn switching_syntax_or_saving_a_copy_keeps_history(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("副本.json");
    let h = Harness::new(cx, source("foo.h", "42"));
    let language = |cx: &TestAppContext| {
        h.editor
            .read_with(cx, |e, cx| e.current().text.read(cx).language_name())
    };
    assert_eq!(language(cx).as_ref(), "c");
    h.update(cx, |window, cx| {
        h.editor.update(cx, |e, cx| {
            e.set_language(Language::detect(Some(Path::new("test.cpp"))), window, cx);
        });
    });
    assert_eq!(language(cx).as_ref(), "cpp");
    assert_eq!(h.title(cx), "foo.h");
    h.press(cx, "1");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "cpp");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("invalid/demo.py")));
    cx.run_until_parked();
    cx.simulate_prompt_answer("确定");
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "cpp");
    assert_eq!(h.title(cx), "foo.h *");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "json");
    assert_eq!(std::fs::read_to_string(copy).unwrap(), "142");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "42");
    assert_eq!(h.title(cx), "副本.json *");
}

#[gpui_kit::test]
fn json_newlines_follow_nested_values_and_ignore_escaped_quotes(cx: &mut TestAppContext) {
    for (before, after, expected) in [
        (r#"{"a":[1,"#, "2]}", "\n    |2]}"),
        (r#"{"a":["中文\"{{","#, "2]}", "\n    |2]}"),
        (r#"{"a":["#, "]}", "\n    |\n  ]}"),
        (r#"{"a":[1,"#, " 2]}", "\n    |2]}"),
        (r#"{"a":[1, "#, "2]}", "\n    |2]}"),
        (r#"{"a":[1,"#, "  2]}", "\n    |2]}"),
        ("{\n  \"a\": [1,", "2]}", "\n    |2]}"),
        (r#"{"a":[1,2"#, "]}", "\n  |]}"),
        (r#"{"a":[1,{"#, "", "\n      |"),
    ] {
        let original = format!("{before}{after}");
        with_editor(cx, source("demo.json", &original), |window, cx, text| {
            let off = before.len();
            text.update(cx, |state, cx| state.set_selected_range(off..off, cx));
            window.press("enter", cx);
            assert_eq!(
                text.read(cx).value().as_ref(),
                format!("{before}{}", expected.replace('|', ""))
            );
            assert_eq!(text.read(cx).cursor(), off + expected.find('|').unwrap());
            window.press("ctrl-z", cx);
            assert_eq!(text.read(cx).value().as_ref(), original);
        });
    }
}

#[gpui_kit::test]
fn markdown_prose_keeps_indentation_after_punctuation(cx: &mut TestAppContext) {
    with_editor(cx, source("note.md", "  说明 ("), |window, cx, text| {
        window.press("end", cx);
        window.press("enter", cx);
        assert_eq!(text.read(cx).value().as_ref(), "  说明 (\n  ");
    });
}
