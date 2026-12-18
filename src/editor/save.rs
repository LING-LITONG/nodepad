use super::*;
use crate::document::{WriteOutcome, path_keys};

enum SaveResult {
    Cancelled,
    Saved(Document),
    Conflict(Version),
}

impl Editor {
    pub(super) fn save(&mut self, mode: SaveMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().document.format.read_only() {
            return;
        }
        // Share the buffer at the moment of the request, excluding later edits.
        let snapshot = self.current().text.read(cx).text().clone();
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
        after: Option<Closing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ui = self.ui;
        let path = self.current().document.path.clone();
        let chooser = if mode == SaveMode::As || path.is_none() {
            let directory = path
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or_else(|| Path::new(""));
            Some(cx.prompt_for_new_path(
                directory,
                Some(self.current().filename().unwrap_or(ui.default_filename())),
            ))
        } else {
            if mode == SaveMode::Current
                && self.current().save_format == self.current().document.format
                && snapshot == self.current().document.text
                && self.current().external.is_none()
                && self.current().dismissed.is_none()
            {
                if let Some(action) = after
                    && !self.is_dirty(cx)
                {
                    self.finish_close(action, window, cx);
                } else {
                    self.check_disk(window, cx);
                }
                return;
            }
            None
        };
        self.activity = Activity::Saving { next: None };
        cx.notify();
        let choosing = chooser.is_some();
        let other_paths: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| choosing && *i != self.active)
            .filter_map(|(_, tab)| tab.document.path.clone())
            .collect();
        let format = self.current().save_format;
        let read_as = if self.current().document.format.encoding != format.encoding {
            Some(format.encoding.without_bom())
        } else {
            self.current().document.read_as
        };
        let baseline = self.current().document.version;
        cx.spawn_in(window, async move |this, cx| {
            let result: Result<SaveResult, String> = async {
                let destination = match chooser {
                    Some(choice) => choice
                        .await
                        .map_err(|_| ui.save_picker_failed().to_owned())?
                        .map_err(|err| err.to_string())?,
                    None => path.clone(),
                };
                let Some(destination) = destination else {
                    return Ok(SaveResult::Cancelled);
                };
                let to_write = snapshot.clone();
                cx.background_spawn(async move {
                    let destination_keys: Vec<_> = if choosing {
                        path_keys(&destination).collect()
                    } else {
                        Vec::new()
                    };
                    let same_destination =
                        |p: &PathBuf| path_keys(p).any(|key| destination_keys.contains(&key));
                    if other_paths.iter().any(same_destination) {
                        return Err(ui.already_open().into());
                    }
                    // Save As to the current file must not bypass the conflict check.
                    let expected = match mode {
                        SaveMode::Confirmed(version) => Some(version),
                        SaveMode::Current => Some(baseline),
                        SaveMode::As => path
                            .as_ref()
                            .filter(|p| same_destination(p))
                            .map(|_| baseline),
                    };
                    let text = to_write.to_string();
                    let outcome = format
                        .write_checked(&destination, &text, expected)
                        .map_err(|err| {
                            format!("{}\n{}", destination.display(), ui.io_error(&err))
                        })?;
                    match outcome {
                        WriteOutcome::Saved(version) => Ok(SaveResult::Saved(Document {
                            path: Some(destination),
                            text,
                            format,
                            read_as,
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
                        let tab = &mut editor.tabs[editor.active];
                        tab.external = None;
                        tab.dismissed = None;
                        let changed_path = tab.document.path != saved.path;
                        tab.document = saved;
                        editor.placeholder = false;
                        if changed_path {
                            if let Some(path) = &tab.document.path {
                                editor.recent.record(path);
                            }
                            editor.set_language(
                                Language::detect(editor.current().document.path.as_deref()),
                                window,
                                cx,
                            );
                        }
                        // Serialize writes to the newly committed path, including after Save As.
                        if let Activity::Saving { next: Some(next) } = activity
                            && next != editor.current().document.text
                        {
                            editor.refresh(window, cx);
                            editor.save_snapshot(next, SaveMode::Current, after, window, cx);
                            return;
                        }
                        editor.refresh(window, cx);
                        if let Some(action) = after
                            && !editor.current().dirty
                        {
                            editor.finish_close(action, window, cx);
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
                    Err(reason) => editor.show_error(ui.save_failed(), &reason, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
