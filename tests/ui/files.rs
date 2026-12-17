use super::*;

#[gpui_kit::test]
fn open_and_new_isolate_undo_language_and_focus(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("新 文件.json");
    fs::write(&path, "\u{feff}{\r\n}").unwrap();
    let h = Harness::new(cx, source("demo.cpp", "int main() {}"));
    h.press(cx, "ctrl-g");
    h.press(cx, "escape");
    h.choose_file(cx, Some(&path));
    assert_eq!(h.title(cx), "新 文件.json");
    assert_eq!(h.value(cx), "{\n}");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "{\n}");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x{\n}");
    h.press(cx, "ctrl-n");
    assert!(!cx.has_pending_prompt());
    assert_eq!(h.title(cx), "未命名");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "");
    h.press(cx, "a");
    assert_eq!(h.value(cx), "a");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}{\r\n}");
}

#[gpui_kit::test]
fn failed_or_cancelled_switch_keeps_current_edits_and_selection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let bad = tmp.path().join("bad.py");
    fs::write(&bad, [0xff]).unwrap();
    let h = Harness::new(cx, source("orig.cpp", "test"));
    h.press(cx, "a");
    h.press(cx, "shift-right");
    h.choose_file(cx, None);
    h.press(cx, "ctrl-w");
    answer(cx, "取消");
    h.choose_file(cx, Some(&bad));
    assert!(cx.pending_prompt().unwrap().1.contains("UTF-8"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "orig.cpp *");
    assert_eq!(h.value(cx), "atest");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "axest");
}

#[gpui_kit::test]
fn drops_keep_edits_and_open_multiple_paths_once(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("拖入.py");
    fs::write(&path, "pass").unwrap();
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    let second = tmp.path().join("另一个.json");
    fs::write(&second, "{}").unwrap();
    drop_files(&h, vec![path.clone(), second.clone(), path], cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(h.value(cx), "pass");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "{}");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-tab");
    drop_files(&h, vec![tmp.path().to_owned()], cx);
    assert!(cx.pending_prompt().unwrap().1.contains("普通文件"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "拖入.py");
    assert_eq!(h.value(cx), "pass");
}

#[gpui_kit::test]
fn tabs_batch_picker_reuses_startup_blank_and_checks_disk_on_switch(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("demo.py");
    let b = tmp.path().join("other.json");
    fs::write(&a, "foo").unwrap();
    fs::write(&b, "{}").unwrap();
    let h = Harness::new(cx, Document::default());
    h.press(cx, "ctrl-o");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.multiple);
        Some(vec![a.clone(), tmp.path().join("missing"), b.clone()])
    });
    cx.run_until_parked();
    answer(cx, "确定");
    assert_eq!(h.title(cx), "other.json");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 2);
    fs::write(&a, "bar").unwrap();
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "foo");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_some())
    );
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| editor.reload(window, cx))
    });
    assert_eq!(h.value(cx), "bar");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "other.json");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_none())
    );
}
