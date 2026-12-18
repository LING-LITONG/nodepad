mod encoding;
pub use encoding::Encoding;

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// Preserve the reason across background I/O until the UI formats it.
#[derive(Debug)]
pub enum FileProblem {
    NotFile,
    MixedEndings,
    ReadOnly,
    Unrepresentable(Encoding),
}

impl std::error::Error for FileProblem {}

impl std::fmt::Display for FileProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::i18n::UiLanguage::English.file_problem(self))
    }
}

/// Last successfully loaded or saved text. The live buffer belongs to the editor.
#[derive(Debug, Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    pub text: String,
    pub format: Format,
    pub read_as: Option<Encoding>,
    pub version: Version,
}

/// Compare raw disk bytes, including the BOM and original line endings.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    #[default]
    Missing,
    Content([u8; 32]),
}

impl Version {
    pub fn read(path: &Path) -> io::Result<Self> {
        match fs::metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::Missing),
            Err(e) => return Err(e),
            Ok(meta) if !meta.is_file() => return Err(io::Error::other(FileProblem::NotFile)),
            Ok(_) => {}
        }
        let mut file = File::open(path)?;
        let mut digest = Sha256::new();
        let mut buffer = [0; 16384];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                return Ok(Self::Content(digest.finalize().into()));
            }
            digest.update(&buffer[..n]);
        }
    }
}

pub enum WriteOutcome {
    Saved(Version),
    Conflict(Version),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    pub encoding: Encoding,
    pub endings: Endings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Endings {
    #[cfg_attr(not(windows), default)]
    Lf,
    #[cfg_attr(windows, default)]
    CrLf,
    Mixed,
}

/// Both the requested path (even after deletion) and its resolved target
/// identify an open tab. Run on the background executor, once per path.
pub fn path_keys(path: &Path) -> impl Iterator<Item = PathBuf> {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let resolved = fs::canonicalize(path).ok().filter(|p| p != &absolute);
    std::iter::once(absolute).chain(resolved).map(|path| {
        if cfg!(windows) {
            let mut name = path.into_os_string();
            name.make_ascii_lowercase();
            PathBuf::from(name)
        } else {
            path
        }
    })
}

pub fn load(path: &Path) -> io::Result<Document> {
    load_as(path, None)
}

pub fn load_as(path: &Path, read_as: Option<Encoding>) -> io::Result<Document> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            FileProblem::NotFile,
        ));
    }
    let bytes = fs::read(path)?;
    let version = Version::Content(Sha256::digest(&bytes).into());
    let (mut text, encoding) = Encoding::decode(bytes, read_as)?;
    let endings = if text.contains("\r\n") {
        let mixed = text
            .split_inclusive('\n')
            .any(|line| line.ends_with('\n') && !line.ends_with("\r\n"));
        // Preserve a literal CR just before CRLF. Removing the separator's CR
        // here would make the literal indistinguishable from pasted CRLF on save.
        if !text.contains("\r\r\n") {
            text = text.replace("\r\n", "\n");
        }
        if mixed { Endings::Mixed } else { Endings::CrLf }
    } else if text.contains('\n') {
        Endings::Lf
    } else {
        Endings::default()
    };
    Ok(Document {
        path: Some(path.to_owned()),
        text,
        format: Format { encoding, endings },
        read_as,
        version,
    })
}

impl Format {
    pub fn read_only(self) -> bool {
        self.endings == Endings::Mixed
    }

    #[cfg(test)]
    fn write(self, path: &Path, text: &str) -> io::Result<()> {
        self.write_checked(path, text, None).map(|_| ())
    }

