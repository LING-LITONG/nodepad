//! Tabs keep their editor entity alive while another file is visible.
use super::*;
use gpui_kit::base::{StyledExt, TestSupportExt as _};
use gpui_kit::{
    Anchor, EntityId, MouseButton,
    component::{
        menu::{DropdownMenu, PopupMenuItem},
        tooltip::Tooltip,
    },
};

impl Buffer {
    pub(super) fn file_icon(&self, cx: &App) -> gpui_kit::AnyElement {
        if self.document.format.read_only() {
            return Icon::new(IconName::Lock).size_4().into_any_element();
        }
        let icons = &cx.global::<themes::Colors>().icons;
        let (symbol, color) = match self.language.id {
            "javascript" | "typescript" => {
                let js = self.language.id == "javascript";
                return div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size_4()
                    .rounded(px(2.))
                    .bg(if js {
                        icons.javascript
                    } else {
                        icons.typescript
                    })
                    .text_color(if js {
                        icons.javascript_text
                    } else {
                        icons.typescript_text
                    })
                    .text_size(px(10.))
                    .font_bold()
                    .child(if js { "JS" } else { "TS" })
                    .into_any_element();
            }
            "html" | "xml" => ("<>", icons.markup),
            "json" => ("{}", icons.json),
            "css" => ("#", icons.css),
            "rust" => ("rs", icons.rust),
            "cpp" => ("C+", icons.cpp),
            "python" => ("py", icons.python),
            "c" => ("C", icons.cpp),
            "markdown" => ("M", icons.markdown),
            _ => {
                return Icon::new(if self.language == PLAIN {
                    IconName::FileText
                } else {
                    IconName::FileCode
                })
                .size_4()
                .text_color(chrome::accent(cx))
                .into_any_element();
            }
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .w(px(19.))
            .flex_shrink_0()
            .whitespace_nowrap()
            .text_size(px(14.))
            .text_color(color)
            .font_semibold()
            .child(symbol)
            .into_any_element()
    }

    pub(super) fn file_warning(&self, warning: &str) -> String {
        match &self.document.path {
            Some(path) => format!("{warning}\n{}", path.display()),
            None => warning.to_owned(),
        }
    }

    pub(super) fn filename(&self) -> Option<&str> {
        self.document.path.as_deref()?.file_name()?.to_str()
    }

    pub(super) fn name(&self, ui: UiLanguage) -> String {
        match (self.filename(), self.untitled) {
            (Some(name), _) => name.to_owned(),
            (None, 1) => ui.untitled().to_owned(),
            (None, n) => format!("{} {n}", ui.untitled()),
        }
    }

    pub(super) fn label(&self, ui: UiLanguage) -> String {
        let name = self.name(ui);
        if self.document.format.read_only() {
            ui.read_only_title(&name)
        } else if self.dirty {
            format!("{name} *")
        } else {
            name
        }
    }

    pub(super) fn is_dirty(&self, cx: &App) -> bool {
        self.save_format != self.document.format
            || self.text.read(cx).text() != self.document.text.as_str()
    }
}

impl Editor {
    pub(super) fn switch_to(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) || index >= self.tabs.len() {
            return;
        }
        self.active = index;
        self.jump = None;
        self.startup_error = None;
        self.focus_text(window, cx);
        self.refresh(window, cx);
        self.check_disk(window, cx);
    }

    pub(super) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        let mut tab = Buffer::new(Document::default(), &self.settings, window, cx);
        tab.untitled = self
            .tabs
            .iter()
            .filter(|t| t.document.path.is_none())
            .map(|t| t.untitled)
            .max()
            .unwrap_or_default()
            + 1;
        self.placeholder = false;
        self.tabs.push(tab);
        self.switch_to(self.tabs.len() - 1, window, cx);
    }

    pub(super) fn remove_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.tabs
                .push(Buffer::new(Document::default(), &self.settings, window, cx));
            self.placeholder = true;
        }
        let next = if index < self.active {
            self.active - 1
        } else {
            self.active.min(self.tabs.len() - 1)
        };
        self.switch_to(next, window, cx);
    }
}

#[derive(Clone)]
struct TabDrag {
    id: EntityId,
    label: String,
}

impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1()
            .max_w(px(200.))
            .truncate()
            .rounded_md()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .text_sm()
            .child(self.label.clone())
    }
}

