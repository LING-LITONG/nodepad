use super::*;

#[gpui_kit::test]
fn comment_toggles_follow_syntax_and_skip_blank_lines(cx: &mut TestAppContext) {
    for (file, commented) in [
        ("test.h", "  // 甲\n\n\t// x\n"),
        ("test.cpp", "  // 甲\n\n\t// x\n"),
        ("test.py", "  # 甲\n\n\t# x\n"),
        ("test.yaml", "  # 甲\n\n\t# x\n"),
        ("test.sql", "  -- 甲\n\n\t-- x\n"),
        ("test.ini", "  ; 甲\n\n\t; x\n"),
    ] {
        let original = "  甲\n\n\tx\n";
        let h = Harness::new(cx, source(file, original));
        h.press(cx, "ctrl-a");
        h.press(cx, "ctrl-/");
        assert_eq!(h.value(cx), commented, "{file}");
        h.press(cx, "ctrl-/");
        assert_eq!(h.value(cx), original);
        assert_eq!(h.title(cx), file);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), commented);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), original);
    }
}

#[gpui_kit::test]
fn line_edits_keep_reversed_selection_and_exclude_next_line(cx: &mut TestAppContext) {
    for (action, expected, selected) in [
        ("ctrl-/", "// a\n// b\nc", "// a\n// b\n"),
        ("tab", "    a\n    b\nc", "    a\n    b\n"),
        ("alt-down", "c\na\nb", "a\nb"),
        ("ctrl-shift-d", "a\nb\na\nb\nc", "a\nb\n"),
        ("ctrl-shift-k", "c", ""),
    ] {
        with_editor(cx, source("file.c", "a\nb\nc"), |window, cx, text| {
            text.update(cx, |state, cx| {
                state.set_selected_range_with_direction(0..4, true, cx)
            });
            window.press(action, cx);
            let state = text.read(cx);
            assert_eq!(state.value().as_ref(), expected, "{action}");
            assert_eq!(state.selected_text().to_string(), selected, "{action}");
            assert_eq!(state.is_selection_reversed(), !selected.is_empty());
            window.press("ctrl-z", cx);
            assert_eq!(text.read(cx).value().as_ref(), "a\nb\nc");
            assert_eq!(text.read(cx).selections(), vec![(0..4, true)], "{action}");
        });
    }
}

#[gpui_kit::test]
fn indent_respects_tab_style_and_syntax_width(cx: &mut TestAppContext) {
    for (file, original, indented) in [
        ("a.py", "\tx\n\t\ty", "\t\tx\n\t\t\ty"),
        ("a.json", "{\n  }", "  {\n    }"),
        ("a.cpp", "x\n  y\n", "    x\n      y\n"),
    ] {
        let h = Harness::new(cx, source(file, original));
        h.press(cx, "ctrl-a");
        h.press(cx, "tab");
        assert_eq!(h.value(cx), indented);
        h.press(cx, "shift-tab");
        assert_eq!(h.value(cx), original);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), indented);
    }
}

#[gpui_kit::test]
fn move_preserves_unicode_caret_final_newline_and_undo(cx: &mut TestAppContext) {
    for end in ["", "\n"] {
        let original = format!("开头\n🐱中a{end}");
        let h = Harness::new(cx, source("a.c", &original));
        h.press(cx, "down");
        h.press(cx, "home");
        h.press(cx, "right");
        h.press(cx, "alt-up");
        assert_eq!(h.value(cx), format!("🐱中a\n开头{end}"));
        h.press(cx, "alt-up");
        h.press(cx, "x");
        assert_eq!(h.value(cx), format!("🐱x中a\n开头{end}"));
        h.press(cx, "ctrl-z");
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), original);
        h.press(cx, "alt-down");
        assert_eq!(h.title(cx), "a.c");
    }
}

#[gpui_kit::test]
fn duplicate_and_delete_target_current_line_including_last(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.txt", "1\n中文"));
    h.press(cx, "ctrl-end");
    h.press(cx, "ctrl-shift-d");
    assert_eq!(h.value(cx), "1\n中文\n中文");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "1\n中文\n中文x");
    for expected in ["1\n中文", "1", ""] {
        h.press(cx, "ctrl-shift-k");
        assert_eq!(h.value(cx), expected);
    }
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "1");
}

#[gpui_kit::test]
fn line_actions_do_not_change_readonly_or_background_text(cx: &mut TestAppContext) {
    let mut doc = source("readonly.py", "a\nb\nc");
    doc.format.endings = Endings::Mixed;
    let h = Harness::new(cx, doc);
    let keys = [
        "ctrl-/",
        "alt-down",
        "alt-up",
        "ctrl-shift-d",
        "ctrl-shift-k",
        "tab",
        "shift-tab",
    ];
    h.press(cx, "ctrl-a");
    for key in keys {
        h.press(cx, key);
        assert_eq!(h.value(cx), "a\nb\nc", "{key}");
    }
    let h = Harness::new(cx, source("a.cpp", "a\nb\nc"));
    for panel in ["ctrl-g", "ctrl-f", "ctrl-h"] {
        h.press(cx, panel);
        for key in &keys[..5] {
            h.press(cx, key);
            assert_eq!(h.value(cx), "a\nb\nc", "{panel} {key}");
        }
        h.press(cx, "escape");
    }
}

