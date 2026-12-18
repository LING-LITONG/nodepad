//! Window layout is shared across tabs. Focus mode only masks the saved layout.
use super::*;
use crate::settings::Toolbar;
use gpui_kit::{
    Anchor, Focusable, Hsla,
    base::TestSupportExt as _,
    component::{
        input::{GutterStyle, Replace, Search},
        menu::{DropdownMenu, PopupMenu},
    },
};

mod toolbar;
mod tree;

pub(super) fn accent(cx: &App) -> Hsla {
    cx.theme().caret
}

pub(super) fn surface(cx: &App) -> Hsla {
    cx.theme().muted
}

pub(super) fn divider(cx: &App) -> gpui_kit::Div {
    div()
        .w(px(1.))
        .h(px(14.))
        .mx_1()
        .flex_shrink_0()
        .bg(cx.theme().border)
}

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum ViewAction {
    Toolbar(Toolbar),
    Tool(&'static str),
    ResetTools,
    Tabs,
    Status,
    Numbers,
    Tree,
    Focus,
    Spaces,
    Wrap,
    OpenAs(Encoding),
    ReloadAs(Option<Encoding>),
    SaveFormat(Format),
    Syntax(Language),
}

impl Editor {
    pub(super) fn toolbar(&self) -> Toolbar {
        if self.focus_mode {
            Toolbar::Hidden
        } else {
            self.settings.layout.toolbar
        }
    }

    pub(super) fn change_layout(
        &mut self,
        action: &ViewAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) || window.has_active_dialog(cx) {
            return;
        }
        self.focus_text(window, cx);
        let layout = &mut self.settings.layout;
        match *action {
            ViewAction::Toolbar(mode) => {
                self.focus_mode = false;
                layout.toolbar = mode;
            }
            ViewAction::Tool(id) => {
                if layout.hidden_tools.iter().any(|s| s == id) {
                    layout.hidden_tools.retain(|s| s != id);
                } else {
                    layout.hidden_tools.push(id.to_owned());
                }
            }
            ViewAction::ResetTools => layout.hidden_tools.clear(),
            ViewAction::Tabs => layout.hide_tabs = !layout.hide_tabs,
            ViewAction::Status => layout.hide_status = !layout.hide_status,
            ViewAction::Tree => {
                layout.file_tree = !layout.file_tree;
                if layout.file_tree {
                    self.appearance_open = false;
                }
            }
            ViewAction::Numbers => {
                layout.hide_numbers = !layout.hide_numbers;
                for tab in &self.tabs {
                    tab.text.update(cx, |state, cx| {
                        state.set_line_number(!layout.hide_numbers, window, cx)
                    });
                }
            }
            ViewAction::Focus => {
                self.focus_mode = !self.focus_mode;
                self.appearance_open = false;
                self.tab_scroll.scroll_to_item(self.active);
                cx.notify();
                return;
            }
            ViewAction::Spaces => {
                return self.change_view(|v| v.show_spaces = !v.show_spaces, window, cx);
            }
            ViewAction::Wrap => {
                return self.set_word_wrap(!self.word_wrap(), window, cx);
            }
            ViewAction::Syntax(language) => return self.set_language(language, window, cx),
            ViewAction::OpenAs(encoding) => return self.choose_file_as(Some(encoding), window, cx),
            ViewAction::ReloadAs(encoding) => return self.reload_as(encoding, window, cx),
            ViewAction::SaveFormat(format) => {
                if !self.current().document.format.read_only()
                    && format != self.current().save_format
                {
                    self.tabs[self.active].save_format = format;
                    self.placeholder = false;
                    self.refresh(window, cx);
                }
                return;
            }
        }
        self.tab_scroll.scroll_to_item(self.active);
        self.save_settings(window, cx);
    }

    pub(super) fn gutter(&self, cx: &App) -> GutterStyle {
        GutterStyle::default()
            .with_gap(px(if self.settings.layout.hide_numbers {
                0.
            } else {
                18.
            }))
            .with_line_number_font_size(px(self.settings.appearance.font_size as f32 * 0.9))
            .with_line_number_color(cx.global::<themes::Colors>().line_number)
            .with_active_line_number_color(accent(cx))
    }

    fn view_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = self.ui;
        let layout = self.settings.layout.clone();
        let focus = self.current().text.read(cx).focus_handle(cx);
        let focused = self.focus_mode;
        let wrap = self.word_wrap();
        let wrap_label = self.wrap_label();
        menu_button("view-menu", ui.view()).dropdown_menu_with_anchor(
            Anchor::TopLeft,
            move |menu, window, cx| {
                let mode = layout.toolbar;
                let hidden = layout.hidden_tools.clone();
                let sub_focus = focus.clone();
                let custom_focus = focus.clone();
                menu.action_context(focus.clone())
                    .min_w(px(188.))
                    .scrollable(true)
                    .max_h(window.viewport_size().height - px(54.))
                    .submenu(ui.toolbar(), window, cx, move |menu, _, _| {
                        let mut menu = menu.action_context(sub_focus.clone()).min_w(px(118.));
                        for (name, value) in [
                            (ui.full(), Toolbar::Full),
                            (ui.compact(), Toolbar::Compact),
                            (ui.hidden(), Toolbar::Hidden),
                        ] {
                            menu = menu.menu_with_check(
                                name,
                                mode == value,
                                Box::new(ViewAction::Toolbar(value)),
                            );
                        }
                        menu
                    })
                    .menu_with_check_and_disabled(
                        ui.show_tabs(),
                        !layout.hide_tabs && !focused,
                        Box::new(ViewAction::Tabs),
                        focused,
                    )
                    .menu_with_check_and_disabled(
                        ui.show_status(),
                        !layout.hide_status && !focused,
                        Box::new(ViewAction::Status),
                        focused,
                    )
                    .menu_with_check(
                        ui.show_numbers(),
                        !layout.hide_numbers,
                        Box::new(ViewAction::Numbers),
                    )
                    .menu_with_check_and_disabled(
                        ui.show_tree(),
                        layout.file_tree && !focused,
                        Box::new(ViewAction::Tree),
                        focused,
                    )
                    .menu_with_check(wrap_label, wrap, Box::new(ViewAction::Wrap))
                    .separator()
                    .menu_with_check(
                        if focused {
                            ui.exit_focus()
                        } else {
                            ui.focus_mode()
                        },
                        focused,
                        Box::new(ViewAction::Focus),
                    )
                    .menu(ui.appearance_title(), Box::new(ToggleAppearance))
                    .submenu(ui.customize(), window, cx, move |menu, window, _| {
                        toolbar::customize(
                            menu.action_context(custom_focus.clone()),
                            ui,
                            &hidden,
                            mode,
                            window,
                        )
                    })
            },
        )
    }

    pub(super) fn syntax_choices(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let ui = self.ui;
        let selected = self.current().language;
        let focus = self.current().text.read(cx).focus_handle(cx);
        move |menu, window, _| {
            let mut menu = menu
                .action_context(focus.clone())
                .scrollable(true)
                .min_w(px(160.))
                .max_h((window.viewport_size().height - px(88.)).min(px(360.)));
            for &lang in language::LANGUAGES {
                menu = menu.menu_with_check(
                    lang.label(ui),
                    lang == selected,
                    Box::new(ViewAction::Syntax(lang)),
                );
            }
            menu
        }
    }

    pub(super) fn endings_choices(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let focus = self.current().text.read(cx).focus_handle(cx);
        let format = self.current().save_format;
        move |menu, _, _| {
            let mut menu = menu.action_context(focus.clone()).min_w(px(128.));
            for (endings, label) in [(Endings::Lf, "LF"), (Endings::CrLf, "CRLF")] {
                menu = menu.menu_with_check_and_disabled(
                    label,
                    format.endings == endings,
                    Box::new(ViewAction::SaveFormat(Format { endings, ..format })),
                    format.read_only(),
                );
            }
            menu
        }
    }

    pub(super) fn encoding_choices(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let focus = self.current().text.read(cx).focus_handle(cx);
        let format = self.current().save_format;
        let has_path = self.current().document.path.is_some();
        let endings = self.endings_choices(cx);
        let ui = self.ui;
        move |menu, window, cx| {
            let height = window.viewport_size().height - px(56.);
            let mut menu = menu
                .action_context(focus.clone())
                .min_w(px(206.))
                .scrollable(true)
                .max_h(height);
            for reopen in [false, true] {
                if reopen && !has_path {
                    continue;
                }
                let label = if reopen { ui.reload_as() } else { ui.open_as() };
                let sub_focus = focus.clone();
                menu = menu.submenu(label, window, cx, move |menu, _, _| {
                    let mut menu = menu
                        .action_context(sub_focus.clone())
                        .min_w(px(148.))
                        .scrollable(true)
                        .max_h(height);
                    if reopen {
                        menu =
                            menu.menu(ui.detect_encoding(), Box::new(ViewAction::ReloadAs(None)));
                    }
                    for encoding in Encoding::READ {
                        let action = if reopen {
                            ViewAction::ReloadAs(Some(encoding))
                        } else {
                            ViewAction::OpenAs(encoding)
                        };
                        menu = menu.menu(encoding.label(), Box::new(action));
                    }
                    menu
                });
            }
            menu = menu
                .submenu(ui.line_endings(), window, cx, endings.clone())
                .separator()
                .label(ui.save_encoding());
            for encoding in Encoding::WRITE {
                menu = menu.menu_with_check_and_disabled(
                    encoding.label(),
                    format.encoding == encoding,
                    Box::new(ViewAction::SaveFormat(Format { encoding, ..format })),
                    format.read_only(),
                );
            }
            menu
        }
    }

    fn search_options(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let ui = self.ui;
        let focus = self.current().text.read(cx).focus_handle(cx);
        let locked = self.current().document.format.read_only();
        move |menu, _, _| {
            menu.action_context(focus.clone())
                .min_w(px(176.))
                .menu(ui.find(), Box::new(Search))
                .menu_with_disabled(ui.replace(), Box::new(Replace), locked)
                .separator()
                .menu(ui.go_to_line(), Box::new(GoToLine))
        }
    }

    fn tools_options(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let ui = self.ui;
        let tab = self.current();
        let focus = tab.text.read(cx).focus_handle(cx);
        let locked = tab.document.format.read_only();
        let no_comment = locked || tab.language.line_comment().is_none();
        let spaces = self.settings.appearance.show_spaces;
        move |menu, window, _| {
            menu.action_context(focus.clone())
                .min_w(px(215.))
                .scrollable(true)
                .max_h(window.viewport_size().height - px(55.))
                .menu_with_disabled(
                    ui.toggle_comment(),
                    Box::new(LineAction::Comment),
                    no_comment,
                )
                .menu_with_disabled(ui.indent_lines(), Box::new(LineAction::Indent), locked)
                .menu_with_disabled(ui.outdent_lines(), Box::new(LineAction::Outdent), locked)
                .separator()
                .menu_with_check(ui.show_spaces(), spaces, Box::new(ViewAction::Spaces))
                .menu(ui.zoom_in(), Box::new(Zoom::In))
                .menu(ui.zoom_out(), Box::new(Zoom::Out))
                .menu(ui.zoom_reset(), Box::new(Zoom::Reset))
        }
    }

    fn help_options(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + Clone + use<> {
        let ui = self.ui;
        let focus = self.current().text.read(cx).focus_handle(cx);
        move |menu, window, _| {
            menu.action_context(focus.clone())
                .min_w(px(200.))
                .scrollable(true)
                .max_h(window.viewport_size().height - px(55.))
                .label(concat!("Nodepad  ", env!("CARGO_PKG_VERSION")))
                .label(ui.shortcuts())
                .menu(ui.open(), Box::new(OpenFile))
                .menu(ui.find(), Box::new(Search))
                .menu(ui.go_to_line(), Box::new(GoToLine))
                .menu(ui.appearance_title(), Box::new(ToggleAppearance))
                .menu(ui.focus_mode(), Box::new(ViewAction::Focus))
        }
    }

    fn overflow_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = self.ui;
        let search = self.search_options(cx);
        let tools = self.tools_options(cx);
        let help = self.help_options(cx);
        let syntax = self.syntax_choices(cx);
        let encoding = self.encoding_choices(cx);
        let focus = self.current().text.read(cx).focus_handle(cx);
        Button::new("more-menu")
            .ghost()
            .small()
            .compact()
            .icon(IconName::Ellipsis)
            .accessibility_label(ui.more())
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
                menu.action_context(focus.clone())
                    .scrollable(true)
                    .min_w(px(134.))
                    .max_h(window.viewport_size().height - px(48.))
                    .submenu(ui.search(), window, cx, search.clone())
                    .submenu(ui.encoding(), window, cx, encoding.clone())
                    .submenu(ui.language(), window, cx, syntax.clone())
                    .submenu(ui.tools(), window, cx, tools.clone())
                    .menu(ui.settings_menu(), Box::new(OpenSettings))
                    .submenu(ui.help(), window, cx, help.clone())
            })
    }

    pub(super) fn menu_bar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = self.ui;
        let width = window.viewport_size().width;
        let compact = self.toolbar() == Toolbar::Compact;
        // Reserve room for the native controls and a draggable gap, including
        // the wider English labels in the Windows fallback font.
        let wide = width
            >= px(match (ui, compact) {
                (UiLanguage::Chinese, true) => 786.,
                (UiLanguage::Chinese, false) => 628.,
                (UiLanguage::English, true) => 962.,
                (UiLanguage::English, false) => 788.,
            });
        let show_logo = width >= px(425.);
        let show_tools = compact && width >= px(518.);
        let focus = self.current().text.read(cx).focus_handle(cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .min_w_0()
            .pr_1()
            .when(show_logo, |row| {
                row.child(
                    gpui_kit::svg()
                        .path("nodepad.svg")
                        .size(px(18.))
                        .mr_2()
                        .flex_shrink_0()
                        .text_color(accent(cx)),
                )
            })
            .child(self.file_menu(cx))
            .child(self.edit_menu(cx))
            .when(wide, |row| {
                row.child(
                    menu_button("search-menu", ui.search())
                        .dropdown_menu_with_anchor(Anchor::TopLeft, self.search_options(cx)),
                )
            })
            .child(self.view_menu(cx))
            .when(wide, |row| {
                row.child(
                    menu_button("encoding-menu", ui.encoding())
                        .dropdown_menu_with_anchor(Anchor::TopLeft, self.encoding_choices(cx)),
                )
                .child(
                    menu_button("syntax-menu", ui.language())
                        .dropdown_menu_with_anchor(Anchor::TopLeft, self.syntax_choices(cx)),
                )
                .child(
                    menu_button("tools-menu", ui.tools())
                        .dropdown_menu_with_anchor(Anchor::TopLeft, self.tools_options(cx)),
                )
                .child(
                    menu_button("settings-menu", ui.settings()).dropdown_menu_with_anchor(
                        Anchor::TopLeft,
                        move |menu, _, _| {
                            menu.action_context(focus.clone())
                                .min_w(px(180.))
                                .menu(ui.settings_menu(), Box::new(OpenSettings))
                                .menu(ui.appearance_title(), Box::new(ToggleAppearance))
                        },
                    ),
                )
                .child(
                    menu_button("help-menu", ui.help())
                        .dropdown_menu_with_anchor(Anchor::TopLeft, self.help_options(cx)),
                )
            })
            .when(!wide, |row| row.child(self.overflow_menu(cx)))
            .when(show_tools, |row| {
                row.child(divider(cx)).child(self.tool_buttons(true, cx))
            })
            .when(compact && !show_tools, |row| {
                row.children(self.small_save(cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_center()
                    .text_sm()
                    .when(!compact && width >= px(828.), |title| {
                        title.child(self.label())
                    }),
            )
            .child(div().occlude().child(self.appearance_button(cx)))
    }
}

fn menu_button(id: &'static str, name: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .compact()
        .px(px(8.))
        .label(name)
}
