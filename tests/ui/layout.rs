use super::*;

#[cfg(any(target_os = "linux", windows))]
#[gpui_kit::test]
fn long_names_leave_room_for_window_controls(cx: &mut TestAppContext) {
    let doc = Document {
        path: Some(format!("{}.txt", "超长文件名".repeat(40)).into()),
        ..Document::default()
    };
    let h = Harness::new(cx, doc);
    h.press(cx, "x");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let bounds = window.find("window-controls").bounds();
        assert!(bounds.right() <= window.viewport_size().width);
    });
}

#[gpui_kit::test]
fn tabs_restore_scroll_and_reveal_selected_overflow_tab(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("long.cpp", &"int a;\n".repeat(600)));
    h.press(cx, "ctrl-end");
    let offset = |cx: &TestAppContext| {
        h.editor
            .read_with(cx, |e, cx| e.current().text.read(cx).scroll_offset().y)
    };
    h.update(cx, |window, cx| window.render_frame(cx));
    let initial = offset(cx);
    assert!(initial < px(0.));
    for _ in 0..16 {
        h.press(cx, "ctrl-n");
    }
    h.update(cx, |window, cx| window.render_frame(cx));
    assert_eq!(offset(cx), px(0.));
    assert!(h.editor.read_with(cx, |e, _| e.tab_scroll.offset().x) < px(0.));
    h.press(cx, "ctrl-tab");
    h.update(cx, |window, cx| window.render_frame(cx));
    assert_eq!(offset(cx), initial);
    assert_eq!(
        h.editor.read_with(cx, |e, _| e.tab_scroll.offset().x),
        px(0.)
    );
}

#[gpui_kit::test]
fn tabs_keep_selected_item_in_view_when_window_shrinks(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    for _ in 0..12 {
        h.press(cx, "ctrl-n");
    }
    h.update(cx, |window, cx| window.render_frame(cx));
    cx.simulate_window_resize(h.window, gpui_kit::size(px(360.), px(220.)));
    cx.run_until_parked();
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let editor = h.editor.read(cx);
        let tab = window
            .find(("tab", editor.current().text.entity_id()))
            .bounds();
        let strip = editor.tab_scroll.bounds();
        assert!(
            tab.left() >= strip.left() && tab.right() <= strip.right(),
            "{tab:?} in {strip:?}"
        );
    });
}

impl Harness {
    pub(super) fn resize(&self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.simulate_window_resize(self.window, gpui_kit::size(px(width), px(height)));
        cx.run_until_parked();
        self.update(cx, |window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn status_controls_fit_without_overlap_across_widths_and_locales(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.toolbar_mode(cx, 0);
    h.type_text(cx, "中文");
    for locale in ["简体中文", "English"] {
        h.change_language(cx, locale);
        for width in [840., 550., 549., 360., 840.] {
            h.resize(cx, width, 220.);
            h.update(cx, |window, _| {
                let mut right = px(0.);
                for id in ["save", "save-as", "language", "location"] {
                    if id == "language" {
                        right = px(0.);
                    }
                    let button = window.find(id);
                    let bounds = button.bounds();
                    assert!(
                        button.visible()
                            && bounds.left() >= right
                            && bounds.right() <= window.viewport_size().width
                            && bounds.top() >= px(0.)
                            && bounds.bottom() <= window.viewport_size().height,
                        "{locale} {width} {id}: {bounds:?} after {right:?}"
                    );
                    right = bounds.right();
                }
            });
        }
    }
    assert_eq!(h.value(cx), "中文");
}

#[gpui_kit::test]
fn compact_save_icons_still_write_to_the_requested_paths(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("a.txt");
    let copy = tmp.path().join("b.txt");
    fs::write(&path, "old").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.change_language(cx, "English");
    h.toolbar_mode(cx, 0);
    h.resize(cx, 360., 220.);
    h.press(cx, "x");
    h.click(cx, "save");
    assert_eq!(fs::read(&path).unwrap(), b"xold");
    h.press(cx, "y");
    h.click(cx, "save-as");
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "b.txt");
    assert_eq!(fs::read(path).unwrap(), b"xold");
    assert_eq!(fs::read(copy).unwrap(), b"xyold");
}

#[gpui_kit::test]
fn compact_cancel_jump_returns_to_original_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("draft.txt", "abc\ndef"));
    h.resize(cx, 360., 220.);
    h.press(cx, "shift-right");
    h.click(cx, "location");
    h.press(cx, "2");
    h.click(cx, "cancel-jump");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xbc\ndef");
}

