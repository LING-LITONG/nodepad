#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod document;
mod editor;

use document::Document;
use gpui_kit::{
    AppContext, Bounds, WindowBounds, WindowOptions,
    assets::Assets,
    component::{Theme, TitleBar},
    px, size,
};
use std::path::{Path, PathBuf};

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let initial = open(path.as_deref());
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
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
            Theme::sync_system_appearance(Some(window), cx);
            window
                .observe_window_appearance(|window, cx| {
                    Theme::sync_system_appearance(Some(window), cx);
                })
                .detach();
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

fn open(path: Option<&Path>) -> Result<(String, Document), String> {
    let Some(path) = path else {
        return Ok(("未命名".into(), Document::default()));
    };
    let document = document::load(path).map_err(|err| {
        let reason = match err.kind() {
            std::io::ErrorKind::InvalidData => {
                "暂不支持该文件的编码，请使用 UTF-8 文本。".to_owned()
            }
            std::io::ErrorKind::NotFound => "文件不存在。".to_owned(),
            _ => err.to_string(),
        };
        format!("{}\n{reason}", path.display())
    })?;
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    Ok((name.into_owned(), document))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_untitled_without_a_path() {
        let (name, document) = open(None).unwrap();
        assert_eq!(name, "未命名");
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
        let (name, document) = open(Some(&path)).unwrap();
        assert_eq!(name, "周五 待办.txt");
        assert_eq!(document.text, "给花浇水");
    }
}
