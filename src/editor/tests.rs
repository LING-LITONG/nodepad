use super::*;
use gpui_kit::{AnyWindowHandle, App, Focusable, TestAppContext, base::Root, test::TestWindowExt};
use std::fs;

mod folds;
mod lines;
mod multi;
mod pairs;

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

    fn title(&self, cx: &TestAppContext) -> String {
        self.editor.read_with(cx, |e, _| e.label())
    }

    fn value(&self, cx: &TestAppContext) -> String {
        self.editor
            .read_with(cx, |e, cx| e.current().text.read(cx).text().to_string())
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

#[gpui_kit::test]
fn save_shortcut_preserves_original_and_undo_tracks_saved_text(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("测试 文本.txt");
    fs::write(&path, "\u{feff}周五\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "x");
    assert_eq!(h.title(cx), "测试 文本.txt *");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), "\u{feff}y周五\r\n".as_bytes());
    assert_eq!(h.title(cx), "测试 文本.txt");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "测试 文本.txt *");
}

#[gpui_kit::test]
fn cancelled_first_save_and_save_as_keep_the_right_destination(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("第一份.txt");
    let other = dir.path().join("第二份.txt");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(h.title(cx), "未命名 *");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "第一份.txt");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    assert_eq!(h.title(cx), "第二份.txt");
    assert_eq!(fs::read(&other).unwrap(), b"a");
    h.press(cx, "b");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"a");
    assert_eq!(fs::read(&other).unwrap(), b"ab");
}

#[gpui_kit::test]
fn failed_save_as_keeps_path_and_buffer_for_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("原稿.txt");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("missing/copy")));
    cx.run_until_parked();
    assert!(cx.pending_prompt().unwrap().1.contains("copy"));
    assert_eq!(h.title(cx), "原稿.txt *");
    assert_eq!(h.value(cx), "xabc");
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    cx.simulate_prompt_answer("确定");
    cx.run_until_parked();
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"xabc");
}

#[gpui_kit::test]
fn mixed_document_ignores_both_save_shortcuts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("只读.txt");
    fs::write(&path, "a\nb\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-s");
    h.press(cx, "ctrl-shift-s");
    assert!(!cx.did_prompt_for_new_path());
    assert!(!cx.has_pending_prompt());
    assert!(h.title(cx).contains("只读"));
    assert_eq!(fs::read(&path).unwrap(), b"a\nb\r\n");
}

