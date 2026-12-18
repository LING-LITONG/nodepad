use super::*;
use gpui_kit::component::Disableable;
use gpui_kit::{
    Action,
    component::input::{Copy, Cut, Paste, Redo, Undo},
};

// Each button targets the document, even after a click has moved keyboard focus.
struct Tool {
    id: &'static str,
    label: &'static str,
    icon: IconName,
    group: u8,
    action: Box<dyn Action>,
    shortcut: &'static str,
}

fn tools(ui: UiLanguage, wrap_label: &'static str) -> Vec<Tool> {
    use IconName as I;
    let tool = |group, id, label, icon, shortcut, action: Box<dyn Action>| Tool {
        group,
        id,
        label,
        icon,
        shortcut,
        action,
    };
    vec![
        tool(
            0,
            "tool-new",
            ui.new_file(),
            I::File,
            "Ctrl+N",
            Box::new(NewFile),
        ),
        tool(
            0,
            "tool-open",
            ui.open(),
            I::FolderOpen,
            "Ctrl+O",
            Box::new(OpenFile),
        ),
        tool(0, "save", ui.save(), I::Save, "Ctrl+S", Box::new(Save)),
        tool(
            0,
            "save-as",
            ui.save_as(),
            I::SavePen,
            "Ctrl+Shift+S",
            Box::new(SaveAs),
        ),
        tool(
            1,
            "tool-cut",
            ui.cut(),
            I::Scissors,
            "Ctrl+X",
            Box::new(Cut),
        ),
        tool(1, "tool-copy", ui.copy(), I::Copy, "Ctrl+C", Box::new(Copy)),
        tool(
            1,
            "tool-paste",
            ui.paste(),
            I::Clipboard,
            "Ctrl+V",
            Box::new(Paste),
        ),
        tool(
            2,
            "tool-undo",
            ui.undo(),
            I::Undo2,
            "Ctrl+Z",
            Box::new(Undo),
        ),
        tool(
            2,
            "tool-redo",
            ui.redo(),
            I::Redo2,
            "Ctrl+Y",
            Box::new(Redo),
        ),
        tool(
            3,
            "tool-find",
            ui.find(),
            I::Search,
            "Ctrl+F",
            Box::new(Search),
        ),
        tool(
            3,
            "tool-replace",
            ui.replace(),
            I::Replace,
            "Ctrl+H",
            Box::new(Replace),
        ),
        tool(
            4,
            "tool-comment",
            ui.toggle_comment(),
            I::CopySlash,
            "Ctrl+/",
            Box::new(LineAction::Comment),
        ),
        tool(
            4,
            "tool-indent",
            ui.indent_lines(),
            I::ListIndentIncrease,
            "Tab",
            Box::new(LineAction::Indent),
        ),
        tool(
            4,
            "tool-outdent",
            ui.outdent_lines(),
            I::ListIndentDecrease,
            "Shift+Tab",
            Box::new(LineAction::Outdent),
        ),
        tool(
            4,
            "tool-spaces",
            ui.show_spaces(),
            I::Pilcrow,
            "",
            Box::new(ViewAction::Spaces),
        ),
        tool(
            4,
            "tool-wrap",
            wrap_label,
            I::TextWrap,
            "",
            Box::new(ViewAction::Wrap),
        ),
        tool(
            5,
            "tool-tree",
            ui.show_tree(),
            I::PanelLeft,
            "",
            Box::new(ViewAction::Tree),
        ),
        tool(
            5,
            "tool-settings",
            ui.settings(),
            I::Settings,
            "",
            Box::new(OpenSettings),
        ),
    ]
}

impl Tool {
    fn compact(&self) -> bool {
        matches!(
            self.id,
            "tool-open" | "save" | "tool-undo" | "tool-redo" | "tool-find"
        )
    }

    fn visible(&self, hidden: &[String], locked: bool) -> bool {
        !(locked && matches!(self.id, "save" | "save-as") || hidden.iter().any(|id| id == self.id))
    }

    fn disabled(&self, locked: bool, language: Language) -> bool {
        match self.id {
            "tool-comment" => locked || language.line_comment().is_none(),
            "tool-cut" | "tool-paste" | "tool-replace" | "tool-indent" | "tool-outdent"
            | "tool-undo" | "tool-redo" => locked,
            _ => false,
        }
    }
}

