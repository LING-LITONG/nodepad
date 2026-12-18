use super::*;
use crate::document::path_keys;
use gpui_kit::PathPromptOptions;
use std::collections::HashMap;

impl Editor {
    pub(super) fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_file_as(None, window, cx);
    }

    pub(super) fn choose_file_as(
        &mut self,
        encoding: Option<Encoding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        self.activity = Activity::Opening;
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: encoding.is_none(),
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = choice.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        editor.open_files_as(paths, encoding, window, cx)
                    }
                    Ok(Ok(_)) => editor.focus_text(window, cx),
                    _ => editor.show_error(
                        editor.ui.open_failed(),
                        editor.ui.picker_failed(),
                        window,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_files(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_files_as(paths, None, window, cx);
    }

    fn open_files_as(
        &mut self,
        paths: Vec<PathBuf>,
        encoding: Option<Encoding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() || !matches!(self.activity, Activity::Idle) {
            return;
        }
        let existing: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| tab.document.path.clone())
            .collect();
        // Only an untouched startup page is disposable. A user-created blank tab
        // may still have a custom language, selections, or redo history.
        let replace_blank = self.placeholder && self.tabs.len() == 1 && !self.is_dirty(cx);
        self.activity = Activity::Opening;
        cx.spawn_in(window, async move |this, cx| {
            let (documents, opened, failures) = cx
                .background_spawn(async move {
                    let mut known = HashMap::new();
                    for (i, path) in existing.iter().enumerate() {
                        if let Some(path) = path {
                            known.extend(path_keys(path).map(|key| (key, i)));
                        }
                    }
                    let mut documents = Vec::new();
                    let mut opened = Vec::new();
                    let mut failures = Vec::new();
                    for path in paths {
                        let keys: Vec<_> = path_keys(&path).collect();
                        if let Some(&index) = keys.iter().find_map(|key| known.get(key)) {
                            opened.push(index);
                            continue;
                        }
                        match crate::open_as(&path, encoding) {
                            Ok(document) => {
                                let index = existing.len() + documents.len();
                                known.extend(keys.into_iter().map(|key| (key, index)));
                                opened.push(index);
                                documents.push(document);
                            }
                            Err(reason) => failures.push(reason),
                        }
                    }
                    (documents, opened, failures)
                })
                .await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                // Explicit encoding choices open one path. An existing tab must
                // follow the same confirmation path as Reopen with Encoding.
                let reopen = encoding.is_some() && documents.is_empty();
                for doc in documents {
                    editor
                        .tabs
                        .push(Buffer::new(doc, &editor.settings, window, cx));
                }
                if let Some(mut index) = opened.last().copied() {
                    editor.recent.record_many(
                        opened
                            .iter()
                            .filter_map(|&i| editor.tabs[i].document.path.as_deref()),
                    );
                    if replace_blank && editor.placeholder && !editor.is_dirty(cx) {
                        editor.tabs.remove(0);
                        index -= 1;
                    }
                    editor.placeholder = false;
                    editor.tabs[index].dismissed = None;
                    editor.switch_to(index, window, cx);
                    if reopen {
                        editor.reload_as(encoding, window, cx);
                    }
                }
                if let Some(first) = failures.first() {
                    let title = editor.ui.open_failures(failures.len());
                    editor.show_error(&title, &first.message(editor.ui), window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn reload_path(
        &mut self,
        path: PathBuf,
        encoding: Option<Encoding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.current().text.read(cx).text().clone();
        self.activity = Activity::Opening;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { crate::open_as(&path, encoding) })
                .await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(doc) if editor.current().text.read(cx).text() == &before => {
                        editor.tabs[editor.active] = Buffer::new(doc, &editor.settings, window, cx);
                        editor.switch_to(editor.active, window, cx);
                    }
                    Ok(_) => editor.show_error(
                        editor.ui.reload_cancelled(),
                        editor.ui.reload_edited(),
                        window,
                        cx,
                    ),
                    Err(reason) => editor.show_error(
                        editor.ui.open_failed(),
                        &reason.message(editor.ui),
                        window,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(super) fn drop_files(
        &mut self,
        paths: &gpui_kit::ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dragging = None;
        if !matches!(self.activity, Activity::Idle) || window.has_active_dialog(cx) {
            return;
        }
        self.open_files(paths.paths().to_vec(), window, cx);
    }

    pub(super) fn file_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        use gpui_kit::{
            Anchor, Focusable,
            component::menu::{DropdownMenu, PopupMenuItem},
        };
        let handle = cx.weak_entity();
        let focus = self.current().text.read(cx).focus_handle(cx);
        let readonly = self.current().document.format.read_only();
        let ui = self.ui;
        Button::new("file-menu")
            .ghost()
            .small()
            .compact()
            .label(ui.file())
            .px(px(8.))
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
                let paths = handle
                    .update(cx, |editor, _| {
                        editor.recent.refresh();
                        editor.recent.paths.clone()
                    })
                    .unwrap_or_default();
                let width = (window.viewport_size().width - px(36.)).min(px(360.));
                let height = (window.viewport_size().height - px(60.)).min(px(480.));
                let mut menu = menu
                    .action_context(focus.clone())
                    .scrollable(true)
                    .min_w(px(244.))
                    .max_w(width)
                    .max_h(height)
                    .menu_with_icon(ui.new_file(), IconName::FilePlus, Box::new(NewFile))
                    .menu_with_icon(ui.open(), IconName::FolderOpen, Box::new(OpenFile))
                    .separator()
                    .menu_with_icon_and_disabled(
                        ui.save(),
                        IconName::Save,
                        Box::new(Save),
                        readonly,
                    )
                    .menu_with_icon_and_disabled(
                        ui.save_as_dialog(),
                        IconName::SavePen,
                        Box::new(SaveAs),
                        readonly,
                    )
                    .menu_with_icon(ui.close_tab(), IconName::X, Box::new(CloseTab))
                    .separator()
                    .menu_with_icon(
                        ui.settings_menu(),
                        IconName::Settings,
                        Box::new(OpenSettings),
                    )
                    .separator()
                    .label(ui.recent());
                if paths.is_empty() {
                    return menu.item(PopupMenuItem::new(ui.no_recent()).disabled(true));
                }
                for path in paths {
                    let target = handle.clone();
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let directory = path.parent().unwrap_or(Path::new("")).display().to_string();
                    let label = path.display().to_string();
                    let tooltip = label.clone();
                    menu = menu.item(
                        PopupMenuItem::element(move |_, cx| {
                            let full_path = tooltip.clone();
                            div()
                                .id(tooltip.clone())
                                .tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(full_path.clone())
                                        .build(window, cx)
                                })
                                .flex()
                                .items_center()
                                .gap_3()
                                .min_w_0()
                                .max_w(width - px(42.))
                                .child(
                                    div()
                                        .truncate()
                                        .flex_shrink_0()
                                        .max_w(width * 0.50)
                                        .child(name.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(directory.clone()),
                                )
                        })
                        .accessibility_label(label)
                        .on_click(move |_, window, cx| {
                            let _ = target.update(cx, |editor, cx| {
                                editor.open_files(vec![path.clone()], window, cx)
                            });
                        }),
                    );
                }
                let target = handle.clone();
                menu.separator()
                    .item(
                        PopupMenuItem::new(ui.clear_recent()).on_click(move |_, window, cx| {
                            let _ = target.update(cx, |editor, cx| {
                                if let Err(err) = editor.recent.clear() {
                                    editor.show_error(
                                        ui.clear_failed(),
                                        &err.to_string(),
                                        window,
                                        cx,
                                    );
                                } else {
                                    editor.focus_text(window, cx);
                                }
                            });
                        }),
                    )
            })
    }
}
