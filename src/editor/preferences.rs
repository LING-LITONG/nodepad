//! Window settings use the same preferences as the Edit menu.
use super::*;
use gpui_kit::{
    Axis,
    base::{Radio, RadioGroup, StyledExt, Switch, TestSupportExt as _, spring},
    component::dialog::DialogEntrance,
};

// Short windows need less vertical padding. Narrow ones need room for English labels.
const COMPACT_HEIGHT: f32 = 350.;
const NARROW_WIDTH: f32 = 410.;

use super::chrome::accent;

fn language_choices(
    editor: &Entity<Editor>,
    ui: UiLanguage,
    window: &Window,
    cx: &App,
) -> RadioGroup {
    let compact = window.viewport_size().height < px(COMPACT_HEIGHT);
    let show_mark = !compact && window.viewport_size().width >= px(NARROW_WIDTH);
    let accent = accent(cx);
    let theme = cx.theme();
    let choices = UiLanguage::ALL
        .into_iter()
        .enumerate()
        .map(|(index, language)| {
            let selected = ui == language;
            let handle = editor.downgrade();
            let mark_color = if selected {
                accent
            } else {
                theme.muted_foreground
            };
            let mark = match language {
                UiLanguage::Chinese => "文",
                UiLanguage::English => "Aa",
            };
            Radio::new(language.name())
                .set_position(index + 1, UiLanguage::ALL.len())
                .accessibility_label(language.name())
                .checked(selected)
                .flex_1()
                .flex()
                .items_center()
                .h(if compact { px(30.) } else { px(54.) })
                .px(if show_mark { px(10.) } else { px(12.) })
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .cursor_pointer()
                .text_sm()
                .when(!selected, |option| option.hover(|s| s.bg(theme.muted)))
                .when(selected, |option| {
                    option
                        .bg(accent.opacity(0.08))
                        .border_color(accent)
                        .text_color(accent)
                        .font_semibold()
                })
                .focus_visible(|s| s.bg(accent.opacity(0.16)).border_color(accent))
                .when(show_mark, |option| {
                    option.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_8()
                            .flex_shrink_0()
                            .rounded_md()
                            .bg(mark_color.opacity(0.10))
                            .text_color(mark_color)
                            .whitespace_nowrap()
                            .text_base()
                            .font_semibold()
                            .child(mark),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .when(show_mark, |label| label.pl_2())
                        .child(language.name()),
                )
                .when(selected, |option| {
                    option.child(Icon::new(IconName::Check).size_4())
                })
                .on_change(move |_, _, window, cx| {
                    let _ = handle.update(cx, |editor, cx| {
                        editor.set_ui_language(language, window, cx)
                    });
                })
        });
    RadioGroup::new("settings-language")
        .axis(Axis::Horizontal)
        .aria_label(ui.ui_language())
        .flex()
        .gap_2()
        .children(choices)
}

fn preference_row(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    checked: bool,
    window: &mut Window,
    cx: &mut App,
) -> Switch {
    let compact = window.viewport_size().height < px(COMPACT_HEIGHT);
    let narrow = window.viewport_size().width < px(NARROW_WIDTH);
    let offset = spring(
        id,
        if checked { px(16.) } else { px(0.) },
        cx.theme().motion_tokens().spring_move,
        window,
        cx,
    );
    let accent = accent(cx);
    let theme = cx.theme();
    Switch::new(id)
        .accessibility_label(label)
        .checked(checked)
        .flex()
        .items_center()
        .gap_2()
        .px(if narrow { px(4.) } else { px(8.) })
        .h(if compact { px(28.) } else { px(46.) })
        .text_size(if narrow { px(13.) } else { px(14.) })
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(theme.muted))
        .border_1()
        .border_color(theme.transparent)
        .focus_visible(|s| s.bg(accent.opacity(0.09)).border_color(accent))
        .when(!narrow, |row| {
            row.child(Icon::new(icon).size_4().text_color(theme.muted_foreground))
        })
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            div()
                .id("switch-track")
                .test_support()
                .flex()
                .flex_shrink_0()
                .rounded_full()
                .p(px(2.))
                .w(px(36.))
                .h(px(20.))
                .bg(if checked { accent } else { theme.switch })
                .child(
                    div()
                        .ml(offset)
                        .size_4()
                        .rounded_full()
                        .bg(if checked {
                            cx.global::<themes::Colors>().on_accent
                        } else {
                            theme.switch_thumb
                        })
                        .shadow_sm(),
                ),
        )
}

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
            let auto_close = state.settings.auto_close;
            let guides = state.settings.indent_guides;
            let compact = window.viewport_size().height < px(COMPACT_HEIGHT);
            let pairs = preference_row(
                "settings-auto-close",
                IconName::Braces,
                ui.auto_close(),
                auto_close,
                window,
                cx,
            );
            let indent = preference_row(
                "settings-indent-guides",
                IconName::ListIndentIncrease,
                ui.indent_guides(),
                guides,
                window,
                cx,
            );
            let heading = |label: &'static str| {
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().muted_foreground)
                    .child(label)
            };
            let pairs_editor = editor.downgrade();
            let guides_editor = editor.downgrade();
            dialog
                .centered()
                .entrance(DialogEntrance::None)
                .w(px(432.))
                .p(if compact { px(10.) } else { px(22.) })
                .title(ui.settings())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .when(!compact, |body| body.pt_3())
                        .child(heading(ui.ui_language()).mb(if compact { px(3.) } else { px(10.) }))
                        .child(language_choices(&editor, ui, window, cx))
                        .child(
                            div()
                                .h(px(1.))
                                .my(if compact { px(4.) } else { px(20.) })
                                .bg(cx.theme().border),
                        )
                        .child(heading(ui.code_editing()).when(!compact, |label| label.mb_1()))
                        .child(pairs.on_change(move |checked, _, window, cx| {
                            let _ = pairs_editor.update(cx, |editor, cx| {
                                editor.settings.auto_close = checked;
                                editor.apply_settings(window, cx);
                            });
                        }))
                        .child(indent.on_change(move |checked, _, window, cx| {
                            let _ = guides_editor.update(cx, |editor, cx| {
                                editor.settings.indent_guides = checked;
                                editor.apply_settings(window, cx);
                            });
                        })),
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
