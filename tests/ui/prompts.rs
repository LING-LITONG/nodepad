use super::*;

fn with_linux_prompt(cx: &mut TestAppContext, path: &Path) -> Harness {
    let h = Harness::new(cx, crate::document::load(path).unwrap());
    cx.update(prompt::install);
    h
}

#[track_caller]
fn check_prompt(h: &Harness, cx: &mut TestAppContext, visible: bool) {
    let caller = std::panic::Location::caller();
    h.update(cx, |window, _| {
        assert_eq!(window.has_active_prompt(), visible, "from {caller}")
    });
}

#[gpui_kit::test]
fn escape_cancels_close_and_returns_to_the_same_edit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("草稿.txt");
    fs::write(&path, "原文").unwrap();
    let h = with_linux_prompt(cx, &path);
    h.press(cx, "x");
    h.request_close(cx);
    check_prompt(&h, cx, true);
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    h.press(cx, "escape");
    check_prompt(&h, cx, false);
    assert_eq!(h.value(cx), "x原文");
    assert_eq!(h.title(cx), "草稿.txt *");
    assert_eq!(fs::read_to_string(&path).unwrap(), "原文");
    h.press(cx, "z");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read_to_string(&path).unwrap(), "xz原文");
}

#[gpui_kit::test]
fn enter_acknowledges_a_failed_save_and_allows_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("emoji.txt");
    fs::write(&path, "😀").unwrap();
    let h = with_linux_prompt(cx, &path);
    h.resize(cx, 1040., 640.);
    h.menu(cx, "encoding-menu", "GBK");
    h.press(cx, "ctrl-s");
    check_prompt(&h, cx, true);
    h.press(cx, "enter");
    check_prompt(&h, cx, false);
    assert_eq!(h.title(cx), "emoji.txt *");
    assert_eq!(fs::read_to_string(&path).unwrap(), "😀");
    h.menu(cx, "encoding-menu", "GB18030");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"\x94\x39\xfc\x36");
    assert_eq!(h.title(cx), "emoji.txt");
}

#[gpui_kit::test]
fn conflict_defaults_to_cancel_and_rechecks_after_keyboard_confirmation(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.cpp");
    fs::write(&path, "old").unwrap();
    let h = with_linux_prompt(cx, &path);
    h.press(cx, "x");
    fs::write(&path, "other").unwrap();
    h.press(cx, "ctrl-s");
    check_prompt(&h, cx, true);
    h.press(cx, "enter");
    check_prompt(&h, cx, false);
    assert_eq!(fs::read(&path).unwrap(), b"other");
    assert_eq!(h.title(cx), "source.cpp *");
    h.press(cx, "ctrl-s");
    check_prompt(&h, cx, true);
    h.press(cx, "shift-tab");
    fs::write(&path, "changed again").unwrap();
    h.press(cx, "enter");
    assert_eq!(fs::read(&path).unwrap(), b"changed again");
    check_prompt(&h, cx, true);
    h.press(cx, "tab");
    h.press(cx, "right");
    h.press(cx, "enter");
    check_prompt(&h, cx, false);
    assert_eq!(fs::read(path).unwrap(), b"xold");
    assert_eq!(h.title(cx), "source.cpp");
}

#[gpui_kit::test]
fn close_and_overwrite_identify_the_target_among_same_named_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let a = dir
        .path()
        .join("alpha")
        .join("同名的工作笔记-123456789.txt");
    let b = dir.path().join("beta").join(a.file_name().unwrap());
    for path in [&a, &b] {
        fs::create_dir(path.parent().unwrap()).unwrap();
        fs::write(path, "old").unwrap();
    }
    let h = Harness::new(cx, crate::document::load(&a).unwrap());
    h.press(cx, "x");
    h.choose_file(cx, Some(&b));
    h.press(cx, "y");
    h.request_close(cx);
    assert!(
        cx.pending_prompt()
            .unwrap()
            .1
            .contains(&b.display().to_string())
    );
    answer(cx, "放弃");
    assert!(
        cx.pending_prompt()
            .unwrap()
            .1
            .contains(&a.display().to_string())
    );
    answer(cx, "取消");
    fs::write(&a, "new").unwrap();
    h.press(cx, "ctrl-s");
    assert!(
        cx.pending_prompt()
            .unwrap()
            .1
            .contains(&a.display().to_string())
    );
    answer(cx, "取消");
    assert_eq!(fs::read(a).unwrap(), b"new");
    assert_eq!(fs::read(b).unwrap(), b"old");
    assert_eq!(h.value(cx), "xold");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "yold");
}