pub(super) fn customize(
    menu: PopupMenu,
    ui: UiLanguage,
    hidden: &[String],
    mode: Toolbar,
    window: &Window,
) -> PopupMenu {
    let mut menu = menu
        .scrollable(true)
        .min_w(px(180.))
        .max_h(window.viewport_size().height - px(65.))
        .menu(ui.reset_tools(), Box::new(ViewAction::ResetTools))
        .separator();
    for tool in tools(ui, ui.soft_wrap())
        .into_iter()
        .filter(|tool| mode != Toolbar::Compact || tool.compact())
    {
        menu = menu.menu_with_check(
            tool.label,
            !hidden.iter().any(|id| id == tool.id),
            Box::new(ViewAction::Tool(tool.id)),
        );
    }
    menu
}

impl Editor {
    fn tool_button(&self, tool: Tool, cx: &Context<Self>) -> Button {
        let focus = self.current().text.read(cx).focus_handle(cx);
        let locked = self.current().document.format.read_only();
        let disabled = tool.disabled(locked, self.current().language);
        let selected = match tool.id {
            "tool-spaces" => self.settings.appearance.show_spaces,
            "tool-wrap" => self.word_wrap(),
            "tool-tree" => self.settings.layout.file_tree,
            _ => false,
        };
        let icon = Icon::new(tool.icon)
            .size_4()
            .when(selected, |icon| icon.text_color(accent(cx)));
        Button::new(tool.id)
            .ghost()
            .small()
            .p_0()
            .w(px(32.))
            .h(px(26.))
            .flex_shrink_0()
            .map(|button| match tool.id {
                "save" => button.child(
                    gpui_kit::svg()
                        .path("save.svg")
                        .size(px(17.))
                        .text_color(accent(cx)),
                ),
                "tool-comment" => button.child(div().text_sm().child("//")),
                _ => button.child(icon),
            })
            .accessibility_label(tool.label)
            .disabled(disabled)
            .tooltip(
                format!("{}  {}", tool.label, tool.shortcut)
                    .trim_end()
                    .to_owned(),
            )
            .on_click(move |_, window, cx| {
                window.focus(&focus, cx);
                focus.dispatch_action(tool.action.as_ref(), window, cx);
            })
    }

    fn visible_tools(&self) -> impl Iterator<Item = Tool> + '_ {
        tools(self.ui, self.wrap_label())
            .into_iter()
            .filter(|tool| {
                tool.visible(
                    &self.settings.layout.hidden_tools,
                    self.current().document.format.read_only(),
                )
            })
    }

    pub(super) fn small_save(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        self.visible_tools()
            .find(|t| t.id == "save")
            .map(|tool| div().occlude().child(self.tool_button(tool, cx)))
    }

    pub(super) fn tool_buttons(
        &self,
        compact: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut row = div()
            .occlude()
            .flex()
            .items_center()
            .gap(px(2.))
            .flex_shrink_0();
        let mut previous = None;
        for tool in self.visible_tools() {
            if compact && !tool.compact() {
                continue;
            }
            if !compact && previous.is_some_and(|v| v != tool.group) {
                row = row.child(divider(cx));
            }
            previous = Some(tool.group);
            row = row.child(self.tool_button(tool, cx));
        }
        row
    }

    pub(in crate::editor) fn full_toolbar(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let narrow = window.viewport_size().width < px(720.);
        div()
            .id("full-toolbar")
            .test_support()
            .flex()
            .items_center()
            .h(px(32.))
            .px_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .id("tools-scroll")
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .child(self.tool_buttons(false, cx)),
            )
            .when(narrow, |row| row.child(self.tool_overflow(cx)))
    }

    fn tool_overflow(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let focus = self.current().text.read(cx).focus_handle(cx);
        let ui = self.ui;
        let locked = self.current().document.format.read_only();
        let hidden = self.settings.layout.hidden_tools.clone();
        let language = self.current().language;
        let wrap_label = self.wrap_label();
        Button::new("more-tools")
            .small()
            .ghost()
            .icon(IconName::Ellipsis)
            .accessibility_label(ui.more())
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
                let mut menu = menu
                    .action_context(focus.clone())
                    .scrollable(true)
                    .max_h(window.viewport_size().height - px(82.));
                for tool in tools(ui, wrap_label) {
                    if tool.visible(&hidden, locked) {
                        let disabled = tool.disabled(locked, language);
                        menu = menu.menu_with_icon_and_disabled(
                            tool.label,
                            tool.icon,
                            tool.action,
                            disabled,
                        );
                    }
                }
                menu
            })
    }
}
