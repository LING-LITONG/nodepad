//! Translate a resolved theme into GPUI colors once per appearance change.
use super::*;
use crate::settings::{Appearance, ColorMode, Palette};
use gpui_kit::{
    Global, Hsla, PathPromptOptions,
    component::{
        Theme, ThemeMode,
        highlighter::ThemeStyle,
        input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle},
    },
};
use serde::{Deserialize, Serialize};
use std::{io, sync::Arc};

mod library;
use library::ThemeFile;
pub(super) use library::{BUILTINS, Library};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Icons {
    pub javascript: Hsla,
    pub javascript_text: Hsla,
    pub typescript: Hsla,
    pub typescript_text: Hsla,
    pub markup: Hsla,
    pub json: Hsla,
    pub css: Hsla,
    pub rust: Hsla,
    pub cpp: Hsla,
    pub python: Hsla,
    pub markdown: Hsla,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Syntax {
    pub keyword: Hsla,
    pub string: Hsla,
    pub function: Hsla,
    number: Hsla,
    comment: Hsla,
    #[serde(rename = "type")]
    ty: Hsla,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Colors {
    background: Hsla,
    foreground: Hsla,
    title_bar: Hsla,
    surface: Hsla,
    border: Hsla,
    muted_text: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    hover: Hsla,
    gutter: Hsla,
    pub line_number: Hsla,
    active_line: Hsla,
    selection: Hsla,
    pub word_match: Hsla,
    pub bracket_match: Hsla,
    pub icons: Icons,
    pub syntax: Syntax,
}

impl Global for Colors {}

impl Colors {
    fn apply(&self, theme: &mut Theme) {
        let colors = &mut theme.colors;
        colors.background = self.background;
        colors.foreground = self.foreground;
        colors.muted = self.surface;
        colors.muted_foreground = self.muted_text;
        colors.border = self.border;
        colors.title_bar = self.title_bar;
        colors.title_bar_border = self.border;
        colors.popover = self.background;
        colors.popover_foreground = self.foreground;
        colors.input = self.border;
        colors.caret = self.accent;
        colors.selection = self.selection;
        colors.accent = self.hover;
        colors.accent_foreground = self.foreground;
        colors.primary = self.accent;
        colors.primary_foreground = self.on_accent;
        colors.primary_hover = self.accent.blend(self.foreground.opacity(0.12));
        colors.primary_active = self.accent.blend(self.foreground.opacity(0.24));
        colors.ring = self.accent;
        colors.button = self.background;
        colors.button_foreground = self.foreground;
        colors.button_hover = self.surface;
        colors.button_active = self.hover;
        colors.button_primary = self.accent;
        colors.button_primary_foreground = self.on_accent;
        colors.button_primary_hover = colors.primary_hover;
        colors.button_primary_active = colors.primary_active;
        let style = &mut Arc::make_mut(&mut theme.highlight_theme).style;
        style.editor_background = Some(self.background);
        style.editor_foreground = Some(self.foreground);
        style.editor_gutter_background = Some(self.gutter);
        style.editor_line_number = Some(self.line_number);
        style.editor_active_line_number = Some(self.accent);
        style.editor_active_line = Some(self.active_line);

        // ThemeStyle only exposes a constructor through its serde format.
        let token = |color: Hsla| {
            Some(
                serde_json::from_value::<ThemeStyle>(serde_json::json!({"color":color}))
                    .expect("resolved syntax color"),
            )
        };
        let syntax = &mut style.syntax;
        syntax.keyword = token(self.syntax.keyword);
        syntax.tag = syntax.keyword;
        syntax.variable_special = syntax.keyword;
        syntax.string = token(self.syntax.string);
        syntax.string_regex = syntax.string;
        syntax.string_special = syntax.keyword;
        syntax.string_special_symbol = syntax.keyword;
        syntax.function = token(self.syntax.function);
        syntax.constructor = syntax.function;
        syntax.title = syntax.function;
        syntax.number = token(self.syntax.number);
        syntax.boolean = syntax.number;
        syntax.constant = syntax.number;
        syntax.string_escape = syntax.number;
        syntax.comment = token(self.syntax.comment);
        syntax.comment_doc = syntax.comment;
        syntax.type_ = token(self.syntax.ty);
        syntax.property = syntax.type_;
        syntax.attribute = syntax.type_;
        syntax.text_code_span = syntax.type_;
        syntax.text_literal = syntax.type_;
        syntax.variable = token(self.foreground);
        syntax.embedded = syntax.variable;
    }
}

impl Library {
    pub(super) fn apply(&self, view: &Appearance, window: &mut Window, cx: &mut App) {
        let mode = match view.theme {
            ColorMode::System => window.appearance().into(),
            ColorMode::Light => ThemeMode::Light,
            ColorMode::Dark => ThemeMode::Dark,
        };
        let colors = self
            .active
            .with_palette(view.palette)
            .colors(mode.is_dark());
        Theme::change(mode, Some(window), cx);
        Theme::update(cx, |theme| colors.apply(theme));
        cx.set_global(colors);
    }
}

pub(super) fn mark(range: std::ops::Range<usize>, color: Hsla) -> RangeDecoration {
    RangeDecoration::new(range)
        .with_style(RangeDecorationStyle::Fill)
        .with_color(color)
}

// Reuse the tracked ranges so changing themes never has to scan the document.
fn recolor(marks: &RangeDecorationCollection, color: Hsla, cx: &mut App) {
    let ranges = marks.get_ranges(cx);
    if !ranges.is_empty() {
        marks.set(ranges.into_iter().map(|r| mark(r, color)).collect(), cx);
    }
}

impl Editor {
    pub(super) fn refresh_theme(&self, window: &mut Window, cx: &mut App) {
        self.themes.apply(&self.settings.appearance, window, cx);
        let colors = *cx.global::<Colors>();
        for tab in &self.tabs {
            recolor(&tab.brackets.ranges, colors.bracket_match, cx);
            recolor(&tab.words.ranges, colors.word_match, cx);
            if let Some(bar) = &tab.find {
                bar.repaint(cx);
            }
        }
    }

    fn activate_scheme(
        &mut self,
        id: String,
        file: ThemeFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.themes.active = file;
        self.themes.fallback = false;
        let view = &mut self.settings.appearance;
        let scheme = (id != "paper").then_some(id);
        // Reloading the same file should keep an explicit syntax override.
        if scheme != view.scheme {
            view.scheme = scheme;
            view.palette = Palette::Classic;
        }
        self.refresh_theme(window, cx);
        self.focus_text(window, cx);
        self.save_settings(window, cx);
    }

    fn theme_error(&mut self, error: io::Error, window: &mut Window, cx: &mut Context<Self>) {
        let message = match error.kind() {
            io::ErrorKind::AlreadyExists => self.ui.theme_exists().to_owned(),
            io::ErrorKind::InvalidData => self.ui.theme_invalid().to_owned(),
            _ => error.to_string(),
        };
        self.show_error(self.ui.theme_failed(), &message, window, cx);
    }

    pub(super) fn choose_scheme(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        match self.themes.load(&id) {
            Ok(file) => self.activate_scheme(id, file, window, cx),
            Err(error) => self.theme_error(error, window, cx),
        }
    }

    pub(super) fn import_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        let Some(folder) = self.themes.folder.clone() else {
            return self.theme_error(io::ErrorKind::NotFound.into(), window, cx);
        };
        self.activity = Activity::Opening;
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match choice.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => cx
                    .background_spawn(async move { Library::install(&folder, &paths[0]) })
                    .await
                    .map(Some),
                Ok(Ok(_)) => Ok(None),
                _ => Err(io::ErrorKind::Other.into()),
            };
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(Some((name, theme))) => editor.activate_scheme(name, theme, window, cx),
                    Ok(None) => editor.focus_text(window, cx),
                    Err(error) => editor.theme_error(error, window, cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn export_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.activity, Activity::Idle) {
            return;
        }
        self.activity = Activity::Opening;
        let file = self
            .themes
            .active
            .with_palette(self.settings.appearance.palette);
        let choice = cx.prompt_for_new_path(Path::new(""), Some("nodepad-theme.json"));
        cx.spawn_in(window, async move |this, cx| {
            let result = match choice.await {
                Ok(Ok(Some(mut path))) => {
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    cx.background_spawn(async move { file.export(&path) }).await
                }
                Ok(Ok(None)) => Ok(()),
                _ => Err(io::ErrorKind::Other.into()),
            };
            let _ = this.update_in(cx, |editor, window, cx| {
                editor.activity = Activity::Idle;
                match result {
                    Ok(()) => editor.focus_text(window, cx),
                    Err(error) => editor.theme_error(error, window, cx),
                }
            });
        })
        .detach();
    }
}
