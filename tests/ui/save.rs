use super::*;

#[gpui_kit::test]
fn save_shortcut_preserves_original_and_undo_tracks_saved_text(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("测试 文本.txt");
    fs::write(&path, "\u{feff}周五\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "x");
    assert_eq!(h.title(cx), "测试 文本.txt *");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), "\u{feff}y周五\r\n".as_bytes());
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "测试 文本.txt *");
}

#[gpui_kit::test]
fn cancelled_first_save_and_save_as_keep_the_right_destination(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("第一份.txt");
    let other = dir.path().join("第二份.txt");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(h.title(cx), "未命名 *");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "第一份.txt");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "第二份.txt");
    assert_eq!(fs::read(&other).unwrap(), b"a");
    h.press(cx, "b");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"a");
    assert_eq!(fs::read(&other).unwrap(), b"ab");
}

#[gpui_kit::test]
fn failed_save_as_keeps_path_and_buffer_for_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("原稿.txt");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("missing/copy")));
    cx.run_until_parked();
    assert!(cx.pending_prompt().unwrap().1.contains("copy"));
    assert_eq!(h.title(cx), "原稿.txt *");
    assert_eq!(h.value(cx), "xabc");
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    cx.simulate_prompt_answer("确定");
    cx.run_until_parked();
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"xabc");
}

#[gpui_kit::test]
fn mixed_document_ignores_both_save_shortcuts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("只读.txt");
    fs::write(&path, "a\nb\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-s");
    h.press(cx, "ctrl-shift-s");
    assert!(!cx.did_prompt_for_new_path());
    assert!(!cx.has_pending_prompt());
    assert!(h.title(cx).contains("只读"));
    assert_eq!(fs::read(&path).unwrap(), b"a\nb\r\n");
}

#[gpui_kit::test]
fn keeps_the_latest_save_request_without_saving_later_keystrokes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("快速保存.txt");
    fs::write(&path, "").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    // Dispatch a second save before the first background task can finish.
    h.update(cx, |window, cx| {
        for key in ["a", "ctrl-s", "b", "ctrl-s", "c"] {
            window.press(key, cx);
        }
    });
    assert_eq!(fs::read(&path).unwrap(), b"ab");
    assert_eq!(h.value(cx), "abc");
    assert_eq!(h.title(cx), "快速保存.txt *");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    assert_eq!(h.title(cx), "快速保存.txt");
}

#[gpui_kit::test]
fn partial_edits_preserve_unrelated_bytes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    for (file, before) in [
        ("single.json", "{ \"name\": \"中文\", \"count\": 1 }"),
        ("partial.json", "{\n  \"count\": ["),
        ("note.md", "# 标题  \r\n\r\n* todo  \r\n"),
        ("test.cpp", "\u{feff}// demo\r\n\treturn 1;\r\n"),
    ] {
        let path = dir.path().join(file);
        fs::write(&path, before).unwrap();
        let h = Harness::new(cx, crate::document::load(&path).unwrap());
        h.press(cx, "end");
        h.press(cx, "space");
        h.press(cx, "ctrl-s");
        let mut expected = before.to_string();
        expected.insert(before.find(['\r', '\n']).unwrap_or(before.len()), ' ');
        assert_eq!(fs::read(&path).unwrap(), expected.as_bytes(), "{file}");
    }
}
