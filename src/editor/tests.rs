use super::*;
use gpui_kit::{Focusable, TestAppContext, base::Root, test::TestWindowExt};

#[test]
fn window_title_explains_the_editing_limit() {
    assert_eq!(
        window_title("待办.txt", false),
        "待办.txt — 仅试用，修改不会保存"
    );
    assert_eq!(window_title("待办.txt", true), "待办.txt — 混合换行，只读");
}

fn with_editor(
    cx: &mut TestAppContext,
    doc: Document,
    check: impl FnOnce(&mut Window, &mut gpui_kit::App, &Entity<TextareaState>),
) {
    cx.update(gpui_kit::init);
    let mut input = None;
    let handle = cx.add_window(|window, cx| {
        let editor = cx.new(|cx| Editor::new("待办.txt".into(), doc, window, cx));
        input = Some(editor.read(cx).text.clone());
        Root::new(editor, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        check(window, cx, &input.unwrap());
    })
    .unwrap();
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
