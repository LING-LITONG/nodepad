use super::*;

#[gpui_kit::test]
fn tabs_restore_edits_selection_undo_and_original_save_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("one.h");
    let b = dir.path().join("two.cpp");
    fs::write(&a, "abc").unwrap();
    fs::write(&b, "def").unwrap();
    let h = Harness::new(cx, crate::document::load(&a).unwrap());
    h.press(cx, "x");
    h.press(cx, "shift-right");
    h.choose_file(cx, Some(&b));
    assert!(!cx.has_pending_prompt());
    h.press(cx, "y");
    h.press(cx, "ctrl-shift-tab");
    assert_eq!(h.title(cx), "one.h *");
    h.press(cx, "z");
    assert_eq!(h.value(cx), "xzbc");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "ydef");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "def");
    h.choose_file(cx, Some(&a));
    assert_eq!(h.value(cx), "xzbc");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&a).unwrap(), b"xzbc");
    assert_eq!(fs::read(&b).unwrap(), b"def");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "two.cpp");
}

#[gpui_kit::test]
fn tabs_cannot_overwrite_another_open_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file.py");
    fs::write(&path, "safe").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-n");
    h.press(cx, "b");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"safe");
    assert!(cx.pending_prompt().unwrap().1.contains("标签"));
    answer(cx, "确定");
    assert_eq!(h.value(cx), "b");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "safe");
}

#[gpui_kit::test]
fn tab_strip_click_double_click_drag_and_close(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.cpp", "A"));
    let id = |cx: &TestAppContext| h.editor.read_with(cx, |e, _| e.current().text.entity_id());
    let a = id(cx);
    h.update(cx, |window, cx| window.double_click("tab-empty", cx));
    let b = id(cx);
    assert_ne!(a, b);
    h.press(cx, "b");
    h.update(cx, |window, cx| window.click("new-tab", cx));
    let c = id(cx);
    assert_ne!(b, c);
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let from = window.find(("tab", a)).bounds().center();
        let to = window.find(("tab", b)).bounds().center();
        window.drag(from, to, cx);
    });
    assert_eq!(id(cx), c);
    h.press(cx, "ctrl-tab");
    assert_eq!(id(cx), b);
    assert_eq!(h.value(cx), "b");
    h.update(cx, |window, cx| window.click(("tab", a), cx));
    assert_eq!(id(cx), a);
    h.update(cx, |window, cx| window.click(("close-tab", c), cx));
    assert_eq!(id(cx), a);
    h.update(cx, |window, cx| window.click(("close-tab", b), cx));
    assert!(cx.has_pending_prompt());
    answer(cx, "取消");
    assert_eq!(h.value(cx), "b");
    h.update(cx, |window, cx| window.click(("close-tab", b), cx));
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "A");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 1);
}

#[gpui_kit::test]
fn tab_aliases_preserve_one_buffer_and_an_edited_blank_keeps_redo(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.py");
    fs::create_dir(tmp.path().join("folder")).unwrap();
    fs::write(&path, "old").unwrap();
    let alias = tmp.path().join("folder/../sample.py");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "z");
    h.press(cx, "ctrl-z");
    h.choose_file(cx, Some(&path));
    h.press(cx, "x");
    h.choose_file(cx, Some(&alias));
    assert_eq!(h.value(cx), "xold");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 2);
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-y");
    assert_eq!(h.value(cx), "z");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(alias.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"old");
    answer(cx, "确定");
    assert_eq!(h.value(cx), "z");
}

#[gpui_kit::test]
fn tab_strip_exposes_active_tab_to_accessibility(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.rs", ""));
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let id = h.editor.read(cx).current().text.entity_id();
        let tab = window.find(("tab", id));
        assert_eq!(tab.role(), Some(gpui_kit::Role::Tab));
        assert_eq!(tab.selected(), Some(true));
    });
}
