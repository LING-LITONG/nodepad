use super::*;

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
