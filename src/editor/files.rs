use super::*;
use gpui_kit::PathPromptOptions;

impl Editor {
    pub(super) fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        self.activity = Activity::Opening;
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = choice.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        editor.request(Transition::Open(paths[0].clone()), window, cx)
                    }
                    Ok(Ok(_)) => editor.focus_text(window, cx),
                    _ => editor.show_error("打开失败", "无法使用系统文件选择器。", window, cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if matches!(self.activity, Activity::Idle) && !self.is_dirty(cx) {
            return true;
        }
        self.request(Transition::Close, window, cx);
        false
    }

    pub(super) fn request(
        &mut self,
        action: Transition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        if let Transition::Open(path) = &action
            && self
                .buffer
                .document
                .path
                .as_deref()
                .is_some_and(|current| crate::recent::same_path(current, path))
        {
            self.buffer.dismissed = None;
            self.check_disk(window, cx);
            self.focus_text(window, cx);
            return;
        }
        if !self.is_dirty(cx) {
            self.proceed(action, window, cx);
            return;
        }

        self.activity = Activity::Prompt;
        let name = self.name().unwrap_or("未命名");
        let question = if name.chars().count() > 9 {
            "要保存对当前文件的修改吗？".to_owned()
        } else {
            format!("要保存对“{name}”的修改吗？")
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &question,
            Some("选择放弃将丢失未保存的修改。"),
            &[
                PromptButton::ok("保存"),
                PromptButton::new("放弃"),
                PromptButton::cancel("取消"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match choice {
                    Ok(0) => {
                        let snapshot = editor.buffer.text.read(cx).text().clone();
                        editor.save_snapshot(snapshot, SaveMode::Current, Some(action), window, cx);
                    }
                    Ok(1) => editor.proceed(action, window, cx),
                    _ => editor.focus_text(window, cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn proceed(
        &mut self,
        action: Transition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            Transition::Close => window.remove_window(),
            Transition::New => self.install(Document::default(), window, cx),
            Transition::Open(path) => {
                // Keep the live buffer and undo stack until a successful read.
                let before = self.buffer.text.read(cx).text().clone();
                self.activity = Activity::Opening;
                cx.spawn_in(window, async move |this, cx| {
                    let result = cx
                        .background_spawn(async move { crate::open(Some(&path)) })
                        .await;
                    let _ = this.update_in(cx, |editor, window, cx| {
                        editor.activity = Activity::Idle;
                        match result {
                            Ok(doc) if editor.buffer.text.read(cx).text() == &before => {
                                editor.install(doc, window, cx)
                            }
                            Ok(_) => editor.show_error(
                                "已取消打开",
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
        }
    }

    fn install(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        self.startup_error = None;
        self.jump = None;
        if let Some(path) = &document.path {
            self.recent.record(path);
        }
        self.buffer = Buffer::new(document, window, cx);
        self.refresh(window, cx);
    }
}

impl Editor {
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
        match paths.paths() {
            [path] => self.request(Transition::Open(path.clone()), window, cx),
            _ => self.show_error("无法打开文件", "请一次拖入一个文件。", window, cx),
        }
    }

    pub(super) fn file_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        use gpui_kit::{
            Anchor, Focusable,
            component::menu::{DropdownMenu, PopupMenuItem},
        };
        let handle = cx.weak_entity();
        let focus = self.buffer.text.read(cx).focus_handle(cx);
        let readonly = self.buffer.document.format.read_only();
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
                                editor.request(Transition::Open(path.clone()), window, cx)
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
