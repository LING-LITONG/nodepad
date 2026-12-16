use super::*;
use crate::document::WriteOutcome;

enum SaveResult {
    Cancelled,
    Saved(Document),
    Conflict(Version),
}

impl Editor {
    pub(super) fn save(&mut self, mode: SaveMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.document.format.read_only() {
            return;
        }
        // Share the buffer at the moment of the request, excluding later edits.
        let snapshot = self.buffer.text.read(cx).text().clone();
        match &mut self.activity {
            Activity::Saving { next } if mode == SaveMode::Current => *next = Some(snapshot),
            Activity::Idle => self.save_snapshot(snapshot, mode, None, window, cx),
            _ => {}
        }
    }

    pub(super) fn save_snapshot(
        &mut self,
        snapshot: Rope,
        mode: SaveMode,
        after: Option<Transition>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = self.buffer.document.path.clone();
        let chooser = if mode == SaveMode::As || path.is_none() {
            let directory = path
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or_else(|| Path::new(""));
            Some(cx.prompt_for_new_path(directory, Some(self.name().unwrap_or("未命名.txt"))))
        } else {
            if mode == SaveMode::Current
                && snapshot == self.buffer.document.text
                && self.buffer.external.is_none()
                && self.buffer.dismissed.is_none()
            {
                if let Some(action) = after
                    && !self.is_dirty(cx)
                {
                    self.proceed(action, window, cx);
                } else {
                    self.check_disk(window, cx);
                }
                return;
            }
            None
        };
        self.activity = Activity::Saving { next: None };
        cx.notify();
        let format = self.buffer.document.format;
        let baseline = self.buffer.document.version;
        cx.spawn_in(window, async move |this, cx| {
            let result: Result<SaveResult, String> = async {
                let destination = match chooser {
                    Some(choice) => choice
                        .await
                        .map_err(|_| "无法打开保存对话框。".to_owned())?
                        .map_err(|err| err.to_string())?,
                    None => path.clone(),
                };
                let Some(destination) = destination else {
                    return Ok(SaveResult::Cancelled);
                };
                let to_write = snapshot.clone();
                cx.background_spawn(async move {
                    // Save As to the current file must not bypass the conflict check.
                    let expected = match mode {
                        SaveMode::Confirmed(version) => Some(version),
                        SaveMode::Current => Some(baseline),
                        SaveMode::As => path
                            .as_ref()
                            .filter(|p| {
                                crate::recent::same_path(p, &destination)
                                    || std::fs::canonicalize(p).is_ok_and(|original| {
                                        std::fs::canonicalize(&destination)
                                            .is_ok_and(|to| original == to)
                                    })
                            })
                            .map(|_| baseline),
                    };
                    let text = to_write.to_string();
                    let outcome = format
                        .write_checked(&destination, &text, expected)
                        .map_err(|err| format!("{}\n{err}", destination.display()))?;
                    match outcome {
                        WriteOutcome::Saved(version) => Ok(SaveResult::Saved(Document {
                            path: Some(destination),
                            text,
                            format,
                            version,
                        })),
                        WriteOutcome::Conflict(version) => Ok(SaveResult::Conflict(version)),
                    }
                })
                .await
            }
            .await;
            let _ = this.update_in(cx, |editor, window, cx| {
                let activity = std::mem::replace(&mut editor.activity, Activity::Idle);
                match result {
                    Ok(SaveResult::Saved(saved)) => {
                        editor.buffer.external = None;
                        editor.buffer.dismissed = None;
                        let changed_path = editor.buffer.document.path != saved.path;
                        editor.buffer.document = saved;
                        if changed_path {
                            if let Some(path) = &editor.buffer.document.path {
                                editor.recent.record(path);
                            }
                            editor.set_language(
                                Language::detect(editor.buffer.document.path.as_deref()),
                                window,
                                cx,
                            );
                        }
                        // Serialize writes to the newly committed path, including after Save As.
                        if let Activity::Saving { next: Some(next) } = activity
                            && next != editor.buffer.document.text
                        {
                            editor.refresh(window, cx);
                            editor.save_snapshot(next, SaveMode::Current, after, window, cx);
                            return;
                        }
                        editor.refresh(window, cx);
                        if let Some(action) = after
                            && !editor.buffer.dirty
                        {
                            editor.proceed(action, window, cx);
                        }
                        return;
                    }
                    Ok(SaveResult::Conflict(version)) => {
                        let snapshot = match activity {
                            Activity::Saving { next: Some(latest) } => latest,
                            _ => snapshot,
                        };
                        editor.resolve_conflict(version, snapshot, after, window, cx);
                    }
                    Ok(SaveResult::Cancelled) => editor.focus_text(window, cx),
                    Err(reason) => {
                        editor.show_error("保存失败，请重试或另存为。", &reason, window, cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
