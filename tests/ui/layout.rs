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
