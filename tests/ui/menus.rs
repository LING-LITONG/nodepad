use super::*;

#[gpui_kit::test]
fn new_from_menu_focuses_blank_and_keeps_draft(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "草稿");
    h.menu(cx, "file-menu", "新建");
    assert_eq!(h.value(cx), "");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "草稿");
}

#[gpui_kit::test]
fn open_menu_accepts_multiple_files_and_focuses_last_success(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let first = tmp.path().join("甲.txt");
    let second = tmp.path().join("乙.txt");
    fs::write(&first, "one").unwrap();
    fs::write(&second, "two").unwrap();
    let h = Harness::new(cx, Document::default());
    h.menu(cx, "file-menu", "打开文件…");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.multiple && options.files && !options.directories);
        Some(vec![first, second])
    });
    cx.run_until_parked();
    assert_eq!(h.title(cx), "乙.txt");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xtwo");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "one");
}

#[gpui_kit::test]
fn close_menu_can_cancel_then_discard_without_writing(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("note.txt");
    fs::write(&file, "old").unwrap();
    let h = Harness::new(cx, crate::document::load(&file).unwrap());
    h.press(cx, "x");
    h.menu(cx, "file-menu", "关闭标签");
    answer(cx, "取消");
    assert_eq!(h.value(cx), "xold");
    h.menu(cx, "file-menu", "关闭标签");
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "");
    assert_eq!(h.title(cx), "未命名");
    assert_eq!(fs::read(&file).unwrap(), b"old");
}

#[gpui_kit::test]
fn recent_menu_distinguishes_same_name_and_reuses_dirty_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("note.txt");
    let other = dir.path().join("sub");
    fs::create_dir(&other).unwrap();
    let second = other.join("note.txt");
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();
    let h = Harness::new(cx, crate::document::load(&first).unwrap());
    h.press(cx, "x");
    h.choose_file(cx, Some(&second));
    assert_eq!(h.value(cx), "second");
    h.menu(cx, "file-menu", first.to_str().unwrap());
    assert_eq!(h.value(cx), "xfirst");
    assert_eq!(h.title(cx), "note.txt *");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 2);
}

#[gpui_kit::test]
fn clear_recent_menu_keeps_file_and_open_edits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("保留.txt");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    h.menu(cx, "file-menu", "清空最近记录");
    h.press(cx, "y");
    assert_eq!(h.value(cx), "xyabc");
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    h.click(cx, "file-menu");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let item = window.within("popup-menu").find_by_label("暂无记录");
        assert_eq!(item.disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn mixed_newlines_disable_menu_save_and_hide_status_buttons(cx: &mut TestAppContext) {
    let mut doc = source("read.txt", "alpha\nbeta\n");
    doc.format.endings = Endings::Mixed;
    let h = Harness::new(cx, doc);
    h.click(cx, "file-menu");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        for id in ["save", "save-as"] {
            assert!(window.try_find(id).is_none(), "{id}");
        }
        let menu = window.within("popup-menu");
        for label in ["保存", "另存为…"] {
            assert_eq!(menu.find_by_label(label).disabled(), Some(true), "{label}");
        }
    });
    h.press(cx, "escape");
    h.type_text(cx, "new");
    assert_eq!(h.value(cx), "alpha\nbeta\n");
}

#[gpui_kit::test]
fn english_save_as_menu_switches_destination_then_save_updates_copy(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("原件.txt");
    let copy = dir.path().join("copy.txt");
    fs::write(&file, "one").unwrap();
    let h = Harness::new(cx, crate::document::load(&file).unwrap());
    h.menu(cx, "ui-language", "English");
    h.press(cx, "x");
    h.menu(cx, "file-menu", "Save As…");
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "copy.txt");
    h.press(cx, "y");
    h.menu(cx, "file-menu", "Save");
    assert_eq!(fs::read(copy).unwrap(), b"xyone");
    assert_eq!(fs::read(file).unwrap(), b"one");
}
