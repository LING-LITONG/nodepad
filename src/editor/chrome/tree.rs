//! The optional tree groups open buffers only. It never scans the filesystem.
use super::*;
use gpui_kit::base::{Selectable, StyledExt};
use std::collections::BTreeMap;

impl Editor {
    pub(in crate::editor) fn file_tree(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut folders = BTreeMap::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            let folder = tab
                .document
                .path
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or(Path::new(""));
            folders
                .entry(folder)
                .or_insert_with(Vec::new)
                .push((index, tab));
        }
        let tree = div()
            .id("open-tree")
            .test_support()
            .flex()
            .flex_col()
            .h_full()
            .flex_shrink_0()
            .w((window.viewport_size().width * 0.34).min(px(212.)))
            .bg(surface(cx))
            .border_r_1()
            .border_color(cx.theme().border)
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl_2()
                    .pr_1()
                    .py_1()
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_semibold()
                            .child(self.ui.open_documents()),
                    )
                    .child(
                        Button::new("close-tree")
                            .ghost()
                            .small()
                            .compact()
                            .icon(IconName::X)
                            .accessibility_label(self.ui.show_tree())
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.change_layout(&ViewAction::Tree, window, cx)
                            })),
                    ),
            );
        let mut items = div()
            .id("tree-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (index, (folder, tabs)) in folders.into_iter().enumerate() {
            if !folder.as_os_str().is_empty() {
                let collapsed = self.collapsed_folders.contains(folder);
                let path = folder.to_owned();
                let name = folder
                    .file_name()
                    .unwrap_or(folder.as_os_str())
                    .to_string_lossy()
                    .into_owned();
                items = items.child(
                    Button::new(("folder", index))
                        .ghost()
                        .small()
                        .w_full()
                        .justify_start()
                        .icon(if collapsed {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronDown
                        })
                        .tooltip(folder.display().to_string())
                        .child(div().flex_1().min_w_0().truncate().child(name))
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            if !editor.collapsed_folders.remove(&path) {
                                editor.collapsed_folders.insert(path.clone());
                            }
                            cx.notify();
                        })),
                );
                if collapsed {
                    continue;
                }
            }
            for (i, tab) in tabs {
                items = items.child(
                    Button::new(SharedString::from(format!("tree-file-{i}")))
                        .ghost()
                        .small()
                        .w_full()
                        .justify_start()
                        .pl_4()
                        .selected(i == self.active)
                        .child(tab.file_icon(cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(tab.label(self.ui)),
                        )
                        .accessibility_label(tab.label(self.ui))
                        .tooltip(
                            tab.document
                                .path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| tab.label(self.ui)),
                        )
                        .on_click(cx.listener(move |editor, _, window, cx| {
                            editor.switch_to(i, window, cx)
                        })),
                );
            }
        }
        tree.child(items)
    }
}