#[gpui_kit::test]
fn overflow_menu_reaches_offscreen_draft_after_resize(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.type_text(cx, "first");
    for _ in 0..10 {
        h.click(cx, "new-tab");
    }
    h.type_text(cx, "last");
    h.resize(cx, 360., 220.);
    // The list opens scrolled to the checked (last) tab. Wheel over that
    // visible row before clicking the first one, as a user would.
    let last = h.title(cx);
    h.click(cx, "list-tabs");
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let mut menu = window.within("popup-menu");
        assert!(!menu.find_by_label("未命名 *").visible());
        let selected = menu.find_by_label(&last);
        menu.scroll(
            selected.path().last().unwrap().clone(),
            gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., 20.)),
            cx,
        );
    });
    h.click_menu_item(cx, "未命名 *");
    assert_eq!(h.value(cx), "first");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "firstx");
    h.press(cx, "ctrl-shift-tab");
    assert_eq!(h.value(cx), "last");
}

#[gpui_kit::test]
fn minimum_window_can_reach_settings_and_switch_language(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.resize(cx, 360., 220.);
    h.open_settings(cx);
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        for id in [
            "简体中文",
            "English",
            "close",
            "settings-auto-close",
            "settings-indent-guides",
        ] {
            let button = window.within("dialog").find(id);
            assert!(button.visible(), "{id} {:?}", button.bounds());
        }
    });
    h.click(cx, "English");
    h.press(cx, "escape");
    h.press(cx, "x");
    assert_eq!(h.title(cx), "Untitled *");
    assert_eq!(h.value(cx), "x");
    h.change_language(cx, "简体中文");
    assert_eq!(h.title(cx), "未命名 *");
}

#[gpui_kit::test]
fn settings_choices_and_switch_rows_stay_aligned_in_both_languages(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.open_settings(cx);
    for (width, height) in [(840., 560.), (360., 560.), (360., 220.), (840., 260.)] {
        h.resize(cx, width, height);
        for language in ["English", "简体中文"] {
            h.click(cx, language);
            h.update(cx, |window, cx| {
                window.render_frame(cx);
                let dialog = window.within("dialog");
                let panel = dialog.find("surface").bounds();
                let [zh, en, pairs, guides] = [
                    "简体中文",
                    "English",
                    "settings-auto-close",
                    "settings-indent-guides",
                ]
                .map(|id| {
                    let button = dialog.find(id);
                    let b = button.bounds();
                    assert!(
                        button.visible()
                            && b.left() >= panel.left()
                            && b.right() <= panel.right()
                            && b.top() >= panel.top()
                            && b.bottom() <= panel.bottom(),
                        "{id} {b:?} in {panel:?}"
                    );
                    b
                });
                assert!(zh.right() < en.left() && zh.top() == en.top());
                assert!(
                    zh.size.width >= px(120.) && zh.size.height >= px(28.),
                    "{zh:?}"
                );
                assert!((zh.size.width - en.size.width).abs() <= px(1.));
                assert!(en.bottom() <= pairs.top() && pairs.bottom() <= guides.top());
                for row in [pairs, guides] {
                    assert!((row.left() - zh.left()).abs() <= px(1.));
                    assert!((row.right() - en.right()).abs() <= px(1.));
                }
                assert_eq!(dialog.find(language).checked(), Some(true));
                let mut track = |id: &'static str| window.within(id).find("switch-track").bounds();
                let top = track("settings-auto-close");
                let bottom = track("settings-indent-guides");
                assert_eq!(top.right(), bottom.right(), "{language} {width}×{height}");
                assert!(top.right() <= pairs.right() && bottom.right() <= guides.right());
            });
        }
    }
}