#[gpui_kit::test]
fn long_paths_scroll_without_pushing_buttons_off_screen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(format!("{}.txt", "weekly-report-".repeat(12)));
    fs::write(&path, "original").unwrap();
    let h = with_linux_prompt(cx, &path);
    h.change_language(cx, "English");
    h.resize(cx, 360., 220.);
    h.press(cx, "x");
    h.press(cx, "ctrl-w");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let prompt = window.find("file-prompt").bounds();
        assert!(prompt.top() >= px(0.) && prompt.bottom() <= px(220.));
        let mut right = prompt.left();
        for i in 0..3_usize {
            let b = window.find(("prompt-button", i)).bounds();
            assert!(b.left() >= right && b.right() <= prompt.right());
            assert!(
                b.bottom() <= prompt.bottom()
                    && b.top() >= window.find("prompt-detail").bounds().bottom()
            );
            right = b.right();
        }
    });
    let text_top = |cx: &mut TestAppContext| {
        let mut top = px(0.);
        h.update(cx, |window, cx| {
            window.render_frame(cx);
            top = window.find("prompt-text").bounds().top();
        });
        top
    };
    let before = text_top(cx);
    h.press(cx, "pagedown");
    assert!(text_top(cx) < before);
    h.press(cx, "pageup");
    assert_eq!(text_top(cx), before);
    h.update(cx, |window, cx| {
        window.click(("prompt-button", 2_usize), cx)
    });
    check_prompt(&h, cx, false);
    assert_eq!(h.value(cx), "xoriginal");
    assert_eq!(fs::read(path).unwrap(), b"original");
}

#[gpui_kit::test]
fn keyboard_close_saves_one_tab_and_can_cancel_the_next(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("a.txt");
    let last = dir.path().join("b.txt");
    fs::write(&first, "a").unwrap();
    fs::write(&last, "b").unwrap();
    let h = with_linux_prompt(cx, &first);
    h.press(cx, "1");
    h.choose_file(cx, Some(&last));
    h.press(cx, "2");
    h.request_close(cx);
    h.press(cx, "enter");
    check_prompt(&h, cx, true);
    assert_eq!(fs::read(&last).unwrap(), b"2b");
    h.press(cx, "tab");
    h.press(cx, "escape");
    check_prompt(&h, cx, false);
    assert_eq!(h.title(cx), "a.txt *");
    assert_eq!(h.value(cx), "1a");
    h.press(cx, "ctrl-w");
    h.press(cx, "tab");
    h.press(cx, "enter");
    assert_eq!(h.title(cx), "b.txt");
    assert_eq!(fs::read(&first).unwrap(), b"a");
}

#[gpui_kit::test]
fn input_method_shortcut_cannot_discard_changes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("note.txt");
    fs::write(&path, "original").unwrap();
    let h = with_linux_prompt(cx, &path);
    h.press(cx, "x");
    h.press(cx, "ctrl-w");
    h.press(cx, "right");
    h.press(cx, "ctrl-space");
    check_prompt(&h, cx, true);
    h.press(cx, "escape");
    assert_eq!(h.value(cx), "xoriginal");
    assert_eq!(h.title(cx), "note.txt *");
}

#[gpui_kit::test]
fn reload_warning_shows_the_path_and_cancels_safely(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("same.txt");
    fs::write(&path, "one").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "two").unwrap();
    h.choose_file(cx, Some(&path));
    h.click(cx, "reload");
    assert!(
        cx.pending_prompt()
            .unwrap()
            .1
            .contains(&path.display().to_string())
    );
    answer(cx, "取消");
    assert_eq!(h.value(cx), "xone");
    assert_eq!(fs::read(path).unwrap(), b"two");
}
