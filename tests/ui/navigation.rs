use super::*;

#[gpui_kit::test]
fn jump_to_line_focuses_source_and_does_not_dirty_it(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.py", "你好🐈\nsecond\nlast"));
    h.press(cx, "end");
    h.press(cx, "ctrl-g");
    h.press(cx, "2");
    h.press(cx, "enter");
    assert_eq!(h.title(cx), "demo.py");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "你好🐈\nxsecond\nlast");
    h.press(cx, "ctrl-z");
    h.press(cx, "ctrl-g");
    h.press(cx, "3");
    h.press(cx, "enter");
    h.press(cx, "y");
    assert_eq!(h.value(cx), "你好🐈\nsecond\nylast");
    h.press(cx, "ctrl-g");
    h.press(cx, "1");
    h.press(cx, "enter");
    h.press(cx, "x");
    assert!(h.value(cx).starts_with("x你好"));
}

#[gpui_kit::test]
fn jump_to_line_rejects_invalid_input_and_escape_restores_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.cpp", "first\nsecond\n"));
    h.press(cx, "shift-right");
    for key in ["0", "4", "a", "backspace"] {
        h.press(cx, "ctrl-g");
        h.press(cx, key);
        h.press(cx, "enter");
        assert_eq!(h.title(cx), "demo.cpp");
        h.update(cx, |window, cx| {
            let state = h.editor.read(cx).current().text.read(cx);
            assert!(!state.focus_handle(cx).is_focused(window));
            assert_eq!(state.selected_range(), 0..1);
        });
        h.press(cx, "escape");
    }
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xirst\nsecond\n");
}

#[gpui_kit::test]
fn jump_to_line_works_in_empty_and_read_only_documents(cx: &mut TestAppContext) {
    for (doc, line) in [
        (Document::default(), "1"),
        (
            Document {
                text: "a\nb\n".into(),
                format: crate::document::Format {
                    endings: Endings::Mixed,
                    encoding: Default::default(),
                },
                ..Document::default()
            },
            "3",
        ),
    ] {
        let h = Harness::new(cx, doc);
        h.press(cx, "ctrl-g");
        h.press(cx, line);
        h.press(cx, "enter");
        h.update(cx, |window, cx| {
            let e = h.editor.read(cx);
            let state = e.current().text.read(cx);
            assert!(state.focus_handle(cx).is_focused(window));
            assert_eq!(state.cursor(), e.current().document.text.len());
            assert!(!e.current().dirty);
        });
    }
}

#[gpui_kit::test]
fn column_counts_characters_and_switching_keeps_the_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.update(cx, |window, cx| window.input("你好🐈", cx));
    h.update(cx, |window, cx| {
        let text = &h.editor.read(cx).current().text;
        assert_eq!(text.read(cx).cursor_position().character, 3);
        window.press("shift-left", cx);
        h.editor.update(cx, |e, cx| {
            e.set_language(Language::detect(Some(Path::new("test.json"))), window, cx);
            assert_eq!(
                e.current().text.read(cx).selected_range(),
                "你好".len().."你好🐈".len()
            );
        });
    });
    assert_eq!(h.title(cx), "未命名 *");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "你好x");
}
