use std::{io, path::Path};

#[derive(Debug, Default)]
pub struct Document {
    pub text: String,
    pub read_only: bool,
}

pub fn load(path: &Path) -> io::Result<Document> {
    let mut text = std::fs::read_to_string(path)?;
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }

    // Detect mixed endings before normalizing the in-memory editing buffer.
    let mut read_only = false;
    if text.contains("\r\n") {
        read_only = text
            .split_inclusive('\n')
            .any(|line| line.ends_with('\n') && !line.ends_with("\r\n"));
        text = text.replace("\r\n", "\n");
    }
    Ok(Document { text, read_only })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_utf8_without_changing_source_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("周五 待办.txt");
        for (source, expected) in [
            ("", ""),
            ("中文\ntext", "中文\ntext"),
            ("\u{feff}周五\r\n待办\r\n", "周五\n待办\n"),
            ("\u{feff}\u{feff}周五", "\u{feff}周五"),
        ] {
            fs::write(&path, source).unwrap();
            let doc = load(&path).unwrap();
            assert_eq!(doc.text, expected);
            assert!(!doc.read_only);
            assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
        }
    }

    #[test]
    fn mixed_line_endings_are_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mixed.txt");
        for source in ["a\r\nb\n", "a\nb\r\n"] {
            fs::write(&path, source).unwrap();
            let doc = load(&path).unwrap();
            assert!(doc.read_only);
            assert_eq!(doc.text, "a\nb\n");
        }
    }

    #[test]
    fn distinguishes_missing_file_from_invalid_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.txt");
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::NotFound);
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), [0xff]);
    }
}
