use super::*;

#[gpui_kit::test]
fn builtin_theme_switch_keeps_the_buffer_and_restyles_dark_mode(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.js", "const value = 1;"));
    h.press(cx, "x");
    h.press(cx, "ctrl-,");
    h.click(cx, "theme-light");
    let paper = h.editor.read_with(cx, |_, cx| cx.theme().background);
    h.menu(cx, "scheme-menu", "石墨");
    h.editor.read_with(cx, |_, cx| {
        assert_ne!(cx.theme().background, paper);
        assert!(!cx.theme().is_dark());
    });
    h.click(cx, "theme-dark");
    h.editor
        .read_with(cx, |_, cx| assert!(cx.theme().background.l < 0.4));
    h.click(cx, "theme-light");
    h.menu(cx, "scheme-menu", "纸张");
    h.editor
        .read_with(cx, |_, cx| assert_eq!(cx.theme().background, paper));
    h.press(cx, "ctrl-,");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "const value = 1;");
}

fn with_themes(cx: &mut TestAppContext, folder: &Path) -> Harness {
    let h = Harness::new(cx, source("demo.js", "name + name"));
    h.update(cx, |_, cx| {
        h.editor.update(cx, |editor, _| {
            editor.themes.folder = Some(folder.to_owned());
        });
    });
    h.press(cx, "ctrl-d");
    h.press(cx, "ctrl-,");
    h.click(cx, "theme-light");
    h
}

fn import(h: &Harness, cx: &mut TestAppContext, choice: Option<&Path>) {
    h.click(cx, "import-theme");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        assert!(options.prompt.is_none());
        choice.map(|p| vec![p.to_owned()])
    });
    cx.run_until_parked();
}

fn export(h: &Harness, cx: &mut TestAppContext, choice: Option<&Path>) {
    h.click(cx, "export-theme");
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| choice.map(Path::to_owned));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn import_caches_both_modes_and_reload_recolors_in_place(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("themes");
    let original = dir.path().join("杏仁.json");
    let installed = folder.join("杏仁.json");
    let data = serde_json::json!({"version":1,
        "light":{"background":"#f9eedd","word_match":"#fbcda650","syntax":{"keyword":"#955035"}},
        "dark":{"background":"#252021"}});
    fs::write(&original, data.to_string()).unwrap();
    let h = with_themes(cx, &folder);
    import(&h, cx, Some(&original));
    assert!(installed.is_file());
    assert_eq!(fs::read_to_string(&original).unwrap(), data.to_string());
    h.editor.read_with(cx, |e, cx| {
        assert_eq!(e.settings.appearance.scheme.as_deref(), Some("杏仁.json"));
        assert_eq!(cx.theme().background, gpui_kit::rgb(0xf9eedd).into());
        assert_eq!(e.current().words.ranges.get_ranges(cx), vec![7..11]);
        assert_eq!(e.current().text.read(cx).selected_range(), 0..4);
    });
    fs::write(&installed, "invalid").unwrap();
    h.click(cx, "theme-dark");
    h.editor.read_with(cx, |_, cx| {
        assert_eq!(cx.theme().background, gpui_kit::rgb(0x252021).into())
    });
    h.click(cx, "theme-light");
    h.menu(cx, "scheme-menu", "重新加载主题");
    assert!(cx.pending_prompt().unwrap().1.contains("JSON"));
    answer(cx, "确定");
    h.editor.read_with(cx, |_, cx| {
        assert_eq!(cx.theme().background, gpui_kit::rgb(0xf9eedd).into())
    });
    fs::write(
        &installed,
        r##"{"version":1,"light":{"background":"#fff8f2"}}"##,
    )
    .unwrap();
    h.menu(cx, "scheme-menu", "重新加载主题");
    h.editor.read_with(cx, |_, cx| {
        assert_eq!(cx.theme().background, gpui_kit::rgb(0xfff8f2).into())
    });
    h.press(cx, "ctrl-,");
    h.press(cx, "z");
    assert_eq!(h.value(cx), "z + name");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "name + name");
}

