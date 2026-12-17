use super::*;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::{
    Anchor,
    component::{
        Disableable, Selectable,
        checkbox::Checkbox,
        menu::{DropdownMenu, PopupMenuItem},
    },
};

impl Editor {
    pub(in crate::editor) fn appearance_button(&self, cx: &Context<Self>) -> Button {
        Button::new("appearance")
            .ghost()
            .small()
            .compact()
            .icon(IconName::Palette)
            .accessibility_label(self.ui.appearance())
            .selected(self.appearance_open)
            .tooltip(format!("{}  Ctrl+,", self.ui.appearance_title()))
            .on_click(cx.listener(|editor, _, window, cx| editor.toggle_appearance(window, cx)))
    }

    fn font_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = self.ui;
        let handle = cx.weak_entity();
        let selected = self
            .settings
            .appearance
            .font
            .clone()
            .filter(|name| name.as_str() == self.code_font.as_ref());
        let label = selected
            .clone()
            .unwrap_or_else(|| format!("{} · {}", ui.automatic(), self.code_font));
        Button::new("font-menu")
            .small()
            .w_full()
            .dropdown_caret(true)
            .child(div().min_w_0().truncate().child(label))
            .tooltip(format!("{} · {}", self.code_font, ui.font_hint()))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let mut menu = menu
                    .min_w(px(214.))
                    .max_h(window.viewport_size().height - px(58.))
                    .scrollable(true);
                // Enumerating all installed families is only needed when the picker opens.
                let choices = crate::code_font::choices(cx);
                for name in std::iter::once(None).chain(choices.into_iter().map(Some)) {
                    let handle = handle.clone();
                    let label = name.clone().unwrap_or_else(|| ui.automatic().to_owned());
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(name == selected)
                            .on_click(move |_, window, cx| {
                                let _ = handle.update(cx, |editor, cx| {
                                    editor.change_view(|view| view.font = name.clone(), window, cx);
                                    editor.focus_text(window, cx);
                                });
                            }),
                    );
                }
                menu
            })
    }

    pub(in crate::editor) fn appearance_panel(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = self.ui;
        let theme = cx.theme();
        let view = &self.settings.appearance;
        let compact = window.viewport_size().width < px(620.);
        let heading = |name: &'static str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(name)
        };
        let section = |name: &'static str| {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap_1()
                .child(heading(name))
        };
        let row = || div().flex().items_center().gap_1().flex_shrink_0();
        let option = |id: &'static str, label: &'static str, active| {
            Button::new(id)
                .small()
                .compact()
                .flex_1()
                .label(label)
                .aria_selected(active)
                .when(active, |b| b.primary())
        };
        let modes = [
            ("theme-system", ui.system(), ColorMode::System),
            ("theme-light", ui.light(), ColorMode::Light),
            ("theme-dark", ui.dark(), ColorMode::Dark),
        ];
        let palettes = [
            ("palette-classic", ui.classic(), Palette::Classic),
            ("palette-lagoon", ui.lagoon(), Palette::Lagoon),
            ("palette-dusk", ui.dusk(), Palette::Dusk),
        ];
        let widths = [
            ("tab-auto", ui.automatic(), 0),
            ("tab-2", "2", 2),
            ("tab-4", "4", 4),
            ("tab-8", "8", 8),
        ];
        let zoom = |id: &'static str, label: String, tip: &'static str, action: Zoom| {
            Button::new(id)
                .label(label)
                .tooltip(tip)
                .small()
                .disabled(match action {
                    Zoom::Out => view.font_size == *SIZES.start(),
                    Zoom::In => view.font_size == *SIZES.end(),
                    Zoom::Reset => false,
                })
                .on_click(
                    cx.listener(move |editor, _, window, cx| editor.zoom(&action, window, cx)),
                )
        };
        let checkbox = |id: &'static str,
                        label: &'static str,
                        active: bool,
                        set: fn(&mut Appearance, bool)| {
            Checkbox::new(id)
                .label(label)
                .small()
                .checked(active)
                .on_click(cx.listener(move |editor, checked: &bool, window, cx| {
                    editor.change_view(|v| set(v, *checked), window, cx);
                }))
        };
        let header = row()
            .justify_between()
            .h(px(39.))
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(ui.appearance_title()),
            )
            .child(
                Button::new("close-appearance")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::X))
                    .tooltip(ui.close_panel())
                    .on_click(
                        cx.listener(|editor, _, window, cx| editor.toggle_appearance(window, cx)),
                    ),
            );
        let content = div()
            .id("appearance-options")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .p_3()
                    .gap_3()
                    .child(section(ui.theme()).child(row().children(modes.map(
                        |(id, label, mode)| {
                            option(id, label, view.theme == mode).on_click(cx.listener(
                                move |editor, _, window, cx| {
                                    editor.change_view(|v| v.theme = mode, window, cx)
                                },
                            ))
                        },
                    ))))
                    .child(section(ui.palette()).child(row().children(palettes.map(
                        |(id, label, palette)| {
                            option(id, label, view.palette == palette).on_click(cx.listener(
                                move |editor, _, window, cx| {
                                    editor.change_view(|v| v.palette = palette, window, cx)
                                },
                            ))
                        },
                    ))))
                    .child(section(ui.code_font()).child(self.font_button(cx)))
                    .child(
                        row()
                            .justify_between()
                            .child(heading(ui.font_size()))
                            .child(
                                row()
                                    .child(zoom("zoom-out", "−".into(), ui.zoom_out(), Zoom::Out))
                                    .child(zoom(
                                        "zoom-reset",
                                        format!("{} px", view.font_size),
                                        ui.zoom_reset(),
                                        Zoom::Reset,
                                    ))
                                    .child(zoom("zoom-in", "+".into(), ui.zoom_in(), Zoom::In)),
                            ),
                    )
                    .child(section(ui.tab_width()).child(row().children(widths.map(
                        |(id, label, width)| {
                            option(id, label, view.tab_width == width).on_click(cx.listener(
                                move |editor, _, window, cx| {
                                    editor.change_view(|v| v.tab_width = width, window, cx)
                                },
                            ))
                        },
                    ))))
                    .child(div().bg(theme.border).h(px(1.)).w_full())
                    .child(checkbox(
                        "soft-wrap",
                        ui.soft_wrap(),
                        view.soft_wrap,
                        |v, on| v.soft_wrap = on,
                    ))
                    .child(checkbox(
                        "show-spaces",
                        ui.show_spaces(),
                        view.show_spaces,
                        |v, on| v.show_spaces = on,
                    ))
                    .child(checkbox(
                        "show-endings",
                        ui.show_endings(),
                        view.show_endings,
                        |v, on| v.show_endings = on,
                    )),
            );
        div()
            .id("appearance-panel")
            .aria_label(ui.appearance_title())
            .test_support()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .bg(theme.background)
            .border_l_1()
            .border_color(theme.border)
            .w(px(252.))
            .h_full()
            .when(compact, |panel| {
                panel.absolute().right_0().top_0().occlude().shadow_lg()
            })
            .child(header)
            .child(content)
    }
}
