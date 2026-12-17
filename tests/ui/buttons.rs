use super::*;

fn select_destination(cx: &mut TestAppContext, path: Option<&Path>) {
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| path.map(Path::to_owned));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn first_save_button_allows_cancel_and_retry_with_more_edits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("新文本.txt");
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "甲");
    h.click(cx, "save");
    select_destination(cx, None);
    assert_eq!(h.title(cx), "未命名 *");
    h.type_text(cx, "乙");
    h.click(cx, "save");
    select_destination(cx, Some(&file));
    assert_eq!(h.title(cx), "新文本.txt");
    assert_eq!(fs::read_to_string(file).unwrap(), "甲乙");
}

#[gpui_kit::test]
fn cancelled_save_as_button_keeps_original_destination(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("原件.txt");
    fs::write(&file, "old").unwrap();
    let h = Harness::new(cx, crate::document::load(&file).unwrap());
    h.toolbar_mode(cx, 0);
    h.press(cx, "x");
    h.click(cx, "save-as");
    select_destination(cx, None);
    assert_eq!(h.title(cx), "原件.txt *");
    assert_eq!(fs::read(&file).unwrap(), b"old");
    h.click(cx, "save");
    assert_eq!(h.title(cx), "原件.txt");
    assert_eq!(fs::read(file).unwrap(), b"xold");
}

#[gpui_kit::test]
fn failed_save_as_button_can_retry_to_a_new_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.txt");
    let copy = dir.path().join("copy.py");
    fs::write(&file, "pass").unwrap();
    let h = Harness::new(cx, crate::document::load(&file).unwrap());
    h.toolbar_mode(cx, 0);
    h.press(cx, "x");
    h.click(cx, "save-as");
    select_destination(cx, Some(&dir.path().join("missing/copy.py")));
    assert!(cx.pending_prompt().unwrap().1.contains("copy.py"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "main.txt *");
    assert_eq!(h.value(cx), "xpass");
    h.click(cx, "save-as");
    select_destination(cx, Some(&copy));
    assert_eq!(h.title(cx), "copy.py");
    assert_eq!(fs::read(file).unwrap(), b"pass");
    assert_eq!(fs::read(copy).unwrap(), b"xpass");
    h.press(cx, "ctrl-/");
    assert_eq!(h.value(cx), "# xpass");
}

#[gpui_kit::test]
fn save_button_writes_only_the_active_dirty_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("a.txt");
    let second = dir.path().join("b.txt");
    fs::write(&first, "A").unwrap();
    fs::write(&second, "B").unwrap();
    let h = Harness::new(cx, crate::document::load(&first).unwrap());
    h.press(cx, "x");
    h.choose_file(cx, Some(&second));
    h.press(cx, "y");
    h.click(cx, "save");
    assert_eq!(h.title(cx), "b.txt");
    assert_eq!(fs::read(second).unwrap(), b"yB");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "a.txt *");
    assert_eq!(h.value(cx), "xA");
    assert_eq!(fs::read(first).unwrap(), b"A");
}

#[gpui_kit::test]
fn keeping_local_changes_still_requires_confirmation_on_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("冲突.txt");
    fs::write(&path, "old").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "new").unwrap();
    h.choose_file(cx, Some(&path));
    h.click(cx, "keep");
    h.press(cx, "y");
    h.click(cx, "save");
    assert_eq!(fs::read(&path).unwrap(), b"new");
    answer(cx, "取消");
    assert_eq!(h.title(cx), "冲突.txt *");
    assert_eq!(h.value(cx), "xyold");
    assert_eq!(fs::read(path).unwrap(), b"new");
}

#[gpui_kit::test]
fn reload_button_protects_draft_until_confirmed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("重载.txt");
    fs::write(&path, "old").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "new").unwrap();
    h.choose_file(cx, Some(&path));
    h.click(cx, "reload");
    answer(cx, "取消");
    assert_eq!(h.value(cx), "xold");
    h.click(cx, "reload");
    answer(cx, "重新加载");
    assert_eq!(h.title(cx), "重载.txt");
    assert_eq!(h.value(cx), "new");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "new");
}

#[gpui_kit::test]
fn deleted_file_copy_button_preserves_format_without_recreating_original(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.txt");
    let copy = dir.path().join("保留.txt");
    fs::write(&path, "\u{feff}文本\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    fs::remove_file(&path).unwrap();
    h.press(cx, "ctrl-tab");
    h.click(cx, "copy-out");
    select_destination(cx, Some(&copy));
    assert_eq!(h.title(cx), "保留.txt");
    assert!(!path.exists());
    assert_eq!(fs::read_to_string(copy).unwrap(), "\u{feff}x文本\r\n");
}
