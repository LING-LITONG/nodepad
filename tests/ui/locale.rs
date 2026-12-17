use super::*;

#[gpui_kit::test]
fn ui_language_keeps_tabs_syntax_cursor_and_undo(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("中文.cpp", "int main() {}"));
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    h.press(cx, "a");
    let switch = |cx: &mut TestAppContext, ui| {
        h.update(cx, |window, cx| {
            h.editor
                .update(cx, |editor, cx| editor.set_ui_language(ui, window, cx));
        });
    };
    assert_eq!(h.title(cx), "未命名 *");
    switch(cx, UiLanguage::English);
    assert_eq!(h.title(cx), "Untitled *");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-w");
    assert!(cx.pending_prompt().unwrap().0.contains("Save changes to"));
    answer(cx, "Cancel");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "中文.cpp *");
    h.editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.current().language.id, "cpp");
        assert_eq!(
            editor.current().text.read(cx).cursor_position().character,
            1
        );
    });
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "int main() {}");
    h.press(cx, "ctrl-tab");
    switch(cx, UiLanguage::Chinese);
    assert_eq!(h.title(cx), "未命名 *");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "未命名");
}

#[gpui_kit::test]
fn english_prompts_preserve_conflict_protection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("示例.py");
    fs::write(&path, "pass").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| {
            editor.set_ui_language(UiLanguage::English, window, cx)
        });
    });
    h.press(cx, "x");
    fs::write(&path, "other").unwrap();
    h.press(cx, "ctrl-s");
    assert_eq!(cx.pending_prompt().unwrap().0, "File changed on disk");
    answer(cx, "Cancel");
    assert_eq!(h.value(cx), "xpass");
    assert_eq!(fs::read(&path).unwrap(), b"other");
    h.press(cx, "ctrl-s");
    answer(cx, "Overwrite");
    assert_eq!(fs::read(&path).unwrap(), b"xpass");
    assert_eq!(h.title(cx), "示例.py");

    drop_files(
        &h,
        vec![tmp.path().to_owned(), tmp.path().join("missing")],
        cx,
    );
    let (title, detail, ..) = cx.pending_prompt().unwrap();
    assert_eq!(title, "Could not open 2 files");
    assert!(detail.contains("Choose a regular file."));
    answer(cx, "OK");
    assert_eq!(h.title(cx), "示例.py");
}
