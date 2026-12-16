//! A window close is committed only after every modified tab has been handled.
use super::*;

impl Editor {
    pub(super) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(self.activity, Activity::Idle) {
            return false;
        }
        if !self.tabs.iter().any(|tab| tab.is_dirty(cx)) {
            return true;
        }
        self.finish_close(Closing::Window(Vec::new()), window, cx);
        false
    }

    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) || index >= self.tabs.len() {
            return;
        }
        if !self.tabs[index].is_dirty(cx) {
            self.remove_tab(index, window, cx);
            return;
        }
        self.switch_to(index, window, cx);
        self.prompt_close(Closing::Tab, window, cx);
    }

    pub(super) fn finish_close(
        &mut self,
        action: Closing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Closing::Window(discarded) = &action else {
            self.remove_tab(self.active, window, cx);
            return;
        };
        // Keep previously discarded buffers alive until the entire window closes.
        let next = (self.active..self.tabs.len())
            .chain(0..self.active)
            .find(|&i| {
                let tab = &self.tabs[i];
                tab.is_dirty(cx)
                    && !discarded.iter().any(|(id, text)| {
                        *id == tab.text.entity_id() && text == tab.text.read(cx).text()
                    })
            });
        if let Some(index) = next {
            self.switch_to(index, window, cx);
            self.prompt_close(action, window, cx);
        } else {
            window.remove_window();
        }
    }

    fn prompt_close(&mut self, mut action: Closing, window: &mut Window, cx: &mut Context<Self>) {
        self.activity = Activity::Prompt;
        let name = self.current().name();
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
                let tab = editor.current();
                let snapshot = tab.text.read(cx).text().clone();
                match choice {
                    Ok(0) => {
                        editor.save_snapshot(snapshot, SaveMode::Current, Some(action), window, cx)
                    }
                    Ok(1) => {
                        if let Closing::Window(discarded) = &mut action {
                            discarded.push((tab.text.entity_id(), snapshot));
                        }
                        editor.finish_close(action, window, cx);
                    }
                    _ => editor.focus_text(window, cx),
                }
            });
        })
        .detach();
    }
}
