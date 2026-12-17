//! Window settings use the same preferences as the Edit menu.
use super::*;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{dialog::DialogEntrance, radio::RadioGroup, switch::Switch};

impl Editor {
    pub(super) fn open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) || window.has_active_dialog(cx) {
            return;
        }
        // Restore the document selection on dismissal, even when opened from a menu.
        self.focus_text(window, cx);
        let editor = cx.entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            let state = editor.read(cx);
            let ui = state.ui;
            let compact = window.viewport_size().height < px(300.);
            let heading = |label: &'static str| div().text_sm().font_semibold().child(label);
            dialog
                .centered()
                .entrance(DialogEntrance::None)
                .w(px(408.))
                .p(if compact { px(10.) } else { px(20.) })
                .title(ui.settings())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(if compact { px(5.) } else { px(12.) })
                        .when(!compact, |body| body.pt_2().pb_1())
                        .child(heading(ui.ui_language()))
                        .child(
                            RadioGroup::horizontal("settings-language")
                                .flex_none()
                                .gap_6()
                                .children(UiLanguage::ALL.map(UiLanguage::name))
                                .selected_index(UiLanguage::ALL.iter().position(|lang| *lang == ui))
                                .on_change(window.listener_for(
                                    &editor,
                                    |editor, index, window, cx| {
                                        editor.set_ui_language(UiLanguage::ALL[*index], window, cx);
                                    },
                                )),
                        )
                        .child(
                            div()
                                .h(px(1.))
                                .when(!compact, |line| line.my_1())
                                .bg(cx.theme().border),
                        )
                        .child(heading(ui.code_editing()))
                        .child(
                            Switch::new("settings-auto-close")
                                .label(ui.auto_close())
                                .checked(state.settings.auto_close)
                                .on_change(window.listener_for(
                                    &editor,
                                    |editor, checked, window, cx| {
                                        editor.settings.auto_close = *checked;
                                        editor.apply_settings(window, cx);
                                    },
                                )),
                        )
                        .child(
                            Switch::new("settings-indent-guides")
                                .label(ui.indent_guides())
                                .checked(state.settings.indent_guides)
                                .on_change(window.listener_for(
                                    &editor,
                                    |editor, checked, window, cx| {
                                        editor.settings.indent_guides = *checked;
                                        editor.apply_settings(window, cx);
                                    },
                                )),
                        ),
                )
        });
    }

    fn set_ui_language(&mut self, ui: UiLanguage, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) || ui == self.ui {
            return;
        }
        self.ui = ui;
        gpui_kit::component::set_locale(ui.code());
        self.refresh(window, cx);
        window.refresh();
        if let Err(error) = ui.persist() {
            self.show_error(ui.preference_failed(), &error.to_string(), window, cx);
        }
    }
}
