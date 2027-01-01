mod assets;
mod gen2;
mod links;
mod npvs;
mod util;
mod whitebox;

#[cfg(test)]
mod tests;

use serde_json::Value;
use thiserror::Error;

pub use assets::tables_available;
pub use npvs::decode_npvs;
pub use whitebox::NpvtDecrypter;

const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NapsternetFormat {
    Npvt,
    NpvsOpen,
    NpvsV1,
    NpvsV2,
    PlainJson,
    Base64,
}

impl NapsternetFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Npvt => "npvt",
            Self::NpvsOpen => "npvs_open",
            Self::NpvsV1 => "npvs_v1",
            Self::NpvsV2 => "npvs_v2",
            Self::PlainJson => "json",
            Self::Base64 => "base64",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NapsternetDecoded {
    pub format: NapsternetFormat,
    pub links: Vec<String>,
    pub raw_blocks: Vec<String>,
    pub creator_message: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum NapsternetError {
    #[error("this file is password-protected; a password is required")]
    PasswordRequired { creator_message: Option<String> },
    #[error("the password for this file is incorrect")]
    InvalidPassword,
    #[error("invalid NPVT/NPVS data: {0}")]
    InvalidFormat(String),
    #[error("input is too large")]
    TooLarge,
}

pub fn looks_like_napsternet(input: &[u8], filename: Option<&str>) -> bool {
    let name = filename.unwrap_or_default().to_ascii_lowercase();
    if name.ends_with(".npvt") || name.ends_with(".npvs") {
        return true;
    }
    if input.starts_with(b"NPVS") || contains_bytes(input, b"NPVT") {
        return true;
    }
    let Ok(text) = std::str::from_utf8(input) else {
        return false;
    };
    let trimmed = text.trim_start();
    if trimmed.starts_with("NPVO1") {
        return true;
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.starts_with("TlBWUw") {
        return true;
    }
    if let Some(decoded) = util::b64_decode_any(&compact)
        && (decoded.starts_with(b"NPVS")
            || decoded.starts_with(b"NPVO1")
            || contains_bytes(&decoded, b"NPVT"))
    {
        return true;
    }
    false
}

pub fn decode(
    input: &[u8],
    filename: Option<&str>,
    password: Option<&str>,
) -> Result<NapsternetDecoded, NapsternetError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(NapsternetError::TooLarge);
    }
    let password = password.filter(|value| !value.is_empty());
    let name = filename.unwrap_or_default().to_ascii_lowercase();
    let forced_npvs = name.ends_with(".npvs");
    let forced_npvt = name.ends_with(".npvt");
    let binary_npvs = input.starts_with(b"NPVS");
    let text = std::str::from_utf8(input).ok().map(str::trim);
    let open_npvs = text.is_some_and(|value| value.trim_start().starts_with("NPVO1"));
    let base64_payload = text.and_then(|value| {
        let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
        util::b64_decode_any(&compact)
    });
    let base64_npvs = base64_payload
        .as_deref()
        .is_some_and(|decoded| decoded.starts_with(b"NPVS") || decoded.starts_with(b"NPVO1"));
    let base64_npvt = base64_payload
        .as_deref()
        .is_some_and(|decoded| contains_bytes(decoded, b"NPVT"));
    let json_text = text.is_some_and(|value| {
        value.trim_start().starts_with('{') || value.trim_start().starts_with('[')
    });

    if forced_npvs || binary_npvs || open_npvs || base64_npvs {
        return npvs::decode_npvs(input, password);
    }
    if forced_npvt || contains_bytes(input, b"NPVT") {
        return decode_npvt(input);
    }
    if base64_npvt {
        return decode_npvt(base64_payload.as_deref().unwrap_or(input));
    }
    if json_text {
        return npvs::decode_npvs(input, password);
    }

    match npvs::decode_npvs(input, password) {
        Ok(decoded) => return Ok(decoded),
        Err(
            error @ (NapsternetError::PasswordRequired { .. } | NapsternetError::InvalidPassword),
        ) => {
            return Err(error);
        }
        Err(_) => {}
    }
    if let Ok(decoded) = decode_npvt(input) {
        return Ok(decoded);
    }
    decode_plain_base64(input)
}

fn decode_npvt(input: &[u8]) -> Result<NapsternetDecoded, NapsternetError> {
    let text = String::from_utf8_lossy(input);
    let decrypter = whitebox::NpvtDecrypter::new();
    let blocks = decrypter.decrypt_text(&text);
    if blocks.is_empty() {
        return Err(NapsternetError::InvalidFormat(
            "no decryptable NPVT blocks were found".into(),
        ));
    }
    let mut links = Vec::new();
    let mut raw_blocks = Vec::new();
    for block in blocks {
        let plain = String::from_utf8_lossy(&block);
        let found = links::extract_links_from_json(&plain);
        if found.is_empty() {
            raw_blocks.push(plain.into_owned());
        } else {
            links.extend(found);
        }
    }
    Ok(NapsternetDecoded {
        format: NapsternetFormat::Npvt,
        links,
        raw_blocks,
        creator_message: None,
        metadata: None,
    })
}

fn decode_plain_base64(input: &[u8]) -> Result<NapsternetDecoded, NapsternetError> {
    let text = String::from_utf8_lossy(input);
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(bytes) = util::b64_decode_any(&compact) else {
        return Err(NapsternetError::InvalidFormat(
            "input is not a supported NPVT/NPVS file".into(),
        ));
    };
    let decoded_text = String::from_utf8_lossy(&bytes);
    let links = links::extract_links_from_json(&decoded_text);
    let raw_blocks = if links.is_empty() {
        vec![decoded_text.into_owned()]
    } else {
        Vec::new()
    };
    Ok(NapsternetDecoded {
        format: NapsternetFormat::Base64,
        links,
        raw_blocks,
        creator_message: None,
        metadata: None,
    })
}

pub(crate) fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}
