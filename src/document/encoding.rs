//! Disk encodings. Editor buffers always contain Unicode text.
use super::FileProblem;
use encoding_rs::{GB18030, GBK, UTF_16BE, UTF_16LE};
use std::{borrow::Cow, io};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Gbk,
    Gb18030,
    Utf16Le,
    Utf16LeBom,
    Utf16Be,
    Utf16BeBom,
}

impl Encoding {
    pub const READ: [Self; 5] = [
        Self::Utf8,
        Self::Gbk,
        Self::Gb18030,
        Self::Utf16Le,
        Self::Utf16Be,
    ];
    pub const WRITE: [Self; 8] = [
        Self::Utf8,
        Self::Utf8Bom,
        Self::Gbk,
        Self::Gb18030,
        Self::Utf16LeBom,
        Self::Utf16BeBom,
        Self::Utf16Le,
        Self::Utf16Be,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Gbk => "GBK",
            Self::Gb18030 => "GB18030",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16LeBom => "UTF-16 LE BOM",
            Self::Utf16Be => "UTF-16 BE",
            Self::Utf16BeBom => "UTF-16 BE BOM",
        }
    }

    pub fn without_bom(self) -> Self {
        match self {
            Self::Utf8Bom => Self::Utf8,
            Self::Utf16LeBom => Self::Utf16Le,
            Self::Utf16BeBom => Self::Utf16Be,
            other => other,
        }
    }

    pub(super) fn bom(self) -> &'static [u8] {
        match self {
            Self::Utf8Bom => b"\xef\xbb\xbf",
            Self::Utf16LeBom => b"\xff\xfe",
            Self::Utf16BeBom => b"\xfe\xff",
            _ => b"",
        }
    }

    pub(super) fn decode(bytes: Vec<u8>, requested: Option<Self>) -> io::Result<(String, Self)> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let signature = [Self::Utf8Bom, Self::Utf16LeBom, Self::Utf16BeBom]
            .into_iter()
            .find(|enc| bytes.starts_with(enc.bom()));
        if let (Some(bom), Some(choice)) = (signature, requested)
            && bom.without_bom() != choice.without_bom()
        {
            return Err(invalid());
        }
        let selected = signature.or(requested).or_else(|| guess_utf16(&bytes));
        let (encoding, decoder) = match selected {
            None | Some(Self::Utf8 | Self::Utf8Bom) => {
                let mut text = match String::from_utf8(bytes) {
                    Ok(text) => text,
                    Err(err) if selected.is_none() => return decode_chinese(err.as_bytes(), None),
                    Err(_) => return Err(invalid()),
                };
                if let Some(enc) = signature {
                    text.drain(..enc.bom().len());
                }
                return Ok((text, signature.unwrap_or(Self::Utf8)));
            }
            Some(enc @ (Self::Utf16Le | Self::Utf16LeBom)) => (enc, UTF_16LE),
            Some(enc @ (Self::Utf16Be | Self::Utf16BeBom)) => (enc, UTF_16BE),
            Some(Self::Gbk | Self::Gb18030) => return decode_chinese(&bytes, selected),
        };
        let payload = &bytes[signature.map_or(0, |enc| enc.bom().len())..];
        let text = decoder
            .decode_without_bom_handling_and_without_replacement(payload)
            .ok_or_else(invalid)?;
        Ok((text.into_owned(), encoding))
    }

    pub(super) fn encode(self, text: &str) -> io::Result<Cow<'_, [u8]>> {
        match self {
            Self::Utf8 | Self::Utf8Bom => Ok(Cow::Borrowed(text.as_bytes())),
            Self::Utf16Le | Self::Utf16LeBom => Ok(Cow::Owned(
                text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            )),
            Self::Utf16Be | Self::Utf16BeBom => Ok(Cow::Owned(
                text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            )),
            Self::Gbk | Self::Gb18030 => {
                let codec = if self == Self::Gbk { GBK } else { GB18030 };
                let (bytes, _, errors) = codec.encode(text);
                if errors
                    || codec
                        .decode_without_bom_handling_and_without_replacement(&bytes)
                        .as_deref()
                        != Some(text)
                {
                    return Err(io::Error::other(FileProblem::Unrepresentable(self)));
                }
                Ok(bytes)
            }
        }
    }
}

// Both decoders accept four-byte sequences. Require an exact encoder round trip
// to distinguish the GBK subset and avoid rewriting non-canonical mappings.
fn decode_chinese(bytes: &[u8], requested: Option<Encoding>) -> io::Result<(String, Encoding)> {
    let text = GB18030
        .decode_without_bom_handling_and_without_replacement(bytes)
        .ok_or(io::ErrorKind::InvalidData)?;
    for (encoding, codec) in [(Encoding::Gbk, GBK), (Encoding::Gb18030, GB18030)] {
        if requested.is_some_and(|choice| choice != encoding) {
            continue;
        }
        let (encoded, _, errors) = codec.encode(&text);
        if !errors && encoded == bytes {
            return Ok((text.into_owned(), encoding));
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

// Only infer BOM-less UTF-16 from a repeated, one-sided zero-byte pattern.
// Short and non-ASCII text may require an explicit choice.
fn guess_utf16(bytes: &[u8]) -> Option<Encoding> {
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let sample = &bytes[..bytes.len().min(4096)];
    let mut zeros = [0, 0];
    for pair in sample.as_chunks::<2>().0 {
        zeros[0] += usize::from(pair[0] == 0);
        zeros[1] += usize::from(pair[1] == 0);
    }
    match zeros {
        [0, n] if n >= 2 && n * 6 >= sample.len() => Some(Encoding::Utf16Le),
        [n, 0] if n >= 2 && n * 6 >= sample.len() => Some(Encoding::Utf16Be),
        _ => None,
    }
}