#[gpui_kit::test]
fn accepts_first_input_and_newlines_without_clicking(cx: &mut TestAppContext) {
    with_editor(cx, Document::default(), |window, cx, text| {
        assert!(text.read(cx).focus_handle(cx).is_focused(window));
        window.input("周五", cx);
        window.press("enter", cx);
        window.input("test", cx);
        assert_eq!(text.read(cx).value().as_ref(), "周五\ntest");
    });
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn edits_and_undoes_without_losing_initial_text(cx: &mut TestAppContext) {
    let doc = Document {
        text: "第一行\nsecond".into(),
        ..Document::default()
    };
    with_editor(cx, doc, |window, cx, text| {
        window.press("ctrl-a", cx);
        window.press("ctrl-c", cx);
        // A single IME commit must undo in one step. window.input sends one key per character.
        let bounds = window.find(("input", text.entity_id())).bounds();
        let handler = gpui_kit::ElementInputHandler::new(bounds, text.clone());
        gpui_kit::test::TestInput::new(handler, window).commit_text("修改", cx);
        assert_eq!(text.read(cx).value().as_ref(), "修改");
        window.press("ctrl-z", cx);
        assert_eq!(text.read(cx).value().as_ref(), "第一行\nsecond");
        window.press("ctrl-end", cx);
        window.press("ctrl-v", cx);
        assert_eq!(
            text.read(cx).value().as_ref(),
            "第一行\nsecond第一行\nsecond"
        );
    });
}

#[gpui_kit::test]
fn read_only_text_cannot_be_overwritten(cx: &mut TestAppContext) {
    let doc = Document {
        text: "保留".into(),
        format: crate::document::Format {
            bom: false,
            endings: crate::document::Endings::Mixed,
        },
        ..Document::default()
    };
    with_editor(cx, doc, |window, cx, text| {
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        assert_eq!(text.read(cx).selected_value().as_ref(), "保留");
        window.input("替换", cx);
        window.press("backspace", cx);
        assert_eq!(text.read(cx).value().as_ref(), "保留");
    });
}

impl Harness {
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
}

#[gpui_kit::test]
fn closes_clean_document_without_prompt(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.request_close(cx);
    assert!(!cx.has_pending_prompt());
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn cancel_then_discard_leaves_original_untouched(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("记事.txt");
    fs::write(&path, "未改").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "a");
    h.request_close(cx);
    h.request_close(cx);
    assert!(cx.pending_prompt().unwrap().0.contains("记事.txt"));
    cx.simulate_prompt_answer("取消");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(h.value(cx), "a未改");
    h.request_close(cx);
    cx.simulate_prompt_answer("放弃");
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
    assert_eq!(fs::read_to_string(path).unwrap(), "未改");
}

#[gpui_kit::test]
fn close_after_save_only_when_new_file_is_written(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("新建.txt");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    for choice in [
        None,
        Some(dir.path().join("missing/new")),
        Some(path.clone()),
    ] {
        h.request_close(cx);
        cx.simulate_prompt_answer("保存");
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|_| choice.clone());
        cx.run_until_parked();
        if choice.as_ref() != Some(&path) {
            if choice.is_some() {
                cx.simulate_prompt_answer("确定");
                cx.run_until_parked();
            }
            assert_eq!(cx.windows().len(), 1);
            assert_eq!(h.value(cx), "a");
            assert_eq!(h.title(cx), "未命名 *");
        }
    }
    assert_eq!(fs::read(path).unwrap(), b"a");
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn close_does_not_lose_later_edits_during_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("快照.txt");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    h.request_close(cx);
    cx.simulate_prompt_answer("保存");
    cx.run_until_parked();
    h.press(cx, "b");
    h.request_close(cx);
    assert!(!cx.has_pending_prompt());
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"a");
    assert_eq!(h.title(cx), "快照.txt *");
    assert_eq!(h.value(cx), "ab");
    assert_eq!(cx.windows().len(), 1);
    h.request_close(cx);
    cx.simulate_prompt_answer("保存");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"ab");
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn keeps_the_latest_save_request_without_saving_later_keystrokes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("快速保存.txt");
    fs::write(&path, "").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    // Dispatch a second save before the first background task can finish.
    h.update(cx, |window, cx| {
        for key in ["a", "ctrl-s", "b", "ctrl-s", "c"] {
            window.press(key, cx);
        }
    });
    assert_eq!(fs::read(&path).unwrap(), b"ab");
    assert_eq!(h.value(cx), "abc");
    assert_eq!(h.title(cx), "快速保存.txt *");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    assert_eq!(h.title(cx), "快速保存.txt");
}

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

fn source(file: &str, code: &str) -> Document {
    Document {
        path: Some(file.into()),
        text: code.into(),
        ..Document::default()
    }
}

#[gpui_kit::test]
fn source_newlines_obey_language_and_undo(cx: &mut TestAppContext) {
    for (file, code, indent) in [
        ("demo.cpp", "int main() {", "    "),
        ("demo.c", "\tif (ready) {", "\t\t"),
        ("demo.py", "def main():", "    "),
        ("demo.json", "  \"names\": [", "    "),
        ("demo.json", "    {", "      "),
        ("demo.py", "\tif active:", "\t\t"),
        ("demo.yaml", "  - value", "  "),
        ("demo.json", "\"literal {\": \"{\"", ""),
        ("demo.py", "# comment:", ""),
        ("demo.cpp", "// test {", ""),
        ("demo.txt", "  regular {", ""),
    ] {
        with_editor(cx, source(file, code), |window, cx, text| {
            window.press("end", cx);
            window.press("enter", cx);
            assert_eq!(
                text.read(cx).value().as_ref(),
                format!("{code}\n{indent}"),
                "{file}"
            );
            window.press("ctrl-z", cx);
            assert_eq!(text.read(cx).value().as_ref(), code);
        });
    }
}

