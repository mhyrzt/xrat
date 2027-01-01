use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use serde_json::Value;

const SENTINEL_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=_-";

pub(crate) fn b64_decode_any(input: &str) -> Option<Vec<u8>> {
    let clean: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    for url_safe in [false, true] {
        for padding in 0..4 {
            let mut candidate = clean.clone();
            candidate.push_str(&"=".repeat(padding));
            let decoded = if url_safe {
                URL_SAFE.decode(candidate.as_bytes())
            } else {
                STANDARD.decode(candidate.as_bytes())
            };
            if let Ok(bytes) = decoded {
                return Some(bytes);
            }
        }
    }
    None
}

pub(crate) fn b64_decode_url(input: &str) -> Option<Vec<u8>> {
    let trimmed = input.trim();
    let padded = match trimmed.len() % 4 {
        0 => trimmed.to_string(),
        2 => format!("{trimmed}=="),
        3 => format!("{trimmed}="),
        _ => trimmed.to_string(),
    };
    URL_SAFE
        .decode(padded.as_bytes())
        .ok()
        .or_else(|| STANDARD.decode(padded.as_bytes()).ok())
}

pub(crate) fn decode_sentinels(input: &str) -> String {
    let prefix = "npvs1:";
    let mut output = String::new();
    let mut remaining = input;
    while let Some(position) = remaining.find(prefix) {
        output.push_str(&remaining[..position]);
        let after = &remaining[position + prefix.len()..];
        let end = after
            .bytes()
            .position(|byte| !SENTINEL_ALPHABET.contains(&byte))
            .unwrap_or(after.len());
        let token = &after[..end];
        if let Some(decoded) = b64_decode_any(token) {
            output.push_str(&String::from_utf8_lossy(&decoded));
        } else {
            output.push_str(prefix);
            output.push_str(token);
        }
        remaining = &after[end..];
    }
    output.push_str(remaining);
    output
}

pub(crate) fn walk_decode_sentinels(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(decode_sentinels(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(walk_decode_sentinels).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, walk_decode_sentinels(value)))
                .collect(),
        ),
        other => other,
    }
}

pub(crate) fn percent_quote(input: &str, safe_slash: bool) -> String {
    let mut output = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-' | b'~');
        if unreserved || (safe_slash && *byte == b'/') {
            output.push(*byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

fn form_quote(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-' | b'~');
        match *byte {
            b' ' => output.push('+'),
            byte if unreserved => output.push(byte as char),
            byte => output.push_str(&format!("%{byte:02X}")),
        }
    }
    output
}

pub(crate) fn urlencode_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(key, value)| format!("{}={}", form_quote(key), form_quote(value)))
        .collect::<Vec<_>>()
        .join("&")
}