impl Editor {
    fn reorder(&mut self, id: EntityId, target: usize, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) || target >= self.tabs.len() {
            return;
        }
        let Some(from) = self.tabs.iter().position(|tab| tab.text.entity_id() == id) else {
            return;
        };
        if from == target {
            return;
        }
        let selected = self.current().text.entity_id();
        let moved = self.tabs.remove(from);
        self.tabs.insert(target, moved);
        self.active = self
            .tabs
            .iter()
            .position(|tab| tab.text.entity_id() == selected)
            .unwrap();
        self.tab_scroll.scroll_to_item(self.active);
        cx.notify();
    }

    fn tab(&self, index: usize, tab: &Buffer, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let active = self.active == index;
        let id = tab.text.entity_id();
        let label = tab.name(self.ui);
        let tooltip = tab
            .document
            .path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| label.clone());
        let accent = chrome::accent(cx);
        div()
            .id(("tab", id))
            .role(gpui_kit::Role::Tab)
            .aria_selected(active)
            .aria_label(tab.label(self.ui))
            .test_support()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h_full()
            .min_w(px(128.))
            .max_w(px(204.))
            .pl_3()
            .pr_1()
            .gap_2()
            .cursor_pointer()
            .text_sm()
            .border_r_1()
            .border_b_1()
            .border_color(theme.border)
            .text_color(theme.foreground.opacity(0.88))
            .when(active, |row| {
                row.bg(theme.background)
                    .border_b_0()
                    .rounded_t_md()
                    .overflow_hidden()
                    .text_color(theme.foreground)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w_full()
                            .h(px(3.))
                            .bg(accent),
                    )
            })
            .when(!active, |row| {
                row.hover(|style| style.bg(theme.background.opacity(0.65)))
            })
            .drag_over::<TabDrag>(|style, _, _, cx| {
                style
                    .bg(cx.theme().accent)
                    .border_l_2()
                    .border_color(chrome::accent(cx))
            })
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |editor, _, window, cx| editor.switch_to(index, window, cx)))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |editor, _, window, cx| {
                    cx.stop_propagation();
                    editor.close_tab(index, window, cx);
                }),
            )
            .on_drag(
                TabDrag {
                    id,
                    label: label.clone(),
                },
                |drag, _, _, cx| cx.new(|_| drag.clone()),
            )
            .on_drop(
                cx.listener(move |editor, drag: &TabDrag, _, cx| {
                    editor.reorder(drag.id, index, cx)
                }),
            )
            .child(tab.file_icon(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(active, |label| label.font_semibold())
                    .child(label),
            )
            .when(tab.dirty, |row| {
                row.child(div().flex_shrink_0().size(px(6.)).rounded_full().bg(accent))
            })
            .child(
                Button::new(("close-tab", id))
                    .ghost()
                    .small()
                    .compact()
                    .icon(IconName::X)
                    .accessibility_label(self.ui.close_named(&tab.name(self.ui)))
                    .tooltip(self.ui.close_tab())
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        cx.stop_propagation();
                        editor.close_tab(index, window, cx);
                    })),
            )
    }

    pub(super) fn tab_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let scroll = self.tab_scroll.clone();
        div()
            .flex()
            .items_center()
            .h(px(34.))
            .pt(px(2.))
            .pl(px(3.))
            .flex_shrink_0()
            .w_full()
            .bg(chrome::surface(cx))
            .child(
                div()
                    .id("tab-strip")
                    .role(gpui_kit::Role::TabList)
                    .aria_label(self.ui.open_documents())
                    .flex()
                    .h_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .on_scroll(move |event, window, cx| {
                        let delta = event.delta.pixel_delta(px(32.));
                        if delta.x == px(0.) && delta.y != px(0.) && scroll.max_offset().x > px(0.)
                        {
                            let mut offset = scroll.offset();
                            offset.x = (offset.x + delta.y).clamp(-scroll.max_offset().x, px(0.));
                            scroll.set_offset(offset);
                            window.refresh();
                            cx.stop_propagation();
                        }
                    })
                    .children(
                        self.tabs
                            .iter()
                            .enumerate()
                            .map(|(i, tab)| self.tab(i, tab, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .h_full()
                    .items_center()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("new-tab")
                            .small()
                            .ghost()
                            .icon(IconName::Plus)
                            .accessibility_label(self.ui.new_tab())
                            .tooltip(format!("{}  Ctrl+N", self.ui.new_tab()))
                            .on_click(
                                cx.listener(|editor, _, window, cx| editor.new_tab(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("tab-empty")
                    .test_support()
                    .flex_1()
                    .min_w(px(18.))
                    .h_full()
                    .border_b_1()
                    .border_color(theme.border)
                    .on_click(
                        cx.listener(|editor, event: &gpui_kit::ClickEvent, window, cx| {
                            if event.click_count() == 2 {
                                editor.new_tab(window, cx);
                            }
                        }),
                    )
                    .on_drop(cx.listener(|editor, drag: &TabDrag, _, cx| {
                        editor.reorder(drag.id, editor.tabs.len() - 1, cx)
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .gap_1()
                    .px_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .when(self.toolbar() != crate::settings::Toolbar::Full, |row| {
                        row.child(
                            Button::new("tree-toggle")
                                .ghost()
                                .small()
                                .icon(IconName::PanelLeft)
                                .accessibility_label(self.ui.show_tree())
                                .tooltip(self.ui.show_tree())
                                .on_click(cx.listener(|editor, _, window, cx| {
                                    editor.change_layout(&chrome::ViewAction::Tree, window, cx)
                                })),
                        )
                    })
                    .child(self.tab_menu(cx)),
            )
    }

    fn tab_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let handle = cx.weak_entity();
        Button::new("list-tabs")
            .small()
            .ghost()
            .icon(IconName::Ellipsis)
            .accessibility_label(self.ui.all_tabs())
            .tooltip(self.ui.all_tabs())
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let mut menu = menu
                    .scrollable(true)
                    .min_w(px(186.))
                    .max_w((window.viewport_size().width - px(32.)).min(px(480.)))
                    .max_h((window.viewport_size().height - px(102.)).min(px(500.)));
                let items = handle
                    .update(cx, |editor, _| {
                        editor
                            .tabs
                            .iter()
                            .enumerate()
                            .map(|(index, tab)| {
                                let mut label = tab.label(editor.ui);
                                if let Some(parent) =
                                    tab.document.path.as_deref().and_then(Path::parent)
                                    && !parent.as_os_str().is_empty()
                                {
                                    label.push_str(&format!("    {}", parent.display()));
                                }
                                let select = handle.clone();
                                PopupMenuItem::new(label)
                                    .checked(index == editor.active)
                                    .on_click(move |_, window, cx| {
                                        let _ = select.update(cx, |editor, cx| {
                                            editor.switch_to(index, window, cx)
                                        });
                                    })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                for item in items {
                    menu = menu.item(item);
                }
                menu
            })
    }
}