#[gpui_kit::test]
fn source_shows_gutter(cx: &mut TestAppContext) {
    with_editor(cx, source("demo.cpp", "// hello\nint x;"), |_, cx, text| {
        assert!(text.read(cx).line_number_width() > px(0.));
    });
}

#[gpui_kit::test]
fn switching_syntax_or_saving_a_copy_keeps_history(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("副本.json");
    let h = Harness::new(cx, source("foo.h", "42"));
    let language = |cx: &TestAppContext| {
        h.editor
            .read_with(cx, |e, cx| e.current().text.read(cx).language_name())
    };
    assert_eq!(language(cx).as_ref(), "c");
    h.update(cx, |window, cx| {
        h.editor.update(cx, |e, cx| {
            e.set_language(Language::detect(Some(Path::new("test.cpp"))), window, cx);
        });
    });
    assert_eq!(language(cx).as_ref(), "cpp");
    assert_eq!(h.title(cx), "foo.h");
    h.press(cx, "1");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "cpp");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("invalid/demo.py")));
    cx.run_until_parked();
    cx.simulate_prompt_answer("确定");
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "cpp");
    assert_eq!(h.title(cx), "foo.h *");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    assert_eq!(language(cx).as_ref(), "json");
    assert_eq!(std::fs::read_to_string(copy).unwrap(), "142");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "42");
    assert_eq!(h.title(cx), "副本.json *");
}

#[gpui_kit::test]
fn partial_edits_preserve_unrelated_bytes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    for (file, before) in [
        ("single.json", "{ \"name\": \"中文\", \"count\": 1 }"),
        ("partial.json", "{\n  \"count\": ["),
        ("note.md", "# 标题  \r\n\r\n* todo  \r\n"),
        ("test.cpp", "\u{feff}// demo\r\n\treturn 1;\r\n"),
    ] {
        let path = dir.path().join(file);
        fs::write(&path, before).unwrap();
        let h = Harness::new(cx, crate::document::load(&path).unwrap());
        h.press(cx, "end");
        h.press(cx, "space");
        h.press(cx, "ctrl-s");
        let mut expected = before.to_string();
        expected.insert(before.find(['\r', '\n']).unwrap_or(before.len()), ' ');
        assert_eq!(fs::read(&path).unwrap(), expected.as_bytes(), "{file}");
    }
}

#[gpui_kit::test]
fn jump_to_line_focuses_source_and_does_not_dirty_it(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.py", "你好🐈\nsecond\nlast"));
    h.press(cx, "end");
    h.press(cx, "ctrl-g");
    h.press(cx, "2");
    h.press(cx, "enter");
    assert_eq!(h.title(cx), "demo.py");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "你好🐈\nxsecond\nlast");
    h.press(cx, "ctrl-z");
    h.press(cx, "ctrl-g");
    h.press(cx, "3");
    h.press(cx, "enter");
    h.press(cx, "y");
    assert_eq!(h.value(cx), "你好🐈\nsecond\nylast");
    h.press(cx, "ctrl-g");
    h.press(cx, "1");
    h.press(cx, "enter");
    h.press(cx, "x");
    assert!(h.value(cx).starts_with("x你好"));
}

#[gpui_kit::test]
fn jump_to_line_rejects_invalid_input_and_escape_restores_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.cpp", "first\nsecond\n"));
    h.press(cx, "shift-right");
    for key in ["0", "4", "a", "backspace"] {
        h.press(cx, "ctrl-g");
        h.press(cx, key);
        h.press(cx, "enter");
        assert_eq!(h.title(cx), "demo.cpp");
        h.update(cx, |window, cx| {
            let state = h.editor.read(cx).current().text.read(cx);
            assert!(!state.focus_handle(cx).is_focused(window));
            assert_eq!(state.selected_range(), 0..1);
        });
        h.press(cx, "escape");
    }
    h.press(cx, "x");
    assert_eq!(h.value(cx), "xirst\nsecond\n");
}

