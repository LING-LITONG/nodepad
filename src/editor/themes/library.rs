//! Embedded themes and the one active theme are cached. The editor never
//! enumerates files while rendering or reads a theme while editing text.
use super::{Colors, Syntax};
use crate::settings::{Appearance, Palette};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};
use tempfile::NamedTempFile;

const SIZE_LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ThemeFile {
    version: u8,
    light: Colors,
    dark: Colors,
}

#[derive(Deserialize)]
struct Pair {
    light: Syntax,
    dark: Syntax,
}

#[derive(Deserialize)]
struct Palettes {
    lagoon: Pair,
    dusk: Pair,
}

static PALETTES: LazyLock<Palettes> =
    LazyLock::new(|| serde_json::from_str(include_str!("palettes.json")).expect("syntax palettes"));

static PAPER: LazyLock<ThemeFile> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../themes/paper.json")).expect("paper theme")
});

pub(crate) const BUILTINS: [&str; 4] = ["paper", "classic", "graphite", "lagoon"];

fn builtin(id: &str) -> Option<ThemeFile> {
    macro_rules! embedded {
        ($name:literal) => {{
            static THEME: LazyLock<ThemeFile> = LazyLock::new(|| {
                ThemeFile::parse(include_bytes!(concat!("../../../themes/", $name, ".json")))
                    .expect("embedded theme")
            });
            *THEME
        }};
    }
    Some(match id {
        "paper" => *PAPER,
        "classic" => embedded!("classic"),
        "graphite" => embedded!("graphite"),
        "lagoon" => embedded!("lagoon"),
        _ => return None,
    })
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// A partial theme inherits missing roles from Paper. Only known color fields
// can be overridden. Reject malformed objects before passing them to GPUI.
fn overlay(base: &mut Value, patch: Value) -> io::Result<()> {
    match (base, patch) {
        (Value::Object(base), Value::Object(patch)) if !patch.is_empty() => {
            for (key, value) in patch {
                overlay(base.get_mut(&key).ok_or_else(invalid)?, value)?;
            }
        }
        (Value::String(base), Value::String(value)) => {
            let hex = value.strip_prefix('#').ok_or_else(invalid)?;
            if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid());
            }
            *base = value;
        }
        _ => return Err(invalid()),
    }
    Ok(())
}

