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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub auto_close: bool,
    pub indent_guides: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            auto_close: true,
            indent_guides: true,
        }
    }
}

impl EditorSettings {
    fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| dir.join("Nodepad").join("editor.json"))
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

    pub fn persist(self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let path = Self::path().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        self.write(&path)
    }

    fn write(self, path: &Path) -> io::Result<()> {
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
                indent_guides: true
            }
        );
    }
}