#[gpui_kit::test]
fn jump_to_line_works_in_empty_and_read_only_documents(cx: &mut TestAppContext) {
    for (doc, line) in [
        (Document::default(), "1"),
        (
            Document {
                text: "a\nb\n".into(),
                format: crate::document::Format {
                    endings: Endings::Mixed,
                    bom: false,
                },
                ..Document::default()
            },
            "3",
        ),
    ] {
        let h = Harness::new(cx, doc);
        h.press(cx, "ctrl-g");
        h.press(cx, line);
        h.press(cx, "enter");
        h.update(cx, |window, cx| {
            let e = h.editor.read(cx);
            let state = e.current().text.read(cx);
            assert!(state.focus_handle(cx).is_focused(window));
            assert_eq!(state.cursor(), e.current().document.text.len());
            assert!(!e.current().dirty);
        });
    }
}

#[gpui_kit::test]
fn column_counts_characters_and_switching_keeps_the_selection(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.update(cx, |window, cx| window.input("你好🐈", cx));
    h.update(cx, |window, cx| {
        let text = &h.editor.read(cx).current().text;
        assert_eq!(text.read(cx).cursor_position().character, 3);
        window.press("shift-left", cx);
        h.editor.update(cx, |e, cx| {
            e.set_language(Language::detect(Some(Path::new("test.json"))), window, cx);
            assert_eq!(
                e.current().text.read(cx).selected_range(),
                "你好".len().."你好🐈".len()
            );
        });
    });
    assert_eq!(h.title(cx), "未命名 *");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "你好x");
}

