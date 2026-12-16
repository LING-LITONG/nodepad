#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod document;
mod editor;
mod language;

use document::Document;
use gpui_kit::{
    App, AppContext, AssetSource, Bounds, Window, WindowBounds, WindowOptions,
    assets::{Assets, icon_assets},
    component::{Theme, TitleBar},
    font, px, size,
};
use std::path::{Path, PathBuf};

icon_assets!(EditorIcons, [FileCode, Save, SavePen, Lock, X]);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match EditorIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        let mut files = Assets.list(path)?;
        files.extend(EditorIcons.list(path)?);
        Ok(files)
    }
}

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let initial = open(path.as_deref());
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            editor::init(cx);
            gpui_kit::component::set_locale("zh-CN");
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(840.), px(560.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(360.), px(220.))),
                ..TitleBar::window_options()
            };
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                sync_appearance(window, cx);
                window.observe_window_appearance(sync_appearance).detach();
                cx.new(|cx| editor::Page::new(initial, window, cx))
            });
            cx.spawn(async move |cx| match opening.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    report_window_error(&format!("无法打开 Nodepad 窗口。\n\n{error:#}"));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

fn sync_appearance(window: &mut Window, cx: &mut App) {
    Theme::sync_system_appearance(Some(window), cx);
    // GPUI Kit falls back to the proportional UI font when none of its
    // platform-specific code fonts are installed (e.g. a minimal Wine setup).
    if Theme::global(cx).mono_font_family.as_ref() == ".SystemUIFont" {
        let fonts = cx.text_system();
        let missing = fonts.resolve_font(&font("nodepad-missing-font"));
        if let Some(family) = [
            "WenQuanYi Zen Hei Mono",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Noto Sans Mono",
        ]
        .into_iter()
        .find(|name| fonts.resolve_font(&font(*name)) != missing)
        {
            Theme::update(cx, |theme| theme.mono_font_family = family.into());
        }
    }
}

fn report_window_error(message: &str) {
    eprintln!("{message}");
    // The Windows release has no console, and GPUI has no window to show the error in.
    #[cfg(windows)]
    {
        use windows::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
            core::{HSTRING, w},
        };
        // SAFETY: No parent window is required. Both strings live through this synchronous call.
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(message),
                w!("Nodepad"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn open(path: Option<&Path>) -> Result<Document, String> {
    let Some(path) = path else {
        return Ok(Document::default());
    };
    document::load(path).map_err(|err| {
        let reason = match err.kind() {
            std::io::ErrorKind::InvalidData => {
                "暂不支持该文件的编码，请使用 UTF-8 文本。".to_owned()
            }
            std::io::ErrorKind::NotFound => "文件不存在。".to_owned(),
            _ => err.to_string(),
        };
        format!("{}\n{reason}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_untitled_without_a_path() {
        let document = open(None).unwrap();
        assert!(document.path.is_none());
        assert_eq!(document.text, "");
        assert!(!document.format.read_only());
    }

    #[test]
    fn opens_the_requested_path_or_reports_why_it_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("周五 待办.txt");
        let missing = open(Some(&path)).unwrap_err();
        assert!(missing.contains("周五 待办.txt"));

        std::fs::write(&path, [0xff]).unwrap();
        let invalid = open(Some(&path)).unwrap_err();
        assert!(invalid.contains("UTF-8"));
        assert!(invalid.contains("周五 待办.txt"));

        std::fs::write(&path, "给花浇水").unwrap();
        let document = open(Some(&path)).unwrap();
        assert_eq!(document.path.as_ref(), Some(&path));
        assert_eq!(document.text, "给花浇水");
    }
}

#[test]
fn window_icons_are_available_offline() {
    use gpui_kit::{AssetSource, assets::IconName::*};
    for icon in [
        FileText,
        FileCode,
        Save,
        SavePen,
        Lock,
        X,
        Check,
        ChevronDown,
    ] {
        assert!(
            AppAssets.load(&icon.path()).ok().flatten().is_some(),
            "{icon:?}"
        );
    }
}
