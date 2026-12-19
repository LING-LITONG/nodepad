#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod code_font;
mod document;
mod editor;
mod i18n;
mod language;
mod recent;
mod settings;

use document::Document;
use gpui_kit::{
    AppContext, AssetSource, Bounds, WindowBounds, WindowOptions,
    assets::{Assets, icon_assets},
    component::TitleBar,
    px, size,
};
use i18n::UiLanguage;
use std::path::{Path, PathBuf};

icon_assets!(
    EditorIcons,
    [
        FileCode,
        FilePlus,
        FolderOpen,
        Save,
        SavePen,
        Lock,
        X,
        Plus,
        Braces,
        ListIndentIncrease,
        File,
        Undo2,
        Redo2,
        Scissors,
        Copy,
        Clipboard,
        Search,
        Replace,
        ListIndentDecrease,
        CopySlash,
        CaseSensitive,
        WholeWord,
        Regex,
        ReplaceAll,
        ArrowUp,
        ArrowDown,
        Pilcrow,
        TextWrap,
        Code,
        Ellipsis,
        PanelLeft,
        Palette,
        ChevronRight,
    ]
);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if path == "save.svg" {
            return Ok(Some(include_bytes!("save.svg").as_slice().into()));
        }
        if path == "nodepad.svg" {
            return Ok(Some(include_bytes!("nodepad.svg").as_slice().into()));
        }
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
    let ui = UiLanguage::load();
    let mut paths: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // Keep single-file startup errors in the editor. Multi-file startup uses
    // the same batch loader as the system picker, including partial failures.
    let initial = if paths.len() == 1 {
        open(paths.pop().as_deref())
    } else {
        open(None)
    };
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            editor::init(cx);
            #[cfg(target_os = "linux")]
            editor::prompt::install(cx);
            gpui_kit::component::set_locale(ui.code());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let mut initial_size = size(px(1040.), px(680.));
            if let Some(display) = cx.primary_display() {
                let area = display.visible_bounds().size;
                initial_size.width = initial_size.width.min(area.width * 0.94).max(px(360.));
                initial_size.height = initial_size.height.min(area.height * 0.94).max(px(220.));
            }
            let bounds = Bounds::centered(None, initial_size, cx);
            let options = window_options(bounds);
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    let mut editor = editor::Editor::start(initial, ui, window, cx);
                    if !paths.is_empty() {
                        editor.open_files(paths, window, cx);
                    }
                    editor
                })
            });
            cx.spawn(async move |cx| match opening.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    report_window_error(&format!("{}\n\n{error:#}", ui.window_failed()));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

fn window_options(bounds: Bounds<gpui_kit::Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(360.), px(220.))),
        // Wayland matches nodepad.desktop by app ID. X11 reads the pixels directly.
        #[cfg(target_os = "linux")]
        app_id: Some("nodepad".into()),
        #[cfg(target_os = "linux")]
        icon: image::load_from_memory_with_format(
            include_bytes!("../assets/nodepad.png"),
            image::ImageFormat::Png,
        )
        .ok()
        .map(|image| image.into_rgba8().into()),
        ..TitleBar::window_options()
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

#[derive(Debug)]
struct OpenError {
    path: PathBuf,
    error: std::io::Error,
}

impl OpenError {
    fn message(&self, ui: UiLanguage) -> String {
        let reason = match self.error.kind() {
            std::io::ErrorKind::InvalidData => ui.invalid_encoding().to_owned(),
            std::io::ErrorKind::NotFound => ui.not_found().to_owned(),
            _ => ui.io_error(&self.error),
        };
        format!("{}\n{reason}", self.path.display())
    }
}

fn open(path: Option<&Path>) -> Result<Document, OpenError> {
    let Some(path) = path else {
        return Ok(Document::default());
    };
    open_as(path, None)
}

fn open_as(path: &Path, encoding: Option<document::Encoding>) -> Result<Document, OpenError> {
    match encoding {
        Some(enc) => document::load_as(path, Some(enc)),
        None => document::load(path),
    }
    .map_err(|error| OpenError {
        path: path.to_owned(),
        error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_can_load_the_gpui_window_icon() {
        use windows::{
            Win32::{
                System::LibraryLoader::GetModuleHandleW,
                UI::WindowsAndMessaging::{IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW},
            },
            core::PCWSTR,
        };

        // SAFETY: Like GPUI, use the current executable and MAKEINTRESOURCEW(1).
        // Windows owns the shared icon for the lifetime of this process.
        unsafe {
            let module = GetModuleHandleW(None).unwrap();
            LoadImageW(
                Some(module.into()),
                PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            )
            .expect("GPUI should find icon group 1");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_window_has_an_offline_icon_and_desktop_id() {
        let options = window_options(Bounds::default());
        assert_eq!(options.app_id.as_deref(), Some("nodepad"));
        let icon = options.icon.expect("embedded PNG should decode");
        assert_eq!(icon.dimensions(), (128, 128));
        assert_eq!(icon.get_pixel(0, 0)[3], 0);
        assert_eq!(icon.get_pixel(64, 64)[3], 255);
    }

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
        assert!(
            missing
                .message(UiLanguage::Chinese)
                .contains("周五 待办.txt")
        );
        assert!(
            missing
                .message(UiLanguage::English)
                .ends_with("File not found.")
        );

        std::fs::write(&path, [0xff]).unwrap();
        let invalid = open(Some(&path)).unwrap_err();
        assert!(invalid.message(UiLanguage::English).contains("UTF-8"));
        assert!(
            invalid
                .message(UiLanguage::Chinese)
                .contains("周五 待办.txt")
        );

        std::fs::write(&path, "给花浇水").unwrap();
        let document = open(Some(&path)).unwrap();
        assert_eq!(document.path.as_ref(), Some(&path));
        assert_eq!(document.text, "给花浇水");
    }
}

#[test]
fn window_icons_are_available_offline() {
    use gpui_kit::{AssetSource, assets::IconName::*};
    for asset in ["nodepad.svg", "save.svg"] {
        assert!(AppAssets.load(asset).unwrap().is_some());
    }
    for icon in [
        FileText,
        FileCode,
        FilePlus,
        FolderOpen,
        Plus,
        Save,
        SavePen,
        Lock,
        X,
        Settings,
        Braces,
        ListIndentIncrease,
        File,
        Undo2,
        Redo2,
        Scissors,
        Copy,
        Clipboard,
        Search,
        Replace,
        ListIndentDecrease,
        CopySlash,
        CaseSensitive,
        WholeWord,
        Regex,
        ReplaceAll,
        ArrowUp,
        ArrowDown,
        Pilcrow,
        TextWrap,
        Code,
        Ellipsis,
        PanelLeft,
        Palette,
        ChevronRight,
        Close,
        Check,
        ChevronDown,
    ] {
        assert!(
            AppAssets.load(&icon.path()).ok().flatten().is_some(),
            "{icon:?}"
        );
    }
}
