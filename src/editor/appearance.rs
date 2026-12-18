//! Presentation settings for the window and individual large files. Never rebuild a buffer to change its view.
use super::*;
use crate::settings::{Appearance, ColorMode, DEFAULT_SIZE, Palette, SIZES};
use gpui_kit::{HitboxBehavior, ScrollDelta, ScrollEvent, canvas, component::input::TabSize};

mod endings;
mod panel;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum Zoom {
    In,
    Out,
    Reset,
}

impl EditorSettings {
    pub(super) fn tab_size(&self, language: Language, hard_tabs: bool) -> TabSize {
        let mut tab = language.tab_size(hard_tabs);
        if self.appearance.tab_width != 0 {
            tab.tab_size = self.appearance.tab_width;
        }
        tab
    }
}

impl Editor {
    pub(super) fn word_wrap(&self) -> bool {
        self.current()
            .large_file_wrap
            .unwrap_or(self.settings.appearance.soft_wrap)
    }

    pub(super) fn wrap_label(&self) -> &'static str {
        if self.current().large_file_wrap.is_some() {
            self.ui.wrap_this_file()
        } else {
            self.ui.soft_wrap()
        }
    }

    pub(super) fn set_word_wrap(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[self.active];
        if let Some(wrap) = &mut tab.large_file_wrap {
            *wrap = on;
            tab.text
                .update(cx, |state, cx| state.set_soft_wrap(on, window, cx));
            cx.notify();
        } else {
            self.change_view(|view| view.soft_wrap = on, window, cx);
        }
    }

    pub(super) fn toggle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_find(window, cx);
        self.appearance_open = !self.appearance_open;
        self.focus_text(window, cx);
        cx.notify();
    }

    pub(super) fn change_view(
        &mut self,
        change: impl FnOnce(&mut Appearance),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.settings.appearance.clone();
        let view = &mut self.settings.appearance;
        change(view);
        if *view == before {
            return;
        }
        if view.font != before.font {
            self.code_font = crate::code_font::select(view.font.as_deref(), cx);
        }
        if view.theme != before.theme || view.palette != before.palette {
            self.refresh_theme(window, cx);
        }
        let view = &self.settings.appearance;
        if (view.tab_width, view.soft_wrap, view.show_spaces)
            != (before.tab_width, before.soft_wrap, before.show_spaces)
        {
            for tab in &self.tabs {
                tab.text.update(cx, |state, cx| {
                    if view.tab_width != before.tab_width {
                        let size = self
                            .settings
                            .tab_size(tab.language, state.indent_tab_size().hard_tabs);
                        state.set_tab_size(size, cx);
                    }
                    if view.soft_wrap != before.soft_wrap && tab.large_file_wrap.is_none() {
                        state.set_soft_wrap(view.soft_wrap, window, cx);
                    }
                    if view.show_spaces != before.show_spaces {
                        state.set_show_whitespaces(view.show_spaces, window, cx);
                    }
                });
            }
        }
        self.save_settings(window, cx);
    }

    pub(super) fn zoom(&mut self, command: &Zoom, window: &mut Window, cx: &mut Context<Self>) {
        self.change_view(
            |view| {
                view.font_size = match command {
                    Zoom::In => (view.font_size + 1).min(*SIZES.end()),
                    Zoom::Out => (view.font_size - 1).max(*SIZES.start()),
                    Zoom::Reset => DEFAULT_SIZE,
                };
            },
            window,
            cx,
        );
    }

    // Capture before the input consumes wheel movement. The hitbox stays
    // behind the editor, so popups and the settings panel keep their scroll.
    pub(super) fn zoom_layer(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let handle = cx.weak_entity();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                    if !phase.capture()
                        || !e.modifiers.control
                        || !hitbox.should_handle_scroll(window)
                    {
                        return;
                    }
                    let delta = match e.delta {
                        ScrollDelta::Lines(d) => d.y,
                        ScrollDelta::Pixels(d) => f32::from(d.y) / 40.,
                    };
                    if delta == 0. {
                        return;
                    }
                    cx.stop_propagation();
                    let _ = handle.update(cx, |editor, cx| {
                        if editor.wheel_delta * delta < 0. {
                            editor.wheel_delta = 0.;
                        }
                        editor.wheel_delta += delta;
                        if editor.wheel_delta.abs() >= 1. {
                            editor.wheel_delta = 0.;
                            editor.zoom(
                                if delta > 0. { &Zoom::In } else { &Zoom::Out },
                                window,
                                cx,
                            );
                        }
                    });
                });
            },
        )
        .absolute()
        .size_full()
    }
}
