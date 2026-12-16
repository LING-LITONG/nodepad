use super::*;
use crate::document::path_keys;
use gpui_kit::PathPromptOptions;
use std::collections::HashMap;

impl Editor {
    pub(super) fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        self.activity = Activity::Opening;
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = choice.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        editor.open_files(paths, window, cx)
                    }
                    Ok(Ok(_)) => editor.focus_text(window, cx),
                    _ => editor.show_error("打开失败", "无法使用系统文件选择器。", window, cx),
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
                        match crate::open(Some(&path)) {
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
                for doc in documents {
                    editor.tabs.push(Buffer::new(doc, window, cx));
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
                }
                if let Some(first) = failures.first() {
                    let title = if failures.len() == 1 {
                        "无法打开文件".to_owned()
                    } else {
                        format!("有 {} 个文件无法打开", failures.len())
                    };
                    editor.show_error(&title, first, window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn reload_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.current().text.read(cx).text().clone();
        self.activity = Activity::Opening;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { crate::open(Some(&path)) })
                .await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(doc) if editor.current().text.read(cx).text() == &before => {
                        editor.tabs[editor.active] = Buffer::new(doc, window, cx);
                        editor.switch_to(editor.active, window, cx);
                    }
                    Ok(_) => editor.show_error(
                        "已取消重新加载",
                        "读取期间正文发生变化，已保留当前编辑。",
                        window,
                        cx,
                    ),
                    Err(reason) => editor.show_error("无法打开文件", &reason, window, cx),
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
        if !matches!(self.activity, Activity::Idle) {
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
        Button::new("file-menu")
            .ghost()
            .small()
            .compact()
            .label("文件")
            .dropdown_caret(true)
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
                    .menu_with_icon("新建", IconName::FilePlus, Box::new(NewFile))
                    .menu_with_icon("打开文件…", IconName::FolderOpen, Box::new(OpenFile))
                    .separator()
                    .menu_with_icon_and_disabled("保存", IconName::Save, Box::new(Save), readonly)
                    .menu_with_icon_and_disabled(
                        "另存为…",
                        IconName::SavePen,
                        Box::new(SaveAs),
                        readonly,
                    )
                    .menu_with_icon("关闭标签", IconName::X, Box::new(CloseTab))
                    .separator()
                    .label("最近打开");
                if paths.is_empty() {
                    return menu.item(PopupMenuItem::new("暂无记录").disabled(true));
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
                        PopupMenuItem::new("清空最近记录").on_click(move |_, window, cx| {
                            let _ = target.update(cx, |editor, cx| {
                                if let Err(err) = editor.recent.clear() {
                                    editor.show_error(
                                        "无法清空最近记录",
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