#[gpui_kit::test]
fn json_newlines_follow_nested_values_and_ignore_escaped_quotes(cx: &mut TestAppContext) {
    for (before, after, expected) in [
        (r#"{"a":[1,"#, "2]}", "\n    |2]}"),
        (r#"{"a":["中文\"{{","#, "2]}", "\n    |2]}"),
        (r#"{"a":["#, "]}", "\n    |\n  ]}"),
        (r#"{"a":[1,"#, " 2]}", "\n    |2]}"),
        (r#"{"a":[1, "#, "2]}", "\n    |2]}"),
        (r#"{"a":[1,"#, "  2]}", "\n    |2]}"),
        ("{\n  \"a\": [1,", "2]}", "\n    |2]}"),
        (r#"{"a":[1,2"#, "]}", "\n  |]}"),
        (r#"{"a":[1,{"#, "", "\n      |"),
    ] {
        let original = format!("{before}{after}");
        with_editor(cx, source("demo.json", &original), |window, cx, text| {
            let off = before.len();
            text.update(cx, |state, cx| state.set_selected_range(off..off, cx));
            window.press("enter", cx);
            assert_eq!(
                text.read(cx).value().as_ref(),
                format!("{before}{}", expected.replace('|', ""))
            );
            assert_eq!(text.read(cx).cursor(), off + expected.find('|').unwrap());
            window.press("ctrl-z", cx);
            assert_eq!(text.read(cx).value().as_ref(), original);
        });
    }
}

#[gpui_kit::test]
fn markdown_prose_keeps_indentation_after_punctuation(cx: &mut TestAppContext) {
    with_editor(cx, source("note.md", "  说明 ("), |window, cx, text| {
        window.press("end", cx);
        window.press("enter", cx);
        assert_eq!(text.read(cx).value().as_ref(), "  说明 (\n  ");
    });
}

impl Harness {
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

fn answer(cx: &mut TestAppContext, label: &str) {
    cx.simulate_prompt_answer(label);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn open_and_new_isolate_undo_language_and_focus(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("新 文件.json");
    fs::write(&path, "\u{feff}{\r\n}").unwrap();
    let h = Harness::new(cx, source("demo.cpp", "int main() {}"));
    h.press(cx, "ctrl-g");
    h.press(cx, "escape");
    h.choose_file(cx, Some(&path));
    assert_eq!(h.title(cx), "新 文件.json");
    assert_eq!(h.value(cx), "{\n}");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "{\n}");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "x{\n}");
    h.press(cx, "ctrl-n");
    assert!(!cx.has_pending_prompt());
    assert_eq!(h.title(cx), "未命名");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "");
    h.press(cx, "a");
    assert_eq!(h.value(cx), "a");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}{\r\n}");
}

#[gpui_kit::test]
fn failed_or_cancelled_switch_keeps_current_edits_and_selection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let bad = tmp.path().join("bad.py");
    fs::write(&bad, [0xff]).unwrap();
    let h = Harness::new(cx, source("orig.cpp", "test"));
    h.press(cx, "a");
    h.press(cx, "shift-right");
    h.choose_file(cx, None);
    h.press(cx, "ctrl-w");
    answer(cx, "取消");
    h.choose_file(cx, Some(&bad));
    assert!(cx.pending_prompt().unwrap().1.contains("UTF-8"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "orig.cpp *");
    assert_eq!(h.value(cx), "atest");
    h.press(cx, "x");
    assert_eq!(h.value(cx), "axest");
}

#[gpui_kit::test]
fn close_tab_after_save_requires_success_and_no_later_input(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("new.py");
    fs::write(&path, "print(1)").unwrap();
    let saved = tmp.path().join("old.txt");
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-n");
    h.press(cx, "a");
    for target in [
        None,
        Some(tmp.path().join("missing/old.txt")),
        Some(saved.clone()),
    ] {
        h.press(cx, "ctrl-w");
        answer(cx, "保存");
        if target.as_ref() == Some(&saved) {
            h.press(cx, "b");
        }
        cx.simulate_new_path_selection(|_| target);
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            answer(cx, "确定");
        }
        assert!(h.title(cx).ends_with(" *"));
    }
    assert_eq!(fs::read(&saved).unwrap(), b"a");
    assert_eq!(h.value(cx), "ab");
    h.press(cx, "ctrl-w");
    answer(cx, "保存");
    assert_eq!(fs::read(&saved).unwrap(), b"ab");
    assert_eq!(h.value(cx), "print(1)");
    assert_eq!(h.title(cx), "new.py");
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

#[gpui_kit::test]
fn drops_keep_edits_and_open_multiple_paths_once(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("拖入.py");
    fs::write(&path, "pass").unwrap();
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    let second = tmp.path().join("另一个.json");
    fs::write(&second, "{}").unwrap();
    drop_files(&h, vec![path.clone(), second.clone(), path], cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(h.value(cx), "pass");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "{}");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-tab");
    drop_files(&h, vec![tmp.path().to_owned()], cx);
    assert!(cx.pending_prompt().unwrap().1.contains("普通文件"));
    answer(cx, "确定");
    assert_eq!(h.title(cx), "拖入.py");
    assert_eq!(h.value(cx), "pass");
}

#[gpui_kit::test]
fn save_conflict_requires_confirmation_for_each_disk_version(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.cpp");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "def").unwrap();
    h.press(cx, "ctrl-w");
    answer(cx, "保存");
    assert_eq!(fs::read(&path).unwrap(), b"def");
    answer(cx, "取消");
    assert_eq!(h.title(cx), "test.cpp *");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    fs::write(&path, "ghi").unwrap();
    answer(cx, "覆盖");
    assert_eq!(fs::read(&path).unwrap(), b"ghi");
    answer(cx, "覆盖");
    assert_eq!(fs::read(&path).unwrap(), b"xabc");
    assert_eq!(h.title(cx), "test.cpp");
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"xyabc");
}

#[gpui_kit::test]
fn deleted_file_can_be_recreated_or_saved_elsewhere(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.py");
    let other = tmp.path().join("other.txt");
    fs::write(&path, "\u{feff}abc\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::remove_file(&path).unwrap();
    h.press(cx, "ctrl-s");
    assert!(!path.exists());
    answer(cx, "重新创建");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}xabc\r\n");
    fs::write(&path, "abc").unwrap();
    h.press(cx, "y");
    h.press(cx, "ctrl-s");
    answer(cx, "另存为");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    assert_eq!(fs::read_to_string(&other).unwrap(), "\u{feff}xyabc\r\n");
    assert_eq!(h.title(cx), "other.txt");
}

#[gpui_kit::test]
fn reopening_current_file_offers_safe_reload(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.py");
    fs::write(&path, "abc").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    fs::write(&path, "def").unwrap();
    h.choose_file(cx, Some(&path));
    assert_eq!(h.value(cx), "xabc");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_some())
    );
    let reload = |cx: &mut TestAppContext| {
        h.update(cx, |window, cx| {
            h.editor.update(cx, |editor, cx| editor.reload(window, cx));
        })
    };
    reload(cx);
    answer(cx, "取消");
    assert_eq!(h.value(cx), "xabc");
    reload(cx);
    answer(cx, "重新加载");
    assert_eq!(h.title(cx), "test.py");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "def");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_none())
    );
}

