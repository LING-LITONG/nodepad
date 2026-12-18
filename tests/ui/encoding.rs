use super::*;

#[gpui_kit::test]
fn encoding_and_endings_change_on_save_and_are_local_to_a_tab(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("旧.cpp");
    fs::write(&path, "中文\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 1040., 680.);
    h.menu(cx, "encoding-status", "GBK");
    h.menu(cx, "endings-status", "CRLF");
    assert_eq!(h.title(cx), "旧.cpp *");
    assert_eq!(fs::read(&path).unwrap(), "中文\n".as_bytes());
    h.press(cx, "ctrl-n");
    h.type_text(cx, "😀");
    h.press(cx, "ctrl-tab");
    h.click(cx, "save");
    assert_eq!(fs::read(&path).unwrap(), b"\xd6\xd0\xce\xc4\r\n");
    assert_eq!(h.title(cx), "旧.cpp");
    h.menu(cx, "encoding-menu", "UTF-16 BE BOM");
    h.menu(cx, "endings-status", "LF");
    let copy = tmp.path().join("copy.cpp");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "copy.cpp");
    assert_eq!(fs::read(copy).unwrap(), b"\xfe\xff\x4e\x2d\x65\x87\0\n");
    assert_eq!(fs::read(path).unwrap(), b"\xd6\xd0\xce\xc4\r\n");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "😀");
}

#[gpui_kit::test]
fn failed_gbk_write_during_close_can_retry_as_gb18030(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("a.txt");
    fs::write(&path, "😀").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 1040., 680.);
    h.menu(cx, "encoding-menu", "GBK");
    h.press(cx, "ctrl-w");
    answer(cx, "保存");
    assert!(cx.pending_prompt().unwrap().1.contains("GBK"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "a.txt *");
    assert_eq!(h.value(cx), "😀");
    assert_eq!(fs::read(&path).unwrap(), "😀".as_bytes());
    h.menu(cx, "encoding-menu", "GB18030");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(path).unwrap(), b"\x94\x39\xfc\x36");
    assert_eq!(h.title(cx), "a.txt");
}

#[gpui_kit::test]
fn forced_reading_disambiguates_bytes_and_guards_dirty_reload(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("a.txt");
    fs::write(&path, b"\x2d\x4e\x87\x65").unwrap();
    let h = Harness::new(cx, Document::default());
    h.resize(cx, 1040., 680.);
    h.click(cx, "encoding-menu");
    for key in ["down", "right", "down", "down", "down", "enter"] {
        h.press(cx, key);
    }
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();
    assert_eq!(h.value(cx), "中文");
    h.press(cx, "x");
    let reopen = |cx: &mut TestAppContext, index: usize| {
        h.click(cx, "encoding-menu");
        for key in ["down", "down", "right"] {
            h.press(cx, key);
        }
        for _ in 0..index {
            h.press(cx, "down");
        }
        h.press(cx, "enter");
    };
    reopen(cx, 1);
    answer(cx, "取消");
    assert_eq!(h.value(cx), "x中文");
    reopen(cx, 1);
    answer(cx, "重新加载");
    assert!(cx.pending_prompt().unwrap().1.contains("UTF-8"));
    answer(cx, "确定");
    assert_eq!(h.value(cx), "x中文");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "a.txt");
    reopen(cx, 4);
    assert_eq!(h.value(cx), "中文");
    h.press(cx, "x");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(path).unwrap(), b"x\0\x2d\x4e\x87\x65");
}

#[gpui_kit::test]
fn ambiguous_gbk_reopens_existing_tab_and_checks_disk_before_conversion(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("双解.txt");
    fs::write(&path, b"\xc2\xa9\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert_eq!(h.value(cx), "©\n");
    h.resize(cx, 1040., 680.);
    h.press(cx, "x");
    h.click(cx, "encoding-menu");
    for key in ["down", "right", "down", "enter"] {
        h.press(cx, key);
    }
    cx.simulate_path_prompt_response(|options| {
        assert!(!options.multiple);
        Some(vec![path.clone()])
    });
    cx.run_until_parked();
    answer(cx, "重新加载");
    assert_eq!(h.value(cx), "漏\n");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 1);
    h.menu(cx, "endings-status", "CRLF");
    assert_eq!(h.title(cx), "双解.txt *");
    h.menu(cx, "endings-status", "LF");
    assert_eq!(h.title(cx), "双解.txt");
    h.menu(cx, "encoding-menu", "UTF-8");
    fs::write(&path, b"\xc2\xa9\r\n").unwrap();
    h.press(cx, "ctrl-s");
    answer(cx, "取消");
    assert_eq!(h.title(cx), "双解.txt *");
    assert_eq!(fs::read(&path).unwrap(), b"\xc2\xa9\r\n");
    h.press(cx, "ctrl-s");
    answer(cx, "覆盖");
    assert_eq!(fs::read(&path).unwrap(), "漏\n".as_bytes());
}

#[gpui_kit::test]
fn mixed_utf16_cannot_change_format_and_long_status_fits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.cpp");
    let bytes = b"\xff\xfeA\0\r\0\n\0B\0\n\0";
    fs::write(&path, bytes).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert_eq!(h.value(cx), "A\nB\n");
    for locale in ["简体中文", "English"] {
        h.resize(cx, 1040., 680.);
        h.change_language(cx, locale);
        h.click(cx, "encoding-menu");
        h.update(cx, |window, cx| {
            window.render_frame(cx);
            let menu = window.within("popup-menu");
            for label in ["GBK", "GB18030", "UTF-16 BE BOM", "UTF-16 LE"] {
                assert_eq!(menu.find_by_label(label).disabled(), Some(true));
            }
        });
        h.press(cx, "escape");
        h.click(cx, "endings-status");
        h.update(cx, |window, cx| {
            window.render_frame(cx);
            let menu = window.within("popup-menu");
            for label in ["LF", "CRLF"] {
                assert_eq!(menu.find_by_label(label).disabled(), Some(true));
            }
        });
        h.press(cx, "escape");
        for width in [540., 550., 730., 840.] {
            h.resize(cx, width, 460.);
            h.update(cx, |window, cx| {
                window.render_frame(cx);
                let enc = window.find("encoding-status").bounds();
                let end = window.find("endings-status").bounds();
                let zoom = window.find("zoom-status").bounds();
                assert!(
                    enc.right() <= end.left()
                        && end.right() <= zoom.left()
                        && zoom.right() <= px(width),
                    "{locale} {width} {enc:?} {end:?} {zoom:?}"
                );
            });
        }
    }
    h.press(cx, "x");
    h.press(cx, "ctrl-s");
    assert_eq!(h.value(cx), "A\nB\n");
    assert_eq!(fs::read(&path).unwrap(), bytes);
}
