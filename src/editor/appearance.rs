//! Window-wide presentation settings. Never rebuild a buffer to change its view.
use super::*;
use crate::settings::{Appearance, ColorMode, DEFAULT_SIZE, Palette, SIZES};
use gpui_kit::{
    HitboxBehavior, Hsla, ScrollDelta, ScrollEvent, canvas,
    component::{Theme, ThemeMode, highlighter::ThemeStyle, input::TabSize},
    rgb,
};
use std::sync::Arc;

mod endings;
mod panel;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = nodepad, no_json)]
pub(super) enum Zoom {
    In,
    Out,
    Reset,
}

// Keep the active tab, editor and dialogs on the same paper. Switching
// syntax palettes must not change the surrounding surfaces.
fn apply_paper(theme: &mut Theme) {
    let color = |hex| Hsla::from(rgb(hex));
    let colors = &mut theme.colors;
    colors.background = color(0xfcfaf5);
    colors.foreground = color(0x393631);
    colors.muted = color(0xf2efe8);
    colors.muted_foreground = color(0x726b60);
    colors.border = color(0xddd8ce);
    colors.title_bar = color(0xebe7de);
    colors.title_bar_border = colors.border;
    colors.popover = colors.background;
    colors.popover_foreground = colors.foreground;
    colors.input = colors.border;
    colors.caret = color(0x506b5d);
    colors.selection = color(0xd3a253).opacity(0.43);
    colors.accent = color(0xe4e9df);
    colors.accent_foreground = colors.foreground;
    colors.primary = colors.caret;
    colors.primary_foreground = colors.background;
    colors.primary_hover = color(0x455f52);
    colors.primary_active = color(0x394f44);
    colors.ring = colors.primary;
    colors.button = colors.background;
    colors.button_foreground = colors.foreground;
    colors.button_hover = colors.muted;
    colors.button_active = colors.title_bar;
    colors.button_primary = colors.primary;
    colors.button_primary_foreground = colors.primary_foreground;
    colors.button_primary_hover = colors.primary_hover;
    colors.button_primary_active = colors.primary_active;

    let style = &mut Arc::make_mut(&mut theme.highlight_theme).style;
    style.editor_background = Some(colors.background);
    style.editor_foreground = Some(colors.foreground);
    style.editor_gutter_background = Some(color(0xf7f4ec));
    style.editor_active_line = Some(color(0xf1ede3));
}

impl Appearance {
    pub(super) fn apply_theme(&self, window: &mut Window, cx: &mut App) {
        let mode = match self.theme {
            ColorMode::System => window.appearance().into(),
            ColorMode::Light => ThemeMode::Light,
            ColorMode::Dark => ThemeMode::Dark,
        };
        // Restore the complete registered theme before applying syntax overrides.
        Theme::change(mode, Some(window), cx);
        let dark = mode.is_dark();
        if dark {
            Theme::update(cx, |theme| {
                theme.colors.caret = rgb(0x65d8c3).into();
                theme.colors.title_bar = rgb(0x252932).into();
                theme.colors.title_bar_border = rgb(0x383e48).into();
                theme.colors.selection = Hsla::from(rgb(0xbb8518)).opacity(0.43);
                let style = &mut Arc::make_mut(&mut theme.highlight_theme).style;
                style.editor_active_line = Some(rgb(0x1f3a3c).into());
                style.editor_gutter_background = Some(rgb(0x20232a).into());
            });
        } else {
            Theme::update(cx, apply_paper);
        }
        let colors = match (self.palette, dark) {
            (Palette::Classic, true) => return,
            (Palette::Classic, false) => [
                "#904d3d", "#50663e", "#395f78", "#885322", "#726b60", "#705678",
            ],
            (Palette::Lagoon, false) => [
                "#395977", "#35665c", "#65547a", "#895035", "#626e70", "#41626e",
            ],
            (Palette::Lagoon, true) => [
                "#83bcff", "#64debf", "#d8a7ff", "#ffb483", "#99aebc", "#7bd8fa",
            ],
            (Palette::Dusk, false) => [
                "#85475d", "#74602e", "#63547c", "#914d36", "#756663", "#3f655f",
            ],
            (Palette::Dusk, true) => [
                "#ff95b1", "#ffd479", "#c3a5ff", "#ffa078", "#bd9fac", "#77e1cd",
            ],
        };
        let [keyword, string, function, number, comment, ty] = colors.map(|color| {
            // ThemeStyle exposes its fields through the theme file format.
            serde_json::from_value::<ThemeStyle>(serde_json::json!({"color":color}))
                .expect("valid built-in syntax color")
        });
        Theme::update(cx, |theme| {
            let syntax = &mut Arc::make_mut(&mut theme.highlight_theme).style.syntax;
            syntax.keyword = Some(keyword);
            syntax.tag = Some(keyword);
            syntax.string = Some(string);
            syntax.function = Some(function);
            syntax.number = Some(number);
            syntax.boolean = Some(number);
            syntax.constant = Some(number);
            syntax.comment = Some(comment);
            syntax.comment_doc = Some(comment);
            syntax.type_ = Some(ty);
            syntax.property = Some(ty);
            if !dark {
                syntax.constructor = Some(function);
                syntax.attribute = Some(ty);
                syntax.variable_special = Some(keyword);
                syntax.string_escape = Some(number);
                syntax.string_regex = Some(string);
                syntax.string_special = Some(keyword);
                syntax.string_special_symbol = Some(keyword);
                syntax.title = Some(function);
                syntax.text_code_span = Some(ty);
                syntax.text_literal = Some(ty);
            }
        });
    }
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
        if view.theme != before.theme || view.palette != before.palette {
            view.apply_theme(window, cx);
        }
        if view.font != before.font {
            self.code_font = crate::code_font::select(view.font.as_deref(), cx);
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
                    if view.soft_wrap != before.soft_wrap {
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