#[gpui_kit::test]
fn clean_buffer_can_restore_a_deleted_file_after_confirmation(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("配置.json");
    fs::write(&path, "\u{feff}{}\r\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    fs::remove_file(&path).unwrap();
    h.choose_file(cx, Some(&path));
    assert_eq!(
        h.editor.read_with(cx, |e, _| e.current().external),
        Some(Version::Missing)
    );
    h.press(cx, "ctrl-s");
    assert!(cx.has_pending_prompt());
    assert!(!path.exists());
    answer(cx, "重新创建");
    assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}{}\r\n");
    assert_eq!(h.title(cx), "配置.json");
}

#[gpui_kit::test]
fn detect_format_only_changes_and_keep_live_buffer_on_bad_reload(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("file.txt");
    fs::write(&path, "abc\n").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    for bytes in ["\u{feff}abc\n", "abc\r\n"] {
        fs::write(&path, bytes).unwrap();
        h.choose_file(cx, Some(&path));
        assert!(
            h.editor
                .read_with(cx, |e, _| e.current().external.is_some())
        );
    }
    fs::write(&path, [0xff]).unwrap();
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| editor.reload(window, cx));
    });
    answer(cx, "确定");
    assert_eq!(h.value(cx), "abc\n");
    assert_eq!(h.title(cx), "file.txt");
    assert_eq!(fs::read(&path).unwrap(), [0xff]);
}

#[gpui_kit::test]
fn tabs_restore_edits_selection_undo_and_original_save_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("one.h");
    let b = dir.path().join("two.cpp");
    fs::write(&a, "abc").unwrap();
    fs::write(&b, "def").unwrap();
    let h = Harness::new(cx, crate::document::load(&a).unwrap());
    h.press(cx, "x");
    h.press(cx, "shift-right");
    h.choose_file(cx, Some(&b));
    assert!(!cx.has_pending_prompt());
    h.press(cx, "y");
    h.press(cx, "ctrl-shift-tab");
    assert_eq!(h.title(cx), "one.h *");
    h.press(cx, "z");
    assert_eq!(h.value(cx), "xzbc");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "ydef");
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "def");
    h.choose_file(cx, Some(&a));
    assert_eq!(h.value(cx), "xzbc");
    h.press(cx, "ctrl-s");
    assert_eq!(fs::read(&a).unwrap(), b"xzbc");
    assert_eq!(fs::read(&b).unwrap(), b"def");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "two.cpp");
}

#[gpui_kit::test]
fn tabs_close_window_cancel_preserves_all_even_after_discard(cx: &mut TestAppContext) {
    let h = Harness::new(cx, Document::default());
    h.press(cx, "a");
    h.press(cx, "ctrl-n");
    assert!(!cx.has_pending_prompt());
    h.press(cx, "b");
    h.request_close(cx);
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "a");
    answer(cx, "取消");
    assert_eq!(cx.windows().len(), 1);
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "b");
    h.press(cx, "ctrl-w");
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-w");
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "");
    assert_eq!(cx.windows().len(), 1);
    h.request_close(cx);
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn tabs_cannot_overwrite_another_open_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("file.py");
    fs::write(&path, "safe").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "ctrl-n");
    h.press(cx, "b");
    h.press(cx, "ctrl-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"safe");
    assert!(cx.pending_prompt().unwrap().1.contains("标签"));
    answer(cx, "确定");
    assert_eq!(h.value(cx), "b");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "safe");
}

