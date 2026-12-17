use super::*;

#[gpui_kit::test]
fn clicking_location_and_go_sends_next_key_to_requested_line(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.py", "一\n二\n三"));
    h.click(cx, "location");
    h.press(cx, "2");
    h.click(cx, "go");
    assert_eq!(h.title(cx), "demo.py");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "一\nx二\n三");
}

#[gpui_kit::test]
fn invalid_jump_can_be_corrected_immediately_without_editing_text(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.txt", "foo\nbar"));
    h.click(cx, "location");
    h.press(cx, "9");
    h.click(cx, "go");
    h.press(cx, "2");
    assert_eq!(h.value(cx), "foo\nbar");
    h.click(cx, "go");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "foo\nxbar");
}

#[gpui_kit::test]
fn switching_tabs_dismisses_jump_and_keeps_each_caret(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "abc");
    h.press(cx, "left");
    h.click(cx, "new-tab");
    h.type_text(cx, "xy");
    h.click(cx, "location");
    h.press(cx, "ctrl-tab");
    h.press(cx, "1");
    assert_eq!(h.value(cx), "ab1c");
    h.press(cx, "ctrl-tab");
    h.press(cx, "2");
    assert_eq!(h.value(cx), "xy2");
}

#[gpui_kit::test]
fn language_menu_keeps_selection_and_history_in_both_directions(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "甲乙");
    h.press(cx, "shift-left");
    h.menu(cx, "ui-language", "English");
    assert_eq!(h.title(cx), "Untitled *");
    h.type_text(cx, "丙");
    assert_eq!(h.value(cx), "甲丙");
    h.menu(cx, "ui-language", "简体中文");
    assert_eq!(h.title(cx), "未命名 *");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "甲乙");
}

#[gpui_kit::test]
fn syntax_menu_controls_comment_shortcut_only_in_current_tab(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "notes");
    h.click(cx, "new-tab");
    h.type_text(cx, "pass");
    h.menu(cx, "language", "Python");
    h.press(cx, "ctrl-/");
    assert_eq!(h.value(cx), "# pass");
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-/");
    assert_eq!(h.value(cx), "notes");
}

#[gpui_kit::test]
fn cancelling_file_picker_restores_editor_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("draft.txt", "abc"));
    h.press(cx, "shift-right");
    h.menu(cx, "file-menu", "打开文件…");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    h.type_text(cx, "甲");
    assert_eq!(h.value(cx), "甲bc");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "draft.txt");
}
