//! User preferences are independent of the open files and their undo history.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub fn write_preference(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().expect("preference has a parent directory");
    fs::create_dir_all(dir)?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(data)?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorMode {
    Light,
    Dark,
    #[default]
    #[serde(other)]
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    Lagoon,
    Dusk,
    #[default]
    #[serde(other)]
    Classic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: ColorMode,
    pub palette: Palette,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    pub font: Option<String>,
    pub font_size: usize,
    pub soft_wrap: bool,
    pub show_spaces: bool,
    pub show_endings: bool,
    /// Zero keeps the language's indentation width.
    pub tab_width: usize,
}

pub const DEFAULT_SIZE: usize = 16;
pub const SIZES: std::ops::RangeInclusive<usize> = 10..=36;

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ColorMode::System,
            palette: Palette::Classic,
            scheme: None,
            font: None,
            font_size: DEFAULT_SIZE,
            soft_wrap: true,
            show_spaces: false,
            show_endings: false,
            tab_width: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Toolbar {
    Full,
    Hidden,
    #[default]
    #[serde(other)]
    Compact,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub toolbar: Toolbar,
    pub hide_tabs: bool,
    pub hide_status: bool,
    pub hide_numbers: bool,
    pub file_tree: bool,
    pub hidden_tools: Vec<String>,
}

fn read_layout<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Layout, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub auto_close: bool,
    pub indent_guides: bool,
    #[serde(deserialize_with = "read_appearance")]
    pub appearance: Appearance,
    #[serde(deserialize_with = "read_layout")]
    pub layout: Layout,
}

// A malformed appearance section must not discard existing editing preferences.
fn read_appearance<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Appearance, D::Error> {
    let mut value = serde_json::Value::deserialize(deserializer)?;
    if let Some(scheme) = value.get_mut("scheme")
        && !scheme.is_string()
    {
        *scheme = serde_json::Value::Null;
    }
    let mut view: Appearance = serde_json::from_value(value).unwrap_or_default();
    if !SIZES.contains(&view.font_size) {
        view.font_size = DEFAULT_SIZE;
    }
    if !matches!(view.tab_width, 0 | 2 | 4 | 8) {
        view.tab_width = 0;
    }
    Ok(view)
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            auto_close: true,
            indent_guides: true,
            appearance: Appearance::default(),
            layout: Layout::default(),
        }
    }
}

impl EditorSettings {
    fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| dir.join("Nodepad").join("editor.json"))
    }

    pub fn theme_folder() -> Option<PathBuf> {
        if cfg!(test) {
            return None;
        }
        Self::path().map(|path| path.with_file_name("themes"))
    }

    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::path().as_deref().map(Self::read).unwrap_or_default()
    }

    fn read(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn persist(&self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let path = Self::path().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        self.write(&path)
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        // A newer build may store additional preferences in the same file.
        let mut fields: serde_json::Map<String, serde_json::Value> = match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Default::default(),
            Err(error) => return Err(error),
        };
        if let serde_json::Value::Object(current) = serde_json::to_value(self)? {
            fields.extend(current);
        }
        write_preference(path, &serde_json::to_vec_pretty(&fields)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_and_layout_round_trip_without_resetting_appearance() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("editor.json");
        fs::write(
            &file,
            br#"{"layout":{"toolbar":"future"},"appearance":{"theme":"dark"},"auto_close":false}"#,
        )
        .unwrap();
        let mut settings = EditorSettings::read(&file);
        assert_eq!(settings.layout, Layout::default());
        assert!(!settings.auto_close);
        assert_eq!(settings.appearance.theme, ColorMode::Dark);
        settings.layout.toolbar = Toolbar::Full;
        settings.layout.hide_numbers = true;
        settings.layout.file_tree = true;
        settings.layout.hidden_tools.push("tool-undo".to_owned());
        settings.write(&file).unwrap();
        assert_eq!(EditorSettings::read(&file), settings);
        fs::write(
            &file,
            br#"{"layout":null,"appearance":{"theme":"dark"},"auto_close":false}"#,
        )
        .unwrap();
        settings.layout = Layout::default();
        assert_eq!(EditorSettings::read(&file), settings);
    }

    #[test]
    fn editing_preferences_preserve_other_settings_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("editor.json");
        fs::write(
            &path,
            br#"{"appearance":{"theme":"dark"},"auto_close":true,"other":[1,2]}"#,
        )
        .unwrap();
        let mut settings = EditorSettings::read(&path);
        settings.auto_close = false;
        settings.write(&path).unwrap();

        let saved: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(saved["auto_close"], false);
        assert_eq!(saved["appearance"]["theme"], "dark");
        assert_eq!(saved["other"], serde_json::json!([1, 2]));
    }

    #[test]
    fn editor_preferences_round_trip_and_invalid_settings_restore_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Nodepad/editor.json");
        let initial = EditorSettings::read(&path);
        assert!(initial.auto_close && initial.indent_guides);
        for (auto_close, indent_guides) in [(false, true), (true, false), (false, false)] {
            let settings = EditorSettings {
                auto_close,
                indent_guides,
                ..Default::default()
            };
            settings.write(&path).unwrap();
            assert_eq!(EditorSettings::read(&path), settings);
        }
        fs::write(&path, b"{invalid").unwrap();
        assert_eq!(EditorSettings::read(&path), initial);
        fs::write(&path, br#"{"auto_close":false}"#).unwrap();
        assert_eq!(
            EditorSettings::read(&path),
            EditorSettings {
                auto_close: false,
                indent_guides: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn appearance_preferences_restore_valid_fields_and_bound_untrusted_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("editor.json");
        let expected = serde_json::json!({
            "theme":"dark", "palette":"lagoon", "font_size":20, "font":"Custom Mono",
            "soft_wrap":false, "show_spaces":true, "show_endings":true, "tab_width":8,
        });
        let data = serde_json::json!({"auto_close":false,"appearance":expected});
        fs::write(&path, data.to_string()).unwrap();
        let settings = EditorSettings::read(&path);
        settings.write(&path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["appearance"], expected);
        let invalid = serde_json::json!({
            "auto_close":false,
            "appearance":{"theme":"future","font_size":9999,"tab_width":3}
        });
        fs::write(&path, invalid.to_string()).unwrap();
        let fallback = EditorSettings::read(&path);
        assert!(!fallback.auto_close);
        assert_eq!(fallback.appearance.font_size, 16);
        assert_eq!(fallback.appearance.tab_width, 0);
        assert_eq!(fallback.appearance.theme, ColorMode::System);
    }

    #[test]
    fn theme_selection_round_trips_and_a_bad_id_keeps_other_view_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("editor.json");
        let mut settings = EditorSettings::default();
        settings.appearance.scheme = Some("海盐.json".into());
        settings.appearance.theme = ColorMode::Dark;
        settings.appearance.font_size = 20;
        settings.write(&path).unwrap();
        assert_eq!(EditorSettings::read(&path), settings);
        fs::write(
            &path,
            br#"{"appearance":{"scheme":[],"theme":"dark","font_size":20}}"#,
        )
        .unwrap();
        settings.appearance.scheme = None;
        assert_eq!(EditorSettings::read(&path), settings);
    }

    #[test]
    fn malformed_appearance_does_not_enable_disabled_editing_features() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("editor.json");
        let data = serde_json::json!({
            "auto_close":false,"indent_guides":false,
            "appearance":{"font_size":-1}
        });
        fs::write(&path, data.to_string()).unwrap();
        let settings = EditorSettings::read(&path);
        assert!(!settings.auto_close && !settings.indent_guides);
        assert_eq!(settings.appearance, Appearance::default());
    }
}