    pub fn write_checked(
        self,
        path: &Path,
        text: &str,
        expected: Option<Version>,
    ) -> io::Result<WriteOutcome> {
        if self.read_only() {
            return Err(io::Error::other(FileProblem::MixedEndings));
        }
        replace_file(path, expected, |file| {
            // Clipboard text may include CRLF even when the editor uses LF.
            let normalized;
            let text = if text.contains("\r\n") {
                normalized = text.replace("\r\n", "\n");
                normalized.as_str()
            } else {
                text
            };
            let crlf;
            let text = if self.endings == Endings::CrLf {
                crlf = text.replace('\n', "\r\n");
                crlf.as_str()
            } else {
                text
            };
            let bytes = self.encoding.encode(text)?;
            let bom = self.encoding.bom();
            file.write_all(bom)?;
            file.write_all(&bytes)?;
            let mut digest = Sha256::new();
            digest.update(bom);
            digest.update(&bytes);
            Ok(Version::Content(digest.finalize().into()))
        })
    }
}

// Stage the entire file beside the destination so that an error before the
// final rename cannot truncate the original, even when running out of space.
fn replace_file(
    path: &Path,
    expected: Option<Version>,
    write: impl FnOnce(&mut File) -> io::Result<Version>,
) -> io::Result<WriteOutcome> {
    let permissions = match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => return Err(io::Error::other(FileProblem::NotFile)),
        Ok(meta) if meta.permissions().readonly() => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                FileProblem::ReadOnly,
            ));
        }
        Ok(meta) => Some(meta.permissions()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(err),
    };
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let mut temp = NamedTempFile::new_in(directory)?;
    let version = write(temp.as_file_mut())?;
    if let Some(permissions) = permissions {
        temp.as_file().set_permissions(permissions)?;
    }
    temp.as_file().sync_all()?;
    if let Some(expected) = expected {
        let actual = Version::read(path)?;
        if actual != expected {
            return Ok(WriteOutcome::Conflict(actual));
        }
    }
    if expected == Some(Version::Missing) {
        temp.persist_noclobber(path).map_err(|err| err.error)?;
    } else {
        temp.persist(path).map_err(|err| err.error)?;
    }
    Ok(WriteOutcome::Saved(version))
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
            assert!(!doc.format.read_only());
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
            assert!(doc.format.read_only());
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

    #[test]
    fn edits_just_one_line_and_preserves_original_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("周五 待办.txt");
        for bom in ["", "\u{feff}"] {
            for eol in ["\n", "\r\n"] {
                for end in ["", eol] {
                    let original = format!("{bom}第一行{eol}abc{eol}末尾{end}");
                    fs::write(&path, &original).unwrap();
                    let doc = load(&path).unwrap();
                    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
                    let edited = doc.text.replace("abc", "修改");
                    doc.format.write(&path, &edited).unwrap();
                    assert_eq!(
                        fs::read(&path).unwrap(),
                        original.replace("abc", "修改").as_bytes()
                    );
                    assert_eq!(load(&path).unwrap().text, edited);
                }
            }
        }
    }

    #[test]
    fn preserves_empty_files_and_single_line_bom_on_save_as() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source");
        let copy = dir.path().join("copy");
        for sample in ["", "\u{feff}", "周五", "\u{feff}\u{feff}周五"] {
            fs::write(&path, sample).unwrap();
            let doc = load(&path).unwrap();
            doc.format.write(&copy, &doc.text).unwrap();
            assert_eq!(fs::read(&copy).unwrap(), sample.as_bytes());
            assert_eq!(fs::read(&path).unwrap(), sample.as_bytes());
        }
    }

    #[test]
    fn new_documents_use_platform_line_endings_without_bom() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("新 文档.txt");
        Document::default().format.write(&path, "甲\n乙\n").unwrap();
        let expected = if cfg!(windows) {
            "甲\r\n乙\r\n"
        } else {
            "甲\n乙\n"
        };
        assert_eq!(fs::read(&path).unwrap(), expected.as_bytes());
    }

    #[test]
    fn mixed_line_endings_cannot_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mixed");
        fs::write(&path, b"a\nabc\r\n").unwrap();
        let doc = load(&path).unwrap();
        assert!(doc.format.write(&path, "new").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"a\nabc\r\n");
    }

    #[test]
    fn interrupted_write_does_not_touch_original_or_leave_temporary_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("target");
        fs::write(&path, "原文").unwrap();
        let result = replace_file(&path, None, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("simulated write failure"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "原文");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn normalizes_pasted_crlf_without_doubling_carriage_returns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("paste.txt");
        for eol in ["\n", "\r\n"] {
            fs::write(&path, format!("first{eol}second")).unwrap();
            let format = load(&path).unwrap().format;
            format.write(&path, "first\na\r\nb\r\nsecond").unwrap();
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                ["first", "a", "b", "second"].join(eol)
            );
        }
    }

    #[test]
    fn preserves_literal_carriage_return_before_a_crlf_separator() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("literal-cr.txt");
        fs::write(&path, b"one\r\r\ntwo\r\n").unwrap();
        let doc = load(&path).unwrap();
        doc.format
            .write(&path, &doc.text.replace("two", "changed"))
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"one\r\r\nchanged\r\n");
    }

    #[test]
    fn read_only_target_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("只读.txt");
        fs::write(&path, "原文").unwrap();
        let permissions = path.metadata().unwrap().permissions();
        let mut locked = permissions.clone();
        locked.set_readonly(true);
        fs::set_permissions(&path, locked).unwrap();
        let result = Document::default().format.write(&path, "修改");
        fs::set_permissions(&path, permissions).unwrap();
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "原文");
    }
}

