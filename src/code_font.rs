//! Choose the text area's font independently of menus and the window title.
use gpui_kit::{App, Pixels, SharedString, component::Theme, font, px};

const SIZE: Pixels = px(crate::settings::DEFAULT_SIZE as f32);

fn aligned(name: &str, cx: &App) -> bool {
    let fonts = cx.text_system();
    let id = fonts.resolve_font(&font(name));
    id != fonts.resolve_font(&font("nodepad-missing-font"))
        && fits_code_grid(|ch| fonts.layout_width(id, SIZE, ch))
}

pub fn choices(cx: &App) -> Vec<String> {
    cx.text_system()
        .all_font_names()
        .into_iter()
        .filter(|name| !name.starts_with(['@', '.']) && aligned(name, cx))
        .collect()
}

pub fn select(selected: Option<&str>, cx: &App) -> SharedString {
    if let Some(name) = selected.filter(|name| !name.is_empty() && aligned(name, cx)) {
        return name.to_owned().into();
    }
    let preferred = std::env::current_exe()
        .ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name("nodepad-font.txt")).ok())
        .unwrap_or_default();
    let fonts = cx.text_system();
    let missing = fonts.resolve_font(&font("nodepad-missing-font"));
    // Measure actual advances, including font substitution for CJK glyphs.
    if let Some(family) = aligned_family(&preferred, |name| aligned(name, cx)) {
        return family.to_owned().into();
    }

    // Preserve the platform's code font when no dual-width font is available.
    let current = &Theme::global(cx).mono_font_family;
    if current.as_ref() == ".SystemUIFont" {
        for family in [
            "WenQuanYi Zen Hei Mono",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Noto Sans Mono",
        ] {
            if fonts.resolve_font(&font(family)) != missing {
                return family.into();
            }
        }
    }
    current.clone()
}

fn aligned_family(preferred: &str, accepts: impl Fn(&str) -> bool) -> Option<&str> {
    let defaults = [
        "Sarasa Mono SC",
        "Maple Mono CN",
        "Noto Sans Mono CJK SC",
        "WenQuanYi Zen Hei Mono",
        "NSimSun",
        "新宋体",
        "SimHei",
        "黑体",
        "SimSun",
        "宋体",
        "MingLiU",
        "Osaka-Mono",
    ];
    preferred
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .chain(defaults)
        .find(|s| accepts(s))
}

fn fits_code_grid(width: impl Fn(char) -> Pixels) -> bool {
    let cell = width('0');
    cell > px(0.)
        && "niW |123456789"
            .chars()
            .all(|ch| (width(ch) - cell).abs() < px(0.01))
        && "中文，。ｍ"
            .chars()
            .all(|ch| (width(ch) - cell * 2.).abs() < px(0.01))
}

#[test]
fn code_font_needs_single_and_double_width_cells() {
    let grid = |ch: char| if ch.is_ascii() { px(8.) } else { px(16.) };
    assert!(fits_code_grid(grid));
    for wrong in ['i', 'W', '0', '7', ' ', '中', '文', 'ｍ', '，', '。'] {
        assert!(
            !fits_code_grid(|ch| if ch == wrong { px(9.) } else { grid(ch) }),
            "{wrong}"
        );
    }
    assert!(!fits_code_grid(|_| px(0.)));
    assert!(!fits_code_grid(|ch| if ch.is_ascii() {
        px(9.6)
    } else {
        px(16.)
    }));
}

#[test]
fn configured_font_must_still_align_and_missing_fonts_fall_back() {
    let settings = "\u{feff}# preferred fonts\n Missing \r\n  Custom Mono  \r\n";
    assert_eq!(
        aligned_family(settings, |name| name == "Custom Mono"
            || name == "Sarasa Mono SC"),
        Some("Custom Mono")
    );
    assert_eq!(
        aligned_family(settings, |name| name == "NSimSun"),
        Some("NSimSun")
    );
    assert_eq!(aligned_family("", |_| false), None);
}
