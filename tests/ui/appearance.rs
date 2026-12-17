use super::*;
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, point};

fn row_height(h: &Harness, cx: &mut TestAppContext) -> gpui_kit::Pixels {
    h.update(cx, |window, cx| window.render_frame(cx));
    h.editor.read_with(cx, |e, cx| {
        e.current().text.read(cx).row_bounds(0).unwrap().size.height
    })
}

#[gpui_kit::test]
fn zoom_changes_rendered_rows_and_resets_without_editing(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.cpp", "int x;\n"));
    let initial = row_height(&h, cx);
    h.press(cx, "ctrl-=");
    assert!(row_height(&h, cx) > initial);
    h.press(cx, "ctrl-0");
    assert_eq!(row_height(&h, cx), initial);
    h.press(cx, "ctrl--");
    assert!(row_height(&h, cx) < initial);
    h.press(cx, "ctrl-n");
    h.type_text(cx, "a");
    assert!(row_height(&h, cx) < initial);
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "a.cpp");
    assert_eq!(h.value(cx), "int x;\n");
}

#[gpui_kit::test]
fn control_wheel_zooms_over_text_but_not_over_title_bar(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.py", "print(1)\n"));
    let original = row_height(&h, cx);
    let wheel = |cx: &mut TestAppContext, y: f32, control| {
        h.update(cx, |window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(130.), px(y)),
                    delta: ScrollDelta::Lines(point(0., 3.)),
                    modifiers: Modifiers {
                        control,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                cx,
            );
        });
    };
    wheel(cx, 12., true);
    wheel(cx, 135., false);
    assert_eq!(row_height(&h, cx), original);
    wheel(cx, 135., true);
    assert!(row_height(&h, cx) > original);
}

#[gpui_kit::test]
fn appearance_panel_updates_theme_and_palette_preserving_edits(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.cpp", "int x;"));
    h.press(cx, "a");
    h.click(cx, "appearance");
    h.click(cx, "theme-dark");
    let original = h.editor.read_with(cx, |_, cx| {
        assert!(cx.theme().is_dark());
        cx.theme().highlight_theme.style.syntax.keyword
    });
    h.click(cx, "palette-lagoon");
    h.editor.read_with(cx, |_, cx| {
        assert_ne!(cx.theme().highlight_theme.style.syntax.keyword, original)
    });
    h.click(cx, "theme-light");
    h.editor
        .read_with(cx, |_, cx| assert!(!cx.theme().is_dark()));
    h.click(cx, "close-appearance");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "int x;");
    assert_eq!(h.title(cx), "demo.cpp");
}

#[gpui_kit::test]
fn light_theme_keeps_a_warm_page_across_palette_and_mode_changes(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.js", "const value = 1;"));
    h.press(cx, "ctrl-,");
    h.click(cx, "theme-light");
    let paper = h.editor.read_with(cx, |_, cx| cx.theme().background);
    for palette in ["palette-classic", "palette-lagoon", "palette-dusk"] {
        h.click(cx, "theme-dark");
        h.click(cx, palette);
        h.editor.read_with(cx, |_, cx| {
            assert!(cx.theme().background.l < 0.5);
            assert!(cx.theme().foreground.l > 0.5);
        });
        h.click(cx, "theme-light");
        h.editor.read_with(cx, |_, cx| {
            let theme = cx.theme();
            let style = &theme.highlight_theme.style;
            assert_eq!(theme.background, paper);
            assert_eq!(style.editor_background, Some(paper));
            assert_eq!(style.editor_foreground, Some(theme.foreground));
            let bar = crate::editor::chrome::surface(cx);
            assert!(bar.l < paper.l && paper.l > 0.95);
            for color in [
                paper,
                bar,
                theme.title_bar,
                style.editor_active_line.unwrap(),
                style.editor_gutter_background.unwrap(),
            ] {
                let rgb = color.to_rgb();
                assert!(rgb.r > rgb.g && rgb.g > rgb.b && rgb.r - rgb.b < 0.08);
            }
            assert_eq!(crate::editor::chrome::accent(cx), theme.caret);
            assert!(theme.foreground.l < 0.3);
        });
    }
}

#[gpui_kit::test]
fn word_wrap_changes_layout_without_inserting_newlines(cx: &mut TestAppContext) {
    let line = "word ".repeat(90);
    let h = Harness::new(cx, source("long.py", &line));
    h.click(cx, "appearance");
    let wrapped = row_height(&h, cx);
    h.click(cx, "soft-wrap");
    assert!(row_height(&h, cx) < wrapped);
    h.click(cx, "show-spaces");
    h.click(cx, "show-endings");
    h.click(cx, "close-appearance");
    assert_eq!(h.value(cx), line);
    assert_eq!(h.title(cx), "long.py");
}