impl ThemeFile {
    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let mut patch: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if patch.as_object_mut().and_then(|v| v.remove("version")) != Some(Value::from(1)) {
            return Err(invalid());
        }
        let mut base = serde_json::to_value(*PAPER)?;
        overlay(&mut base, patch)?;
        let file: Self = serde_json::from_value(base).map_err(|_| invalid())?;
        for mode in [file.light, file.dark] {
            if mode.foreground.a != 1.0
                || mode.background.a != 1.0
                || mode.foreground == mode.background
            {
                return Err(invalid());
            }
        }
        Ok(file)
    }

    fn read(path: &Path) -> io::Result<Self> {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.len() > SIZE_LIMIT {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(SIZE_LIMIT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > SIZE_LIMIT {
            return Err(invalid());
        }
        Self::parse(&bytes)
    }

    pub(super) fn with_palette(mut self, palette: Palette) -> Self {
        let pair = match palette {
            Palette::Classic => return self,
            Palette::Lagoon => &PALETTES.lagoon,
            Palette::Dusk => &PALETTES.dusk,
        };
        self.light.syntax = pair.light;
        self.dark.syntax = pair.dark;
        self
    }

    pub(super) fn colors(&self, dark: bool) -> Colors {
        if dark { self.dark } else { self.light }
    }

    pub(super) fn export(&self, path: &Path) -> io::Result<()> {
        if !path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(valid_name)
        {
            return Err(invalid());
        }
        let mut file = NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
        let mut data = serde_json::to_vec_pretty(self)?;
        data.push(b'\n');
        file.write_all(&data)?;
        file.persist_noclobber(path).map_err(|e| e.error)?;
        Ok(())
    }
}

fn valid_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && !stem.starts_with('.')
        && ext.eq_ignore_ascii_case("json")
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

pub(crate) struct Library {
    pub(crate) folder: Option<PathBuf>,
    pub(crate) active: ThemeFile,
    pub(crate) fallback: bool,
}

impl Library {
    pub(crate) fn restore(folder: Option<PathBuf>, view: &mut Appearance) -> Self {
        let mut library = Self {
            folder,
            active: *PAPER,
            fallback: false,
        };
        if let Some(id) = view.scheme.as_deref() {
            match library.load(id) {
                Ok(file) => library.active = file,
                Err(_) => {
                    library.fallback = true;
                    view.scheme = None;
                }
            }
        }
        library
    }

    pub(crate) fn names(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(dir) = &self.folder
            && let Ok(entries) = fs::read_dir(dir)
        {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string()
                    && valid_name(&name)
                    && entry.file_type().is_ok_and(|t| t.is_file())
                {
                    names.push(name);
                }
            }
        }
        names.sort();
        names
    }

    pub(crate) fn load(&self, id: &str) -> io::Result<ThemeFile> {
        if let Some(file) = builtin(id) {
            return Ok(file);
        }
        if !valid_name(id) {
            return Err(invalid());
        }
        ThemeFile::read(&self.folder.as_ref().ok_or_else(invalid)?.join(id))
    }

    pub(super) fn install(folder: &Path, path: &Path) -> io::Result<(String, ThemeFile)> {
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .filter(|v| valid_name(v))
            .ok_or_else(invalid)?;
        let file = ThemeFile::read(path)?;
        fs::create_dir_all(folder)?;
        let destination = folder.join(name);
        if path.canonicalize()?
            != destination
                .canonicalize()
                .unwrap_or_else(|_| destination.clone())
        {
            file.export(&destination)?;
        }
        Ok((name.to_owned(), file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_round_trip_in_both_modes_with_every_palette() {
        let dir = tempfile::tempdir().unwrap();
        for id in BUILTINS {
            let theme = builtin(id).unwrap();
            for palette in [Palette::Classic, Palette::Lagoon, Palette::Dusk] {
                let theme = theme.with_palette(palette);
                let path = dir.path().join(format!("{id}-{palette:?}.json"));
                theme.export(&path).unwrap();
                let restored = ThemeFile::read(&path).unwrap();
                assert_eq!(
                    serde_json::to_value(theme).unwrap(),
                    serde_json::to_value(restored).unwrap()
                );
                assert!(restored.light.background.l > restored.light.foreground.l);
                assert!(restored.dark.background.l < restored.dark.foreground.l);
            }
        }
    }

    #[test]
    fn invalid_oversized_or_unsupported_themes_are_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("test.json");
        let folder = dir.path().join("themes");
        for data in [
            r##"{"version":2,"light":{"accent":"#cdefab"}}"##,
            r#"{"version":1}"#,
            r#"{"version":1,"light":{}}"#,
            r##"{"version":1,"dark":{"unknown":"#112233"}}"##,
            r##"{"version":1,"dark":{"icons":{"rust":"#错误"}}}"##,
            r#"{"version":1,"light":{"accent":100}}"#,
            r##"{"version":1,"light":{"foreground":"#44556600"}}"##,
            r##"{"version":1,"dark":{"foreground":"#334455","background":"#334455"}}"##,
            r##"{"version":1,"dark":{"syntax":{"string":"#abc"}}}"##,
        ] {
            fs::write(&outside, data).unwrap();
            assert!(Library::install(&folder, &outside).is_err(), "{data}");
        }
        let valid = r##"{"version":1,"light":{"accent":"#cdefab"}}"##;
        fs::write(
            &outside,
            valid.to_owned() + &" ".repeat(SIZE_LIMIT as usize),
        )
        .unwrap();
        assert!(Library::install(&folder, &outside).is_err());
        assert!(!folder.exists());
        fs::write(&outside, format!("\u{feff}{valid}")).unwrap();
        Library::install(&folder, &outside).unwrap();
        assert_eq!(
            Library::install(&folder, &outside).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
    }

    #[test]
    fn restart_uses_only_local_json_and_recovers_from_missing_or_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("themes");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("自定义.json");
        let data = r##"{"version":1,"light":{"accent":"#789abc"}}"##;
        fs::write(&path, data).unwrap();
        fs::write(dir.path().join("escape.json"), data).unwrap();
        let mut view = Appearance {
            scheme: Some("自定义.json".to_owned()),
            font_size: 22,
            ..Default::default()
        };
        let lib = Library::restore(Some(folder.clone()), &mut view);
        assert!(!lib.fallback);
        assert_eq!(lib.active.light.accent, gpui_kit::rgb(0x789abc).into());
        assert_eq!(lib.names(), ["自定义.json"]);
        fs::write(path, "corrupted").unwrap();
        for name in [
            "自定义.json",
            "missing.json",
            "../escape.json",
            r"..\escape.json",
            "bad.json:stream.json",
        ] {
            view.scheme = Some(name.to_owned());
            let lib = Library::restore(Some(folder.clone()), &mut view);
            assert!(lib.fallback);
            assert_eq!(lib.active.light.background, PAPER.light.background);
            assert_eq!(view.scheme, None);
            assert_eq!(view.font_size, 22);
        }
    }
}
