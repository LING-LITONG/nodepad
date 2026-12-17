use super::*;

impl Harness {
    pub(super) fn toolbar_mode(&self, cx: &mut TestAppContext, index: usize) {
        self.click(cx, "view-menu");
        for key in ["down", "right"] {
            self.press(cx, key);
        }
        for _ in 0..index {
            self.press(cx, "down");
        }
        self.press(cx, "enter");
    }
}

#[gpui_kit::test]
fn toolbar_modes_reuse_actions_without_losing_edits(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("app.js", "const x = 1;"));
    h.resize(cx, 1024., 640.);
    h.type_text(cx, "ab");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let save = window.find("save").bounds();
        assert!(save.bottom() <= px(32.), "{save:?}");
        assert!(window.try_find("full-toolbar").is_none());
        for id in ["tool-open", "tool-undo", "tool-redo", "tool-find"] {
            assert!(window.find(id).visible());
        }
    });
    h.click(cx, "tool-undo");
    assert_eq!(h.value(cx), "const x = 1;");
    h.click(cx, "tool-redo");
    h.toolbar_mode(cx, 0);
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let bar = window.find("full-toolbar").bounds();
        assert_eq!(bar.size.height, px(32.));
        assert!(bar.contains(&window.find("save").bounds().center()));
    });
    h.click(cx, "tool-comment");
    assert_eq!(h.value(cx), "// abconst x = 1;");
    h.click(cx, "tool-undo");
    h.toolbar_mode(cx, 2);
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("full-toolbar").is_none());
        assert!(window.try_find("save").is_none());
    });
    h.toolbar_mode(cx, 1);
    h.click(cx, "tool-find");
    h.type_text(cx, "const");
    assert_eq!(h.match_count(cx), "1/1");
    h.press(cx, "escape");
    assert_eq!(h.value(cx), "abconst x = 1;");
}

#[gpui_kit::test]
fn view_menu_and_focus_restore_independent_visibility(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.menu(cx, "view-menu", "显示标签栏");
    h.press(cx, "f11");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        for id in ["new-tab", "location", "save"] {
            assert!(window.try_find(id).is_none(), "{id}");
        }
    });
    h.press(cx, "f11");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("new-tab").is_none());
        assert!(window.find("location").visible());
    });
    h.menu(cx, "view-menu", "显示标签栏");
    h.click(cx, "new-tab");
    h.menu(cx, "view-menu", "显示文件树");
    h.click(cx, "tree-file-0");
    assert_eq!(h.title(cx), "未命名");
    h.menu(cx, "view-menu", "显示行号");
    h.press(cx, "ctrl-n");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            h.editor
                .read(cx)
                .current()
                .text
                .read(cx)
                .line_number_width(),
            px(0.)
        );
    });
}

#[gpui_kit::test]
fn format_menu_marks_dirty_until_saved_or_reverted(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("format.js");
    fs::write(&path, "abc\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 1050., 620.);
    h.menu(cx, "encoding-menu", "UTF-8 BOM");
    assert_eq!(h.title(cx), "format.js *");
    assert_eq!(fs::read(&path).unwrap(), b"abc\r\n");
    h.click(cx, "save");
    assert_eq!(fs::read(&path).unwrap(), "\u{feff}abc\r\n".as_bytes());
    assert_eq!(h.title(cx), "format.js");
    h.menu(cx, "encoding-menu", "UTF-8");
    h.menu(cx, "encoding-menu", "UTF-8 BOM");
    assert_eq!(h.title(cx), "format.js");
}

#[gpui_kit::test]
fn find_floats_above_code_and_does_not_move_the_first_line(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.js", "const x = 1;"));
    h.resize(cx, 980., 600.);
    let top = |cx: &TestAppContext| {
        h.editor.read_with(cx, |e, cx| {
            e.current().text.read(cx).text_bounds().unwrap().top()
        })
    };
    let before = top(cx);
    h.menu(cx, "search-menu", "查找");
    h.type_text(cx, "const");
    assert_eq!(h.match_count(cx), "1/1");
    assert_eq!(top(cx), before);
    for width in [980., 360.] {
        h.resize(cx, width, 320.);
        h.update(cx, |window, cx| {
            window.render_frame(cx);
            let panel = window.find("search-panel").bounds();
            assert!(
                panel.left() >= px(0.)
                    && panel.size.width <= px(440.)
                    && panel.right() <= px(width)
                    && panel.right() > px(width - 25.),
                "{panel:?}"
            );
            for id in ["next", "prev", "close", "replace-mode"] {
                let b = window.within("search-panel").find(id).bounds();
                assert!(panel.contains(&b.center()), "{id} {b:?}");
            }
        });
    }
}

#[gpui_kit::test]
fn layout_commands_stay_inside_title_and_status_bars(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("long.js", "const foo = 123;"));
    for locale in ["简体中文", "English"] {
        h.change_language(cx, locale);
        for width in [
            360., 424., 425., 517., 518., 628., 729., 730., 786., 840., 904., 961., 962., 1024.,
        ] {
            h.resize(cx, width, 328.);
            h.update(cx, |window, cx| {
                window.render_frame(cx);
                let mut right = px(0.);
                for id in [
                    "file-menu",
                    "edit-menu",
                    "search-menu",
                    "view-menu",
                    "encoding-menu",
                    "syntax-menu",
                    "tools-menu",
                    "settings-menu",
                    "help-menu",
                    "more-menu",
                    "tool-open",
                    "save",
                    "tool-undo",
                    "tool-redo",
                    "tool-find",
                    "appearance",
                    "window-controls",
                ] {
                    if let Some(button) = window.try_find(id) {
                        let b = button.bounds();
                        assert!(
                            b.left() >= right && b.right() <= px(width) && b.bottom() <= px(33.),
                            "{locale} {width} {id} {b:?} after {right:?}"
                        );
                        right = b.right();
                    }
                }
                for id in [
                    "file-menu",
                    "view-menu",
                    "save",
                    "appearance",
                    "language",
                    "location",
                    "new-tab",
                ] {
                    assert!(window.find(id).visible(), "{locale} {width} {id}");
                }
                let status = window.find("status-bar").bounds();
                assert_eq!(status.size.height, px(24.));
                let mut right = px(0.);
                for id in [
                    "language",
                    "location",
                    "indent-status",
                    "encoding-status",
                    "zoom-status",
                ] {
                    if let Some(item) = window.try_find(id) {
                        let b = item.bounds();
                        assert!(
                            b.right() <= px(width)
                                && b.left() >= right
                                && status.contains(&b.center()),
                            "{locale} {width} {id} {b:?}"
                        );
                        right = b.right();
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn custom_buttons_and_overflow_tabs_leave_new_document_reachable(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.resize(cx, 1024., 680.);
    h.click(cx, "view-menu");
    for key in ["up", "right", "down", "enter"] {
        h.press(cx, key);
    }
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("tool-open").is_none());
        assert!(window.find("save").visible());
    });
    h.click(cx, "view-menu");
    for key in ["up", "right", "enter"] {
        h.press(cx, key);
    }
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.find("tool-open").visible());
    });
    h.resize(cx, 360., 220.);
    for _ in 0..7 {
        h.press(cx, "ctrl-n");
    }
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let plus = window.find("new-tab");
        assert!(
            plus.visible() && plus.bounds().right() <= window.find("list-tabs").bounds().left()
        );
    });
    h.click(cx, "new-tab");
    assert_eq!(h.title(cx), "未命名 9");
}

