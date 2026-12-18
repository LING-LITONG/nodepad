use super::*;

impl Harness {
    fn find_text(&self, cx: &mut TestAppContext, query: &str) {
        self.press(cx, "ctrl-f");
        self.type_text(cx, query);
    }

    fn replacement(&self, cx: &mut TestAppContext, query: &str, replacement: &str) {
        self.press(cx, "ctrl-h");
        self.type_text(cx, query);
        self.press(cx, "tab");
        self.type_text(cx, replacement);
    }

    pub(super) fn match_count(&self, cx: &TestAppContext) -> String {
        self.editor.read_with(cx, |editor, cx| {
            let search = editor.current().text.read(cx).search_session();
            assert!(search.is_active() && editor.current().find.is_some());
            search.matcher.label()
        })
    }
}

#[gpui_kit::test]
fn find_chinese_and_cycle_results_with_buttons(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "周五\n周六和周五"));
    h.find_text(cx, "周五");
    assert_eq!(h.match_count(cx), "1/2");
    h.click(cx, "next");
    assert_eq!(h.match_count(cx), "2/2");
    h.click(cx, "next");
    assert_eq!(h.match_count(cx), "1/2");
    h.click(cx, "prev");
    assert_eq!(h.match_count(cx), "2/2");
    assert_eq!(h.value(cx), "周五\n周六和周五");
    assert_eq!(h.title(cx), "note.txt");
}

#[gpui_kit::test]
fn replace_all_undo_restores_original_and_clean_state(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "甲和乙\n甲甲"));
    h.replacement(cx, "甲", "中文");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "中文和乙\n中文中文");
    assert_eq!(h.title(cx), "note.txt *");
    h.press(cx, "escape");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "甲和乙\n甲甲");
    assert_eq!(h.title(cx), "note.txt");
}

#[gpui_kit::test]
fn enter_and_shift_enter_navigate_without_inserting_newlines(cx: &mut TestAppContext) {
    let code = "let a = 1;\nlet b = 2;\nlet c = 3;";
    let h = Harness::new(cx, source("code.rs", code));
    h.find_text(cx, "let");
    h.press(cx, "shift-enter");
    assert_eq!(h.match_count(cx), "3/3");
    h.press(cx, "enter");
    assert_eq!(h.match_count(cx), "1/3");
    h.press(cx, "escape");
    assert_eq!(h.value(cx), code);
    assert_eq!(h.title(cx), "code.rs");
}

#[gpui_kit::test]
fn find_uses_selected_text_and_escape_restores_editing(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.txt", "猫和猫"));
    h.press(cx, "shift-right");
    h.press(cx, "ctrl-f");
    assert_eq!(h.match_count(cx), "1/2");
    h.press(cx, "escape");
    h.type_text(cx, "狗");
    assert_eq!(h.value(cx), "狗和猫");
}

#[gpui_kit::test]
fn closing_search_with_mouse_returns_focus_to_source(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.txt", "hello"));
    h.press(cx, "end");
    h.find_text(cx, "ll");
    h.update(cx, |window, cx| {
        window.within("search-panel").click("close", cx)
    });
    h.press(cx, "x");
    assert_eq!(h.value(cx), "hellox");
}

#[gpui_kit::test]
fn case_toggle_limits_replacements_and_preserves_other_spellings(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.rs", "Var var VAR"));
    h.replacement(cx, "var", "name");
    assert_eq!(h.match_count(cx), "1/3");
    h.click(cx, "case-insensitive");
    assert_eq!(h.match_count(cx), "1/1");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "Var name VAR");
}

#[gpui_kit::test]
fn whole_word_keeps_longer_identifiers_and_adjacent_underscores(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.py", "id id2 _id id_ (id)"));
    h.replacement(cx, "id", "key");
    h.click(cx, "whole-word");
    assert_eq!(h.match_count(cx), "1/2");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "key id2 _id id_ (key)");
}

#[gpui_kit::test]
fn search_matches_punctuation_literally(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("example.txt", "a.b a-b a*b"));
    h.replacement(cx, "a.b", "ok");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "ok a-b a*b");
}

#[gpui_kit::test]
fn missing_match_disables_navigation_and_replacement_until_query_changes(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("example.txt", "text"));
    h.press(cx, "ctrl-h");
    h.type_text(cx, "texts");
    assert_eq!(h.match_count(cx), "0/0");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        for button in ["prev", "next", "replace-one", "replace-all"] {
            assert_eq!(window.find(button).disabled(), Some(true), "{button}");
        }
    });
    h.press(cx, "backspace");
    assert_eq!(h.match_count(cx), "1/1");
    assert_eq!(h.title(cx), "example.txt");
    h.press(cx, "tab");
    h.type_text(cx, "changed");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), "changed");
}