#[gpui_kit::test]
fn tabs_window_close_saves_each_file_and_aborts_on_write_failure(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.json");
    let other = dir.path().join("other.txt");
    fs::write(&path, "{}").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    assert!(!cx.has_pending_prompt());
    h.press(cx, "y");
    h.press(cx, "ctrl-tab");
    h.request_close(cx);
    answer(cx, "保存");
    assert_eq!(fs::read(&path).unwrap(), b"x{}");
    answer(cx, "保存");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("bad/no.txt")));
    cx.run_until_parked();
    answer(cx, "确定");
    assert_eq!(h.value(cx), "y");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "demo.json");
    h.request_close(cx);
    assert_eq!(h.value(cx), "y");
    answer(cx, "保存");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
    assert_eq!(fs::read(&other).unwrap(), b"y");
}

#[gpui_kit::test]
fn tab_strip_click_double_click_drag_and_close(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("a.cpp", "A"));
    let id = |cx: &TestAppContext| h.editor.read_with(cx, |e, _| e.current().text.entity_id());
    let a = id(cx);
    h.update(cx, |window, cx| window.double_click("tab-empty", cx));
    let b = id(cx);
    assert_ne!(a, b);
    h.press(cx, "b");
    h.update(cx, |window, cx| window.click("new-tab", cx));
    let c = id(cx);
    assert_ne!(b, c);
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let from = window.find(("tab", a)).bounds().center();
        let to = window.find(("tab", b)).bounds().center();
        window.drag(from, to, cx);
    });
    assert_eq!(id(cx), c);
    h.press(cx, "ctrl-tab");
    assert_eq!(id(cx), b);
    assert_eq!(h.value(cx), "b");
    h.update(cx, |window, cx| window.click(("tab", a), cx));
    assert_eq!(id(cx), a);
    h.update(cx, |window, cx| window.click(("close-tab", c), cx));
    assert_eq!(id(cx), a);
    h.update(cx, |window, cx| window.click(("close-tab", b), cx));
    assert!(cx.has_pending_prompt());
    answer(cx, "取消");
    assert_eq!(h.value(cx), "b");
    h.update(cx, |window, cx| window.click(("close-tab", b), cx));
    answer(cx, "放弃");
    assert_eq!(h.value(cx), "A");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 1);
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
fn tabs_batch_picker_reuses_startup_blank_and_checks_disk_on_switch(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("demo.py");
    let b = tmp.path().join("other.json");
    fs::write(&a, "foo").unwrap();
    fs::write(&b, "{}").unwrap();
    let h = Harness::new(cx, Document::default());
    h.press(cx, "ctrl-o");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.multiple);
        Some(vec![a.clone(), tmp.path().join("missing"), b.clone()])
    });
    cx.run_until_parked();
    answer(cx, "确定");
    assert_eq!(h.title(cx), "other.json");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 2);
    fs::write(&a, "bar").unwrap();
    h.press(cx, "ctrl-tab");
    assert_eq!(h.value(cx), "foo");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_some())
    );
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| editor.reload(window, cx))
    });
    assert_eq!(h.value(cx), "bar");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "other.json");
    assert!(
        h.editor
            .read_with(cx, |e, _| e.current().external.is_none())
    );
}

