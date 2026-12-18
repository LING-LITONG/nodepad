//! Disk changes are advisory until a save. Saving always rechecks the original version.
use super::*;

impl Editor {
    pub(super) fn check_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        let Some(path) = self.current().document.path.clone() else {
            return;
        };
        let id = self.current().text.entity_id();
        let baseline = self.current().document.version;
        cx.spawn_in(window, async move |this, cx| {
            let probe = path.clone();
            let Ok(version) = cx
                .background_spawn(async move { Version::read(&probe) })
                .await
            else {
                // An unreadable file will produce a specific error if saved or reloaded.
                return;
            };
            let _ = this.update_in(cx, |editor, _, cx| {
                let buffer = &mut editor.tabs[editor.active];
                if buffer.text.entity_id() != id
                    || buffer.document.path.as_ref() != Some(&path)
                    || buffer.document.version != baseline
                    || !matches!(editor.activity, Activity::Idle)
                {
                    return;
                }
                if buffer.dismissed != Some(version) {
                    buffer.dismissed = None;
                    buffer.external = (version != baseline).then_some(version);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn external_bar(
        &self,
        version: Version,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let missing = version == Version::Missing;
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_2()
            .px_3()
            .h(px(38.))
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .text_sm()
            .child(div().flex_1().min_w_0().truncate().child(if missing {
                self.ui.file_deleted()
            } else {
                self.ui.file_changed()
            }))
            .child(
                Button::new("keep")
                    .small()
                    .ghost()
                    .label(self.ui.keep())
                    .on_click(cx.listener(|editor, _, window, cx| {
                        let tab = &mut editor.tabs[editor.active];
                        tab.dismissed = tab.external.take();
                        editor.focus_text(window, cx);
                        cx.notify();
                    })),
            )
            .when(!missing, |row| {
                row.child(
                    Button::new("reload")
                        .small()
                        .label(self.ui.reload())
                        .on_click(cx.listener(|editor, _, window, cx| editor.reload(window, cx))),
                )
            })
            .when(
                missing && !self.current().document.format.read_only(),
                |row| {
                    row.child(
                        Button::new("copy-out")
                            .small()
                            .label(self.ui.save_as_dialog())
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.save(SaveMode::As, window, cx)
                            })),
                    )
                },
            )
    }

    pub(super) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reload_as(self.current().document.read_as, window, cx);
    }

    pub(super) fn reload_as(
        &mut self,
        encoding: Option<Encoding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        let Some(path) = self.current().document.path.clone() else {
            return;
        };
        if !self.is_dirty(cx) {
            self.reload_path(path, encoding, window, cx);
            return;
        }
        self.activity = Activity::Prompt;
        let answer = window.prompt(
            PromptLevel::Warning,
            self.ui.reload_question(),
            Some(&self.current().file_warning(self.ui.reload_warning())),
            &[
                PromptButton::cancel(self.ui.cancel()),
                PromptButton::new(self.ui.reload()),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                if let Ok(1) = answer {
                    editor.reload_path(path, encoding, window, cx);
                } else {
                    editor.focus_text(window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn resolve_conflict(
        &mut self,
        version: Version,
        snapshot: Rope,
        after: Option<Closing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs[self.active].external = Some(version);
        self.tabs[self.active].dismissed = None;
        self.activity = Activity::Prompt;
        let (title, reason, confirm) = if version == Version::Missing {
            (
                self.ui.original_deleted(),
                self.ui.recreate_question(),
                self.ui.recreate(),
            )
        } else {
            (
                self.ui.file_changed(),
                self.ui.overwrite_warning(),
                self.ui.overwrite(),
            )
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            title,
            Some(&self.current().file_warning(reason)),
            &[
                PromptButton::cancel(self.ui.cancel()),
                PromptButton::new(self.ui.save_as()),
                PromptButton::new(confirm),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                let mode = match answer {
                    Ok(1) => SaveMode::As,
                    // Only overwrite the exact version the user confirmed.
                    Ok(2) => SaveMode::Confirmed(version),
                    _ => return editor.focus_text(window, cx),
                };
                editor.save_snapshot(snapshot, mode, after, window, cx);
            });
        })
        .detach();
    }
}
