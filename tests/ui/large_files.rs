use super::*;

const TWO_MIB: usize = 2 * 1024 * 1024;

fn sample() -> String {
    // Exactly 2 MiB after decoding. Repeated lines keep the fixture inexpensive.
    let line = format!("{}{}\n", "记录 ", "x".repeat(248));
    assert_eq!(line.len(), 256);
    line.repeat(TWO_MIB / line.len())
}

fn wraps(h: &Harness, cx: &mut TestAppContext) -> bool {
    h.update(cx, |window, cx| window.render_frame(cx));
    h.editor.read_with(cx, |editor, cx| {
        let text = editor.current().text.read(cx);
        text.display_map().wrap_row_count() > text.text().lines_len()
    })
}

#[gpui_kit::test]
fn large_file_opens_without_wrapping_and_view_controls_agree(cx: &mut TestAppContext) {
    let text = sample();
    let h = Harness::new(cx, source("记录.log", &text));
    h.resize(cx, 1040., 620.);
    assert!(!wraps(&h, cx));
    h.click(cx, "large-wrap");
    assert!(wraps(&h, cx));
    h.menu(cx, "view-menu", "自动换行（仅此文件）");
    assert!(!wraps(&h, cx));
    h.toolbar_mode(cx, 0);
    h.click(cx, "tool-wrap");
    assert!(wraps(&h, cx));
    h.click(cx, "appearance");
    h.click(cx, "soft-wrap");
    h.click(cx, "close-appearance");
    assert!(!wraps(&h, cx));
    assert_eq!(h.title(cx), "记录.log");
    assert_eq!(h.value(cx), text);
}

#[gpui_kit::test]
fn large_file_wrap_is_local_and_small_file_keeps_its_preference(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.log");
    fs::write(&path, sample()).unwrap();
    let h = Harness::new(cx, source("small.txt", &"word ".repeat(80)));
    assert!(wraps(&h, cx));
    h.choose_file(cx, Some(&path));
    assert!(!wraps(&h, cx));
    h.click(cx, "large-wrap");
    assert!(wraps(&h, cx));
    h.press(cx, "ctrl-tab");
    assert!(wraps(&h, cx));
    h.menu(cx, "view-menu", "自动换行");
    assert!(!wraps(&h, cx));
    h.press(cx, "ctrl-tab");
    assert!(wraps(&h, cx));
    h.click(cx, "large-wrap");
    assert!(!wraps(&h, cx));
    h.press(cx, "ctrl-tab");
    assert!(!wraps(&h, cx));
    h.menu(cx, "view-menu", "自动换行");
    h.press(cx, "ctrl-tab");
    assert!(!wraps(&h, cx));
}

#[gpui_kit::test]
fn large_file_uses_decoded_bytes_and_preserves_the_tail_on_disk(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.txt");
    let original = format!("\u{feff}{}", sample().replace('\n', "\r\n"));
    fs::write(&path, &original).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert!(!wraps(&h, cx));
    h.press(cx, "ctrl-end");
    h.type_text(cx, "末尾🐈");
    assert_eq!(h.title(cx), "data.txt *");
    h.click(cx, "large-wrap");
    assert!(wraps(&h, cx));
    h.press(cx, "ctrl-s");
    assert_eq!(h.title(cx), "data.txt");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{original}末尾🐈")
    );
    assert!(wraps(&h, cx));
    h.press(cx, "ctrl-z");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read_to_string(&path).unwrap(), original);

    // One byte under the threshold in memory, still larger than 2 MiB on disk.
    let smaller = original.strip_suffix("\r\n").unwrap();
    fs::write(&path, smaller).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert!(wraps(&h, cx));
    h.press(cx, "ctrl-end");
    h.type_text(cx, "超过分界");
    assert!(wraps(&h, cx));
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("large-wrap").is_none());
    });
}

#[gpui_kit::test]
fn large_readonly_wrap_is_reachable_at_narrow_widths(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.txt");
    let original = format!("\u{feff}{}尾行\r\n", sample());
    let bytes = original
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect::<Vec<_>>();
    fs::write(&path, &bytes).unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    for locale in ["简体中文", "English"] {
        h.resize(cx, 1040., 640.);
        h.change_language(cx, locale);
        h.press(cx, "ctrl-end");
        for width in [
            360., 460., 540., 550., 730., 799., 800., 899., 900., 1023., 1024., 1040.,
        ] {
            h.resize(cx, width, 360.);
            h.update(cx, |window, cx| {
                window.render_frame(cx);
                let status = window.find("status-bar").bounds();
                let wrap = window.find("large-wrap").bounds();
                assert!(status.contains(&wrap.center()));
                let mut right = px(0.);
                for id in [
                    "language",
                    "location",
                    "large-wrap",
                    "indent-status",
                    "encoding-status",
                    "endings-status",
                    "zoom-status",
                ] {
                    if let Some(item) = window.try_find(id) {
                        let b = item.bounds();
                        assert!(
                            b.left() >= right && b.right() <= px(width) && b.size.width > px(0.),
                            "{locale} {width} {id} {b:?} after {right:?}"
                        );
                        right = b.right();
                    }
                }
            });
        }
    }
    h.resize(cx, 360., 360.);
    assert!(!wraps(&h, cx));
    h.click(cx, "large-wrap");
    assert!(wraps(&h, cx));
    h.press(cx, "x");
    h.press(cx, "ctrl-s");
    assert_eq!(h.value(cx), format!("{}尾行\n", sample()));
    assert_eq!(fs::read(&path).unwrap(), bytes);
}
