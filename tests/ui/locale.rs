use super::*;
use gpui_kit::test::TestQueryExt;

#[gpui_kit::test]
fn ui_language_keeps_tabs_syntax_cursor_and_undo(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("中文.cpp", "int main() {}"));
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    h.press(cx, "a");
    assert_eq!(h.title(cx), "未命名 *");
    h.change_language(cx, "English");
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
    h.change_language(cx, "简体中文");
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
    h.change_language(cx, "English");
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

impl Harness {
    pub(super) fn open_settings(&self, cx: &mut TestAppContext) {
        let (settings, open) = self.editor.read_with(cx, |editor, _| match editor.ui {
            UiLanguage::Chinese => ("设置…", "打开文件…"),
            UiLanguage::English => ("Settings…", "Open File…"),
        });
        self.click(cx, "file-menu");
        self.update(cx, |window, cx| {
            window.render_frame(cx);
            let mut menu = window.within("popup-menu");
            if !menu.find_by_label(settings).visible() {
                let item = menu.find_by_label(open);
                menu.scroll(
                    item.path().last().unwrap().clone(),
                    gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., -3.)),
                    cx,
                );
            }
        });
        self.click_menu_item(cx, settings);
    }

    pub(super) fn change_language(&self, cx: &mut TestAppContext, language: &'static str) {
        self.open_settings(cx);
        self.click(cx, language);
        self.press(cx, "escape");
    }
}

#[gpui_kit::test]
fn language_is_only_shown_in_settings_and_updates_while_open(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.update(cx, |window, _| {
        assert!(window.try_find("ui-language").is_none());
        assert!(window.try_find_by_label("简体中文").is_none());
    });
    h.menu(cx, "file-menu", "设置…");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("简体中文").checked(), Some(true));
        assert_eq!(window.find_by_label("English").checked(), Some(false));
    });
    h.click(cx, "English");
    assert_eq!(h.title(cx), "Untitled");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("English").checked(), Some(true));
        assert_eq!(window.find_by_label("简体中文").checked(), Some(false));
        assert!(window.find_by_label("Show Indent Guides").visible());
    });
    h.press(cx, "x");
    assert_eq!(h.value(cx), "");
    h.update(cx, |window, cx| window.within("dialog").click("close", cx));
    h.press(cx, "a");
    assert_eq!(h.value(cx), "a");
    h.change_language(cx, "简体中文");
    assert_eq!(h.title(cx), "未命名 *");
}

#[gpui_kit::test]
fn settings_and_edit_menu_share_editor_preferences(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("test.cpp", ""));
    h.menu(cx, "edit-menu", "显示缩进参考线");
    h.menu(cx, "file-menu", "设置…");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("显示缩进参考线").checked(),
            Some(false)
        );
        assert_eq!(
            window.find_by_label("自动补全括号和引号").checked(),
            Some(true)
        );
    });
    h.click(cx, "settings-auto-close");
    h.click(cx, "settings-indent-guides");
    h.press(cx, "escape");
    h.press(cx, "[");
    assert_eq!(h.value(cx), "[");
    h.click(cx, "edit-menu");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let menu = window.within("popup-menu");
        assert_eq!(menu.find_by_label("显示缩进参考线").checked(), Some(true));
        assert_eq!(
            menu.find_by_label("自动补全括号和引号").checked(),
            Some(false)
        );
    });
}

#[gpui_kit::test]
fn preference_error_keeps_focus_in_settings_until_dismissed(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.menu(cx, "file-menu", "设置…");
    h.click(cx, "English");
    // The test build never writes user preferences. Exercise the actual failure prompt.
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| {
            editor.show_error(editor.ui.preference_failed(), "Access denied", window, cx);
        });
    });
    answer(cx, "OK");
    h.press(cx, "x");
    assert_eq!(h.title(cx), "Untitled");
    assert_eq!(h.value(cx), "");
    h.press(cx, "escape");
    h.press(cx, "y");
    assert_eq!(h.value(cx), "y");
}

#[gpui_kit::test]
fn closing_window_from_settings_still_protects_the_draft(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    h.menu(cx, "file-menu", "设置…");
    h.click(cx, "English");
    h.request_close(cx);
    assert!(cx.pending_prompt().unwrap().0.contains("Save changes to"));
    answer(cx, "Cancel");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(!window.has_active_dialog(cx));
        assert!(window.try_find("English").is_none());
    });
    h.press(cx, "b");
    assert_eq!(h.value(cx), "ab");
}

#[gpui_kit::test]
fn dropping_a_file_on_settings_cannot_replace_the_document(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.txt");
    fs::write(&path, "other").unwrap();
    let h = Harness::new(cx, Document::default());
    h.menu(cx, "file-menu", "设置…");
    drop_files(&h, vec![path.clone()], cx);
    h.press(cx, "x");
    assert_eq!(h.value(cx), "");
    h.press(cx, "escape");
    drop_files(&h, vec![path], cx);
    assert_eq!(h.value(cx), "other");
}

#[gpui_kit::test]
fn settings_support_arrow_keys_and_space_without_editing_text(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.open_settings(cx);
    h.click(cx, "English");
    h.press(cx, "left");
    assert_eq!(h.title(cx), "未命名");
    h.press(cx, "right");
    assert_eq!(h.title(cx), "Untitled");
    h.press(cx, "tab");
    h.press(cx, "space");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("settings-auto-close").checked(), Some(false));
        assert_eq!(window.find("settings-indent-guides").checked(), Some(true));
    });
    h.press(cx, "escape");
    h.press(cx, "a");
    assert_eq!(h.value(cx), "a");
}
