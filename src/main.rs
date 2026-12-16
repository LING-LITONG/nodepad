mod document;

use document::Document;
use std::path::{Path, PathBuf};

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let (name, document) = open(path.as_deref())?;
    println!(
        "{name} (read-only: {})\n{}",
        document.read_only, document.text
    );
    Ok(())
}

fn open(path: Option<&Path>) -> Result<(String, Document), String> {
    let Some(path) = path else {
        return Ok(("未命名".into(), Document::default()));
    };
    let document = document::load(path).map_err(|err| {
        let reason = match err.kind() {
            std::io::ErrorKind::InvalidData => {
                "暂不支持该文件的编码，请使用 UTF-8 文本。".to_owned()
            }
            std::io::ErrorKind::NotFound => "文件不存在。".to_owned(),
            _ => err.to_string(),
        };
        format!("{}\n{reason}", path.display())
    })?;
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    Ok((name.into_owned(), document))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_untitled_without_a_path() {
        let (name, document) = open(None).unwrap();
        assert_eq!(name, "未命名");
        assert_eq!(document.text, "");
        assert!(!document.read_only);
    }

    #[test]
    fn opens_the_requested_path_or_reports_why_it_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("周五 待办.txt");
        let missing = open(Some(&path)).unwrap_err();
        assert!(missing.contains("周五 待办.txt"));

        std::fs::write(&path, [0xff]).unwrap();
        let invalid = open(Some(&path)).unwrap_err();
        assert!(invalid.contains("UTF-8"));
        assert!(invalid.contains("周五 待办.txt"));

        std::fs::write(&path, "给花浇水").unwrap();
        let (name, document) = open(Some(&path)).unwrap();
        assert_eq!(name, "周五 待办.txt");
        assert_eq!(document.text, "给花浇水");
    }
}