#[gpui_kit::test]
fn export_reimports_the_active_syntax_without_overwriting_existing_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Mine.json");
    let h = with_themes(cx, &dir.path().join("themes"));
    h.menu(cx, "scheme-menu", "石墨");
    h.click(cx, "palette-dusk");
    let colors = |cx: &TestAppContext| {
        h.editor.read_with(cx, |_, cx| {
            (
                cx.theme().background,
                cx.theme().highlight_theme.style.syntax.keyword,
            )
        })
    };
    let expected = colors(cx);
    export(&h, cx, Some(&path.with_extension("")));
    let bytes = fs::read(&path).unwrap();
    h.menu(cx, "scheme-menu", "经典");
    assert_ne!(colors(cx), expected);
    export(&h, cx, Some(&path));
    assert!(cx.pending_prompt().unwrap().1.contains("已存在"));
    answer(cx, "确定");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    import(&h, cx, Some(&path));
    assert_eq!(colors(cx), expected);
    h.menu(cx, "scheme-menu", "纸张");
    h.menu(cx, "scheme-menu", "Mine.json");
    assert_eq!(colors(cx), expected);
    assert_eq!(h.title(cx), "demo.js");
}

#[gpui_kit::test]
fn cancelled_or_invalid_theme_never_replaces_the_current_choice(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("themes");
    let path = dir.path().join("bad.json");
    fs::write(&path, r##"{"version":1,"light":{"background":"#badhex"}}"##).unwrap();
    let h = with_themes(cx, &folder);
    h.menu(cx, "scheme-menu", "海湾");
    import(&h, cx, None);
    export(&h, cx, None);
    assert!(!cx.has_pending_prompt());
    import(&h, cx, Some(&path));
    assert!(cx.pending_prompt().unwrap().1.contains("JSON"));
    answer(cx, "确定");
    assert!(!folder.join("bad.json").exists());
    h.editor.read_with(cx, |e, cx| {
        assert_eq!(e.settings.appearance.scheme.as_deref(), Some("lagoon"));
        assert_eq!(e.current().text.read(cx).selected_range(), 0..4);
    });
    h.press(cx, "ctrl-,");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x + name");
}

#[gpui_kit::test]
fn refreshing_a_file_keeps_the_syntax_override_and_export_stays_importable(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("themes");
    fs::create_dir(&folder).unwrap();
    let local = folder.join("test.json");
    fs::write(&local, r##"{"version":1,"light":{"accent":"#455567"}}"##).unwrap();
    let h = with_themes(cx, &folder);
    h.menu(cx, "scheme-menu", "test.json");
    h.click(cx, "palette-dusk");
    fs::write(&local, r##"{"version":1,"light":{"accent":"#735e58"}}"##).unwrap();
    h.menu(cx, "scheme-menu", "重新加载主题");
    h.editor.read_with(cx, |e, cx| {
        assert_eq!(cx.theme().caret, gpui_kit::rgb(0x735e58).into());
        assert_eq!(
            e.settings.appearance.palette,
            crate::settings::Palette::Dusk
        );
    });
    let bad_name = dir.path().join("test.txt");
    export(&h, cx, Some(&bad_name));
    assert!(!bad_name.exists());
    assert!(cx.pending_prompt().unwrap().1.contains("JSON"));
    answer(cx, "确定");
}

#[gpui_kit::test]
fn bundled_theme_and_toolbar_changes_preserve_edits_and_saved_bytes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("main.cpp");
    let sample = include_str!("../../doc/examples/main.cpp").replace("\r\n", "\n");
    let original = format!("\u{feff}{}", sample.replace('\n', "\r\n"));
    fs::write(&path, &original).unwrap();
    let theme = dir.path().join("Lilac.json");
    fs::write(&theme, include_bytes!("../../doc/examples/Lilac.json")).unwrap();

    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.resize(cx, 1024., 640.);
    h.update(cx, |_, cx| {
        h.editor.update(cx, |e, _| {
            e.themes.folder = Some(dir.path().join("themes"));
        });
    });
    h.type_text(cx, "// 示例");
    h.toolbar_mode(cx, 0);
    h.press(cx, "ctrl-,");
    h.click(cx, "theme-light");
    import(&h, cx, Some(&theme));
    h.editor.read_with(cx, |e, cx| {
        assert_eq!(e.settings.appearance.scheme.as_deref(), Some("Lilac.json"));
        assert_eq!(cx.theme().background, gpui_kit::rgb(0xf7f6ff).into());
    });
    h.press(cx, "ctrl-,");
    assert_eq!(h.title(cx), "main.cpp *");
    assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
    h.click(cx, "save");
    assert_eq!(h.title(cx), "main.cpp");
    let edited = original.replacen('#', "// 示例#", 1);
    assert_eq!(fs::read(&path).unwrap(), edited.as_bytes());
    h.toolbar_mode(cx, 1);
    h.click(cx, "tool-undo");
    assert_eq!(h.title(cx), "main.cpp *");
    h.click(cx, "save");
    assert_eq!(h.title(cx), "main.cpp");
    assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
}