#[gpui_kit::test]
fn clearing_search_removes_previous_matches_without_editing(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("example.txt", "test test"));
    h.find_text(cx, "test");
    assert_eq!(h.match_count(cx), "1/2");
    h.press(cx, "ctrl-a");
    h.press(cx, "backspace");
    assert_eq!(h.match_count(cx), "0/0");
    h.press(cx, "escape");
    assert_eq!(h.value(cx), "test test");
    assert_eq!(h.title(cx), "example.txt");
}

#[gpui_kit::test]
fn replace_one_targets_chosen_occurrence_after_emoji(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.txt", "猫🐈猫 猫"));
    h.replacement(cx, "猫", "小狗");
    h.click(cx, "next");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), "猫🐈小狗 猫");
    h.press(cx, "escape");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "猫🐈猫 猫");
}

#[gpui_kit::test]
fn empty_replacement_deletes_matches_only(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "[x]甲\n[x]乙\n"));
    h.press(cx, "ctrl-h");
    h.type_text(cx, "[x]");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "甲\n乙\n");
}

#[gpui_kit::test]
fn replace_all_does_not_rescan_inserted_text(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "x.x"));
    h.replacement(cx, "x", "xx");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "xx.xx");
}

#[gpui_kit::test]
fn find_panel_can_switch_to_replace_without_losing_query(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "sun sun"));
    h.find_text(cx, "sun");
    h.click(cx, "replace-mode");
    h.type_text(cx, "moon");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "moon moon");
}

#[gpui_kit::test]
fn read_only_file_allows_search_but_has_no_replace_controls(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mix.txt");
    fs::write(&path, "a\nb\r\na").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-h");
    h.type_text(cx, "a");
    assert_eq!(h.match_count(cx), "1/2");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        for button in ["replace-mode", "replace-one", "replace-all"] {
            assert!(window.try_find(button).is_none(), "{button}");
        }
    });
    assert_eq!(fs::read(&path).unwrap(), b"a\nb\r\na");
}

#[gpui_kit::test]
fn replacement_in_active_tab_keeps_background_draft_and_its_undo(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    h.type_text(cx, "x-x");
    h.replacement(cx, "x", "y");
    h.click(cx, "replace-all");
    h.press(cx, "escape");
    assert_eq!(h.value(cx), "y-y");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "x");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "y-y");
}

#[gpui_kit::test]
fn replacing_in_source_preserves_bom_and_crlf_on_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("示例.cpp");
    fs::write(&path, "\u{feff}// 周五\r\n\treturn 0; // 周五\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.replacement(cx, "周五", "周末");
    h.click(cx, "replace-all");
    h.press(cx, "escape");
    h.click(cx, "save");
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        "\u{feff}// 周末\r\n\treturn 0; // 周末\r\n"
    );
    assert_eq!(h.title(cx), "示例.cpp");
}

#[gpui_kit::test]
fn regex_group_replacement_saves_utf16_and_undo_restores_original(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("日志.txt");
    let original = "🐈 项目=20\r\n数量=3\r\n";
    let utf16 = |s: &str| {
        format!("\u{feff}{s}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    };
    fs::write(&path, utf16(original)).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.replacement(cx, r"(?P<key>\p{Han}+)=(\d+)", "$2/$key/$$");
    h.click(cx, "regex");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "🐈 20/项目/$\n3/数量/$\n");
    assert_eq!(h.title(cx), "日志.txt *");
    h.press(cx, "escape");
    h.press(cx, "ctrl-s");
    assert_eq!(
        fs::read(&path).unwrap(),
        utf16("🐈 20/项目/$\r\n3/数量/$\r\n")
    );
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), original.replace("\r\n", "\n"));
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), utf16(original));
}

#[gpui_kit::test]
fn regex_navigation_and_single_replace_respect_case_and_word(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "x12 X34 _x56 x78猫 🐱x90"));
    h.replacement(cx, r"x(\d+)", "n$1");
    h.click(cx, "regex");
    h.click(cx, "case-insensitive");
    h.click(cx, "whole-word");
    h.press(cx, "shift-enter");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), "x12 X34 _x56 x78猫 🐱n90");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "n12 X34 _x56 x78猫 🐱n90");
}

#[gpui_kit::test]
fn regex_invalid_pattern_clears_results_until_corrected(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("note.txt", "a[ a2"));
    h.find_text(cx, "a[");
    assert_eq!(h.match_count(cx), "1/1");
    h.click(cx, "regex");
    h.click(cx, "replace-mode");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.find("regex-error").visible());
        for id in ["next", "prev", "replace-one", "replace-all"] {
            assert_eq!(window.find(id).disabled(), Some(true));
        }
    });
    assert_eq!(h.title(cx), "note.txt");
    h.press(cx, "tab");
    h.press(cx, "ctrl-a");
    h.type_text(cx, r"a\d");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("regex-error").is_none());
    });
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "a[ ");
}