#[gpui_kit::test]
fn tab_width_applies_to_json_newlines_and_existing_tabs(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.json", "{}"));
    h.press(cx, "right");
    h.press(cx, "ctrl-n");
    h.click(cx, "appearance");
    h.click(cx, "tab-8");
    h.click(cx, "close-appearance");
    h.press(cx, "ctrl-tab");
    h.press(cx, "enter");
    assert_eq!(h.value(cx), "{\n        \n}");
    h.press(cx, "ctrl-z");
    h.press(cx, "ctrl-a");
    h.press(cx, "tab");
    assert_eq!(h.value(cx), "        {}");
}

#[gpui_kit::test]
fn narrow_panel_keeps_title_controls_and_close_accessible_in_both_languages(
    cx: &mut TestAppContext,
) {
    let h = Harness::new(cx, source("test.py", "pass"));
    for locale in ["English", "简体中文"] {
        h.change_language(cx, locale);
        cx.simulate_window_resize(h.window, gpui_kit::size(px(360.), px(220.)));
        cx.run_until_parked();
        h.click(cx, "appearance");
        h.update(cx, |window, cx| {
            window.render_frame(cx);
            let last = window.find("appearance").bounds();
            let controls = window.find("window-controls").bounds();
            assert!(
                last.right() <= controls.left(),
                "{locale} {last:?} vs {controls:?}"
            );
            let panel = window.find("appearance-panel").bounds();
            let close = window.find("close-appearance");
            assert!(close.visible() && panel.contains(&close.bounds().center()));
        });
        h.click(cx, "close-appearance");
    }
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xpass");
}

#[gpui_kit::test]
fn appearance_choices_leave_bom_and_line_breaks_untouched_on_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("中文.py");
    let original = "\u{feff}\tprint('中文')  \r\n\r\npass";
    fs::write(&path, original).unwrap();
    let h = Harness::new(cx, crate::open(Some(&path)).unwrap());
    h.press(cx, "ctrl-,");
    for button in [
        "show-spaces",
        "show-endings",
        "soft-wrap",
        "tab-2",
        "theme-dark",
        "palette-dusk",
        "zoom-in",
    ] {
        h.click(cx, button);
    }
    h.press(cx, "ctrl-,");
    assert!(!h.editor.read_with(cx, |e, cx| e.is_dirty(cx)));
    h.press(cx, "ctrl-end");
    h.press(cx, "x");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), format!("{original}x").as_bytes());
}

#[gpui_kit::test]
fn zoom_limits_and_button_reset_apply_to_readonly_text(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.txt");
    fs::write(&path, "abc\r\nxyz\n").unwrap();
    let h = Harness::new(cx, crate::open(Some(&path)).unwrap());
    let initial = row_height(&h, cx);
    for _ in 0..23 {
        h.press(cx, "ctrl-=");
    }
    let max = row_height(&h, cx);
    h.press(cx, "ctrl-=");
    assert!(max > initial);
    assert_eq!(row_height(&h, cx), max);
    for _ in 0..30 {
        h.press(cx, "ctrl--");
    }
    let min = row_height(&h, cx);
    h.press(cx, "ctrl--");
    assert!(min < initial);
    assert_eq!(row_height(&h, cx), min);
    h.click(cx, "appearance");
    h.click(cx, "zoom-reset");
    assert_eq!(row_height(&h, cx), initial);
    h.click(cx, "close-appearance");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "abc\nxyz\n");
}

#[gpui_kit::test]
fn tab_override_survives_new_tabs_and_syntax_changes_until_auto(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.click(cx, "appearance");
    h.click(cx, "tab-2");
    h.click(cx, "close-appearance");
    h.press(cx, "ctrl-n");
    h.menu(cx, "language", "Python");
    h.type_text(cx, "if a:");
    h.press(cx, "enter");
    assert_eq!(h.value(cx), "if a:\n  ");
    h.press(cx, "ctrl-z");
    h.click(cx, "appearance");
    h.click(cx, "tab-auto");
    h.click(cx, "close-appearance");
    h.press(cx, "enter");
    assert_eq!(h.value(cx), "if a:\n    ");
}

#[gpui_kit::test]
fn restoring_system_and_classic_removes_palette_overrides(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("app.py", "print(1)"));
    let initial = h
        .editor
        .read_with(cx, |_, cx| cx.theme().highlight_theme.clone());
    h.press(cx, "ctrl-,");
    h.click(cx, "theme-dark");
    h.click(cx, "palette-dusk");
    h.click(cx, "theme-system");
    h.update(cx, |window, cx| {
        assert_eq!(
            cx.theme().mode,
            gpui_kit::component::ThemeMode::from(window.appearance())
        );
        assert_ne!(
            cx.theme().highlight_theme.style.syntax,
            initial.style.syntax
        );
    });
    h.click(cx, "palette-classic");
    h.update(cx, |_, cx| {
        assert_eq!(
            cx.theme().highlight_theme.style.syntax,
            initial.style.syntax
        )
    });
    h.menu(cx, "font-menu", "自动");
    h.click(cx, "close-appearance");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xprint(1)");
}