#[gpui_kit::test]
fn tab_aliases_preserve_one_buffer_and_an_edited_blank_keeps_redo(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.py");
    fs::create_dir(tmp.path().join("folder")).unwrap();
    fs::write(&path, "old").unwrap();
    let alias = tmp.path().join("folder/../sample.py");
    let h = Harness::new(cx, Document::default());
    h.press(cx, "z");
    h.press(cx, "ctrl-z");
    h.choose_file(cx, Some(&path));
    h.press(cx, "x");
    h.choose_file(cx, Some(&alias));
    assert_eq!(h.value(cx), "xold");
    assert_eq!(h.editor.read_with(cx, |e, _| e.tabs.len()), 2);
    h.press(cx, "ctrl-tab");
    h.press(cx, "ctrl-y");
    assert_eq!(h.value(cx), "z");
    h.press(cx, "ctrl-shift-s");
    cx.simulate_new_path_selection(|_| Some(alias.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"old");
    answer(cx, "确定");
    assert_eq!(h.value(cx), "z");
}

#[gpui_kit::test]
fn tab_strip_exposes_active_tab_to_accessibility(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("demo.rs", ""));
    h.update(cx, |window, cx| {
        window.render_frame(cx);
        let id = h.editor.read(cx).current().text.entity_id();
        let tab = window.find(("tab", id));
        assert_eq!(tab.role(), Some(gpui_kit::Role::Tab));
        assert_eq!(tab.selected(), Some(true));
    });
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

#[gpui_kit::test]
fn ui_language_keeps_tabs_syntax_cursor_and_undo(cx: &mut TestAppContext) {
    let h = Harness::new(cx, source("中文.cpp", "int main() {}"));
    h.press(cx, "x");
    h.press(cx, "ctrl-n");
    h.press(cx, "a");
    let switch = |cx: &mut TestAppContext, ui| {
        h.update(cx, |window, cx| {
            h.editor
                .update(cx, |editor, cx| editor.set_ui_language(ui, window, cx));
        });
    };
    assert_eq!(h.title(cx), "未命名 *");
    switch(cx, UiLanguage::English);
    assert_eq!(h.title(cx), "Untitled *");
    assert_eq!(h.value(cx), "a");
    h.press(cx, "ctrl-w");
    assert!(cx.pending_prompt().unwrap().0.contains("Save changes to"));
    answer(cx, "Cancel");
    h.press(cx, "ctrl-tab");
    assert_eq!(h.title(cx), "中文.cpp *");
    h.editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.current().language.id, "cpp");
        assert_eq!(
            editor.current().text.read(cx).cursor_position().character,
            1
        );
    });
    h.press(cx, "ctrl-z");
    assert_eq!(h.value(cx), "int main() {}");
    h.press(cx, "ctrl-tab");
    switch(cx, UiLanguage::Chinese);
    assert_eq!(h.title(cx), "未命名 *");
    h.press(cx, "ctrl-z");
    assert_eq!(h.title(cx), "未命名");
}

#[gpui_kit::test]
fn english_prompts_preserve_conflict_protection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("示例.py");
    fs::write(&path, "pass").unwrap();
    let h = Harness::new(cx, crate::document::load(&path).unwrap());
    h.update(cx, |window, cx| {
        h.editor.update(cx, |editor, cx| {
            editor.set_ui_language(UiLanguage::English, window, cx)
        });
    });
    h.press(cx, "x");
    fs::write(&path, "other").unwrap();
    h.press(cx, "ctrl-s");
    assert_eq!(cx.pending_prompt().unwrap().0, "File changed on disk");
    answer(cx, "Cancel");
    assert_eq!(h.value(cx), "xpass");
    assert_eq!(fs::read(&path).unwrap(), b"other");
    h.press(cx, "ctrl-s");
    answer(cx, "Overwrite");
    assert_eq!(fs::read(&path).unwrap(), b"xpass");
    assert_eq!(h.title(cx), "示例.py");

    drop_files(
        &h,
        vec![tmp.path().to_owned(), tmp.path().join("missing")],
        cx,
    );
    let (title, detail, ..) = cx.pending_prompt().unwrap();
    assert_eq!(title, "Could not open 2 files");
    assert!(detail.contains("Choose a regular file."));
    answer(cx, "OK");
    assert_eq!(h.title(cx), "示例.py");
}