#[gpui_kit::test]
fn line_comment_uses_manual_syntax_and_leaves_json_alone(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("data.json", "{}"));
    h.press(cx, "ctrl-/");
    assert_eq!(h.title(cx), "data.json");
    h.update(cx, |window, cx| {
        h.editor.update(cx, |e, cx| {
            e.set_language(Language::detect(Some(Path::new("test.py"))), window, cx)
        });
    });
    h.press(cx, "ctrl-/");
    assert_eq!(h.value(cx), "# {}");
}

#[gpui_kit::test]
fn indent_leaves_next_row_untouched_at_column_zero(cx: &mut TestAppContext) {
    with_editor(cx, source("a.cpp", "a\nb\nc"), |window, cx, text| {
        text.update(cx, |s, cx| s.set_selected_range(0..4, cx));
        window.press("tab", cx);
        assert_eq!(text.read(cx).value().as_ref(), "    a\n    b\nc");
        window.press("shift-tab", cx);
        assert_eq!(text.read(cx).value().as_ref(), "a\nb\nc");
    });
}

#[gpui_kit::test]
fn comments_are_reversible_with_unicode_whitespace_and_mixed_markers(cx: &mut TestAppContext) {
    for (before, after) in [
        ("　//甲", "// 　//甲"),
        ("  //甲\n  // 乙", "  甲\n  乙"),
        ("  //甲\n  乙", "  // //甲\n  // 乙"),
        ("   \n  甲", "   \n  // 甲"),
    ] {
        let h = Harness::new(cx, source("test.cpp", before));
        h.press(cx, "ctrl-a");
        h.press(cx, "ctrl-/");
        assert_eq!(h.value(cx), after);
        h.press(cx, "ctrl-z");
        assert_eq!(h.value(cx), before);
    }
}

#[gpui_kit::test]
fn menu_command_edits_selected_code_then_returns_focus(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("test.py", "a\nb"));
    h.press(cx, "ctrl-a");
    h.update(cx, |window, cx| window.click("edit-menu", cx));
    h.press(cx, "down");
    h.press(cx, "enter");
    assert_eq!(h.value(cx), "# a\n# b");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "a\nb");
}

#[gpui_kit::test]
fn moving_a_line_keeps_bom_crlf_and_other_tabs_untouched(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("文件.cpp");
    fs::write(&path, "\u{feff}一\r\n二\r\n三\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "alt-down");
    h.press(cx, "ctrl-n");
    h.press(cx, "x");
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-s");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}二\r\n一\r\n三\r\n"
    );
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "x");
}

#[gpui_kit::test]
fn shortcuts_do_not_commit_ime_preedit_or_remove_secondary_carets(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler;
    with_editor(cx, source("a.py", "a\nb"), |window, cx, text| {
        text.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx)
        });
        for key in [
            "ctrl-/",
            "alt-down",
            "ctrl-shift-d",
            "ctrl-shift-k",
            "shift-tab",
            "tab",
        ] {
            window.press(key, cx);
            assert!(text.read(cx).is_composing(), "{key}");
            assert_eq!(text.read(cx).value().as_ref(), "nia\nb");
        }
        text.update(cx, |state, cx| {
            state.replace_text_in_range(None, "你", window, cx);
            state.set_selections(vec![(3..3, false), (5..5, false)], cx);
        });
        window.press("ctrl-shift-k", cx);
        assert_eq!(text.read(cx).value().as_ref(), "你a\nb");
        assert_eq!(
            text.read(cx).selections(),
            vec![(3..3, false), (5..5, false)]
        );
    });
}

#[gpui_kit::test]
fn inline_tab_still_inserts_and_delete_can_remove_a_final_empty_line(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.py", "x\n"));
    h.press(cx, "tab");
    assert_eq!(h.value(cx), "    x\n");
    h.press(cx, "ctrl-end");
    h.press(cx, "ctrl-shift-k");
    assert_eq!(h.value(cx), "    x");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "    x\n");
}

#[gpui_kit::test]
fn moved_partial_selection_does_not_consume_adjacent_unicode(cx: &mut TestAppContext) {
    with_editor(
        cx,
        source("example.c", "备注\nabc\n中x\n末"),
        |window, cx, text| {
            text.update(cx, |state, cx| state.set_selected_range(8..14, cx));
            window.press("alt-up", cx);
            assert_eq!(text.read(cx).value().as_ref(), "abc\n中x\n备注\n末");
            assert_eq!(text.read(cx).selected_text().to_string(), "bc\n中");
            window.press("ctrl-shift-d", cx);
            assert_eq!(
                text.read(cx).value().as_ref(),
                "abc\n中x\nabc\n中x\n备注\n末"
            );
            assert_eq!(text.read(cx).selected_text().to_string(), "bc\n中");
            window.press("ctrl-shift-k", cx);
            assert_eq!(text.read(cx).value().as_ref(), "abc\n中x\n备注\n末");
        },
    );
}
