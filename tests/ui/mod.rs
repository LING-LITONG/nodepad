//! GPUI window tests compiled as a child of the editor so its internals stay private.
use super::*;
use gpui_kit::{AnyWindowHandle, App, Focusable, TestAppContext, base::Root, test::TestWindowExt};
use std::fs;

mod appearance;
mod buttons;
mod chrome;
mod close;
mod encoding;
mod external;
mod files;
mod focus;
mod folds;
mod input;
mod large_files;
mod layout;
mod lines;
mod locale;
mod menus;
mod multi;
mod navigation;
mod pairs;
mod prompts;
mod save;
mod search;
mod syntax;
mod tabs;
mod themes;

struct Harness {
    window: AnyWindowHandle,
    editor: Entity<Editor>,
}

impl Harness {
    fn new(cx: &mut TestAppContext, doc: Document) -> Self {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
        });
        let mut editor = None;
        let handle = cx.add_window(|window, cx| {
            let entity = cx.new(|cx| Editor::start(Ok(doc), UiLanguage::Chinese, window, cx));
            editor = Some(entity.clone());
            Root::new(entity, window, cx)
        });
        let harness = Self {
            window: handle.into(),
            editor: editor.unwrap(),
        };
        harness.update(cx, |window, cx| window.render_frame(cx));
        harness
    }

    fn update(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| f(window, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.update(cx, |window, cx| window.press(key, cx));
    }

    fn click(&self, cx: &mut TestAppContext, id: &'static str) {
        self.update(cx, |window, cx| window.click(id, cx));
    }

    fn menu(&self, cx: &mut TestAppContext, button: &'static str, label: &str) {
        self.click(cx, button);
        self.click_menu_item(cx, label);
    }

    fn click_menu_item(&self, cx: &mut TestAppContext, label: &str) {
        self.update(cx, |window, cx| {
            window.render_frame(cx);
            let mut popup = window.within("popup-menu");
            let item = popup.find_by_label(label);
            assert!(
                item.visible(),
                "menu item {label:?} is outside the viewport"
            );
            popup.click(item.path().last().unwrap().clone(), cx);
        });
    }

    fn type_text(&self, cx: &mut TestAppContext, value: &str) {
        self.update(cx, |window, cx| window.input(value, cx));
    }

    fn title(&self, cx: &TestAppContext) -> String {
        self.editor.read_with(cx, |e, _| e.label())
    }

    fn value(&self, cx: &TestAppContext) -> String {
        self.editor
            .read_with(cx, |e, cx| e.current().text.read(cx).text().to_string())
    }

    fn request_close(&self, cx: &mut TestAppContext) {
        self.update(cx, |window, cx| {
            if self
                .editor
                .update(cx, |editor, cx| editor.should_close(window, cx))
            {
                window.remove_window();
            }
        });
    }

    fn choose_file(&self, cx: &mut TestAppContext, path: Option<&Path>) {
        self.press(cx, "ctrl-o");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && options.multiple);
            path.map(|path| vec![path.to_owned()])
        });
        cx.run_until_parked();
    }
}

fn with_editor(
    cx: &mut TestAppContext,
    doc: Document,
    check: impl FnOnce(&mut Window, &mut App, &Entity<EditorState>),
) {
    let h = Harness::new(cx, doc);
    h.update(cx, |window, cx| {
        let input = h.editor.read(cx).current().text.clone();
        check(window, cx, &input);
    });
}

fn source(file: &str, code: &str) -> Document {
    Document {
        path: Some(file.into()),
        text: code.into(),
        ..Document::default()
    }
}

fn answer(cx: &mut TestAppContext, label: &str) {
    cx.simulate_prompt_answer(label);
    cx.run_until_parked();
}

fn drop_files(h: &Harness, paths: Vec<PathBuf>, cx: &mut TestAppContext) {
    use gpui_kit::{ExternalPaths, FileDropEvent, PlatformInput, point};
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let position = point(px(130.), px(88.));
        let paths = ExternalPaths(paths.into());
        window.dispatch_event(
            PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(
            PlatformInput::FileDrop(FileDropEvent::Submit { position }),
            cx,
        );
    });
}
