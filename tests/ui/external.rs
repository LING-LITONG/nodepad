use super::*;

#[gpui_kit::test]
fn save_conflict_requires_confirmation_for_each_disk_version(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.cpp");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "def").unwrap();
    h.press(cx, "ctrl-w");
    answer(cx, "保存");
    assert_eq!(fs::read(&path).unwrap(), b"def");
    answer(cx, "取消");
    assert_eq!(h.title(cx), "test.cpp *");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    fs::write(&path, "ghi").unwrap();
    answer(cx, "覆盖");
    assert_eq!(fs::read(&path).unwrap(), b"ghi");
    answer(cx, "覆盖");
    assert_eq!(fs::read(&path).unwrap(), b"xabc");
    assert_eq!(h.title(cx), "test.cpp");
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"xyabc");
}

#[gpui_kit::test]
fn deleted_file_can_be_recreated_or_saved_elsewhere(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.py");
    let other = tmp.path().join("other.txt");
    fs::write(&path, "\u{feff}abc\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::remove_file(&path).unwrap();
    h.press(cx, "ctrl-s");
    assert!(!path.exists());
    answer(cx, "重新创建");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}xabc\r\n");
    fs::write(&path, "abc").unwrap();
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    answer(cx, "另存为");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    assert_eq!(fs::read_to_string(&other).unwrap(), "\u{feff}xyabc\r\n");
    assert_eq!(h.title(cx), "other.txt");
}

#[gpui_kit::test]
fn reopening_current_file_offers_safe_reload(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.py");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "def").unwrap();
    h.choose_file(cx, Some(&path));
    assert_eq!(h.value(cx), "xabc");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_some())
    );
    let reload = |cx: &mut TestAppContext| {
        h.update(cx, |window, cx| {
            h.editor.update(cx, |editor, cx| editor.reload(window, cx));
        })
    };
    reload(cx);
    answer(cx, "取消");
    assert_eq!(h.value(cx), "xabc");
    reload(cx);
    answer(cx, "重新加载");
    assert_eq!(h.title(cx), "test.py");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "def");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_none())
    );
}

#[gpui_kit::test]
fn clean_buffer_can_restore_a_deleted_file_after_confirmation(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("配置.json");
    fs::write(&path, "\u{feff}{}\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    fs::remove_file(&path).unwrap();
    h.choose_file(cx, Some(&path));
    assert_eq!(
        h.editor.read_with(cx, |e, _| e.current().external),
        Some(Version::Missing)
    );
    h.press(cx, "ctrl-s");
    assert!(cx.has_pending_prompt());
    assert!(!path.exists());
    answer(cx, "重新创建");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}{}\r\n");
    assert_eq!(h.title(cx), "配置.json");
}

#[gpui_kit::test]
fn detect_format_only_changes_and_keep_live_buffer_on_bad_reload(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("file.txt");
    fs::write(&path, "abc\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    for bytes in ["\u{feff}abc\n", "abc\r\n"] {
        fs::write(&path, bytes).unwrap();
        h.choose_file(cx, Some(&path));
        assert!(
            h.editor
                .read_with(cx, |e, _| e.current().external.is_some())
        );
    }
    fs::write(&path, [0xff]).unwrap();
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| editor.reload(window, cx));
    });
    answer(cx, "确定");
    assert_eq!(h.value(cx), "abc\n");
    assert_eq!(h.title(cx), "file.txt");
    assert_eq!(fs::read(&path).unwrap(), [0xff]);
}