#[gpui_kit::test]
fn regex_zero_width_line_starts_and_multiline_matches(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("sample.txt", "标题\n中文\n😺"));
    h.replacement(cx, "^", "> ");
    h.click(cx, "regex");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "> 标题\n> 中文\n> 😺");
    h.press(cx, "escape");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "标题\n中文\n😺");
    h.press(cx, "ctrl-h");
    h.type_text(cx, r"中文\n😺");
    h.press(cx, "tab");
    h.press(cx, "ctrl-a");
    h.type_text(cx, "正文");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), "标题\n正文");
}

#[gpui_kit::test]
fn regex_toggle_returns_to_literal_and_preserves_dollar_text(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("name.txt", "a.b a-b"));
    h.replacement(cx, "a.b", "$0");
    h.click(cx, "regex");
    h.click(cx, "regex");
    assert_eq!(h.match_count(cx), "1/1");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "$0 a-b");
}

#[gpui_kit::test]
fn regex_in_narrow_readonly_file_reveals_folded_match(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.cpp");
    let original = "int f() {\n    return 123;\r\n}\n";
    fs::write(&path, original).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 360., 220.);
    h.press(cx, "ctrl-shift-[");
    h.press(cx, "ctrl-h");
    h.type_text(cx, r"\d+");
    h.click(cx, "regex");
    h.press(cx, "enter");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let state = h.editor.read(cx).current().text.read(cx);
        assert!(state.display_map().folded_ranges().is_empty());
        assert!(window.try_find("replace-mode").is_none());
        assert!(window.try_find("replace-all").is_none());
        let panel = window.find("search-panel").bounds();
        assert!(panel.contains(&window.find("regex").bounds().center()));
        let i = original.find("123").unwrap();
        assert!(!panel.intersects(&state.range_to_bounds(&(i..i + 3)).unwrap()));
    });
    assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
}

#[gpui_kit::test]
fn regex_unknown_capture_never_deletes_matches_and_recovers(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("sample.txt", "x1 x2"));
    h.replacement(cx, r"x(\d)", "$2");
    h.click(cx, "regex");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.find("regex-error").visible());
        for id in ["replace-one", "replace-all"] {
            assert_eq!(window.find(id).disabled(), Some(true));
        }
    });
    // Enabled buttons omit the disabled flag. Verify navigation itself.
    h.click(cx, "next");
    h.editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.current().text.read(cx).selected_range(), 3..5);
    });
    assert_eq!(h.title(cx), "sample.txt");
    h.press(cx, "ctrl-a");
    h.type_text(cx, "$0-${1}a-$$");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "x1-1a-$ x2-2a-$");
}

#[gpui_kit::test]
fn regex_queries_stay_in_their_tab_and_follow_body_edits(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("orig.txt", "a1 a2"));
    h.find_text(cx, r"a\d+");
    h.click(cx, "regex");
    h.press(cx, "ctrl-n");
    h.type_text(cx, "a1 a.");
    h.find_text(cx, "a.");
    assert_eq!(h.match_count(cx), "1/1");
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-end");
    h.type_text(cx, " a33");
    assert_eq!(h.value(cx), "a1 a2 a33");
    h.press(cx, "ctrl-h");
    h.press(cx, "tab");
    h.type_text(cx, "[$0]");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "[a1] [a2] [a33]");
    h.press(cx, "escape");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "a1 a2 a33");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "a1 a.");
}

#[gpui_kit::test]
fn regex_limit_prevents_partial_replacement(cx: &mut TestAppContext) {
    let original = "a".repeat(10_001);
    let h = Harness::new(cx, source("long.txt", &original));
    h.replacement(cx, "[a]", "b");
    h.click(cx, "regex");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.find("regex-error").visible());
        assert_eq!(window.find("replace-all").disabled(), Some(true));
    });
    assert_eq!(h.value(cx), original);
}

#[gpui_kit::test]
fn regex_single_empty_matches_progress_by_line_without_rescanning(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("x.txt", "a\n中\nc"));
    h.replacement(cx, "^", ">");
    h.click(cx, "regex");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), ">a\n中\nc");
    h.click(cx, "replace-one");
    assert_eq!(h.value(cx), ">a\n>中\nc");
}

#[gpui_kit::test]
fn regex_oversized_expansion_keeps_original_and_allows_retry(cx: &mut TestAppContext) {
    let original = "a".repeat(4096);
    let h = Harness::new(cx, source("sample.txt", &original));
    h.press(cx, "ctrl-h");
    h.type_text(cx, "a+");
    h.press(cx, "tab");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("$0".repeat(4098))));
    h.press(cx, "ctrl-v");
    h.click(cx, "regex");
    h.click(cx, "replace-all");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.find("regex-error").visible());
    });
    assert_eq!(h.value(cx), original);
    assert_eq!(h.title(cx), "sample.txt");
    h.press(cx, "ctrl-a");
    h.type_text(cx, "short");
    h.click(cx, "replace-all");
    assert_eq!(h.value(cx), "short");
}