#[cfg(test)]
mod encoding_tests {
    use super::*;

    #[test]
    fn editing_preserves_source_encoding_and_hashes_the_written_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("旧工程.cpp");
        for (bytes, text, suffix) in [
            (&b"\xd6\xd0\xce\xc4\r\n"[..], "中文\n", &b"!"[..]),
            (b"\x94\x39\xfc\x36\n", "😀\n", b"!"),
            (
                b"\xff\xfe\x2d\x4e\x3d\xd8\x00\xde\x0d\0\x0a\0",
                "中😀\n",
                b"!\0",
            ),
            (
                b"\xfe\xff\x4e\x2d\xd8\x3d\xde\x00\x00\x0a",
                "中😀\n",
                b"\0!",
            ),
            (b"a\0b\0c\0", "abc", b"!\0"),
            (b"\0a\0b\0c", "abc", b"\0!"),
            (b"\xff\xfe", "", b"!\0"),
            (b"\xfe\xff\xfe\xff", "\u{feff}", b"\0!"),
        ] {
            fs::write(&path, bytes).unwrap();
            let doc = load(&path).unwrap();
            assert_eq!(doc.text, text);
            assert_eq!(doc.version, Version::read(&path).unwrap());
            let result = doc
                .format
                .write_checked(&path, &format!("{text}!"), Some(doc.version))
                .unwrap();
            let WriteOutcome::Saved(version) = result else {
                panic!("false conflict")
            };
            assert_eq!(version, Version::read(&path).unwrap());
            assert_eq!(fs::read(&path).unwrap(), [bytes, suffix].concat());
        }
    }

    #[test]
    fn malformed_input_and_lossy_gbk_saves_leave_disk_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        for bytes in [
            &b"\xff\xfeA"[..],
            b"\xfe\xff\xd8\x00",
            b"\xff\xfe\0\xdc",
            b"\xef\xbb\xbf\xd6\xd0",
            b"\x81",
        ] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        fs::write(&path, b"\xd6\xd0").unwrap();
        let doc = load(&path).unwrap();
        assert!(doc.format.write(&path, "中😀").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"\xd6\xd0");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn explicit_reading_requires_matching_bom_and_valid_byte_sequences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        for (bytes, choice) in [
            (&b"\x94\x39\xfc\x36"[..], Encoding::Gbk),
            (b"\xff\xfe\x61\x00", Encoding::Utf16Be),
            (b"\xef\xbb\xbfOK", Encoding::Gbk),
            (b"\x2d\x4e\x87", Encoding::Utf16Le),
            (b"\x81\x30", Encoding::Gb18030),
        ] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(
                load_as(&path, Some(choice)).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        fs::write(&path, b"\x4e\x2d\x65\x87").unwrap();
        let doc = load_as(&path, Some(Encoding::Utf16Be)).unwrap();
        assert_eq!(doc.text, "中文");
        doc.format.write(&path, "文中").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"\x65\x87\x4e\x2d");
    }
}