#[gpui_kit::test]
fn readonly_encoding_choices_cannot_dirty_or_convert_mixed_endings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.txt");
    fs::write(&path, b"one\r\ntwo\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 1024., 620.);
    h.click(cx, "encoding-menu");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let menu = window.within("popup-menu");
        for label in ["UTF-8", "UTF-8 BOM"] {
            assert_eq!(menu.find_by_label(label).disabled(), Some(true));
        }
    });
    h.press(cx, "escape");
    assert!(!h.editor.read_with(cx, |e, cx| e.is_dirty(cx)));
    assert_eq!(fs::read(&path).unwrap(), b"one\r\ntwo\n");
}

#[gpui_kit::test]
fn title_and_window_buttons_fit_without_embedded_tools(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    for locale in ["简体中文", "English"] {
        h.change_language(cx, locale);
        for mode in [0, 2] {
            h.toolbar_mode(cx, mode);
            for width in [360., 425., 627., 628., 746., 787., 788., 840., 1024.] {
                h.resize(cx, width, 460.);
                h.update(cx, |window, cx| {
                    window.render_frame(cx);
                    let appearance = window.find("appearance").bounds();
                    let limit = window
                        .try_find("window-controls")
                        .map(|b| b.bounds().left())
                        .unwrap_or(px(width));
                    let menus = window
                        .try_find("help-menu")
                        .unwrap_or_else(|| window.find("more-menu"))
                        .bounds();
                    assert!(
                        menus.right() <= appearance.left() && appearance.right() <= limit,
                        "{locale} {width} {mode} {menus:?} {appearance:?} vs {limit:?}"
                    );
                    if mode == 0 {
                        let bar = window.find("full-toolbar").bounds();
                        assert!(bar.contains(&window.find("save-as").bounds().center()));
                    } else {
                        assert!(window.try_find("full-toolbar").is_none());
                    }
                });
            }
        }
    }
}

#[gpui_kit::test]
fn search_first_line_match_is_unobscured_in_small_windows(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("tiny.txt", "abc needle"));
    h.resize(cx, 360., 220.);
    h.press(cx, "ctrl-f");
    h.type_text(cx, "needle");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let panel = window.find("search-panel").bounds();
        let state = h.editor.read(cx).current().text.read(cx);
        let hit = state.range_to_bounds(&(4..10)).unwrap();
        assert!(!panel.intersects(&hit), "{panel:?} over {hit:?}");
    });
}

#[gpui_kit::test]
fn open_tree_can_collapse_a_folder_and_switch_between_same_named_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("a/view.js");
    let second = dir.path().join("b/view.js");
    for (path, text) in [(&first, "one"), (&second, "two")] {
        fs::create_dir(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let h = Harness::new(cx, crate::document::load(&first).unwrap());
    h.press(cx, "x");
    h.choose_file(cx, Some(&second));
    h.click(cx, "tree-toggle");
    h.update(cx, |window, cx| window.click(("folder", 0usize), cx));
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("tree-file-0").is_none());
        assert!(window.find("tree-file-1").visible());
        window.click(("folder", 0usize), cx);
    });
    h.click(cx, "tree-file-0");
    assert_eq!(h.value(cx), "xone");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "one");
    h.click(cx, "tree-file-1");
    h.click(cx, "close-tree");
    assert_eq!(h.value(cx), "two");
}
