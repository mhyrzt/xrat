use std::collections::{BTreeMap, HashMap};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use pbkdf2::pbkdf2_hmac;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::gen2::gen2_a16;
use super::links::{
    config_to_link, extract_all_links, extract_links_from_json, extract_links_from_value,
};
use super::util::{b64_decode_any, b64_decode_url, decode_sentinels, walk_decode_sentinels};
use super::whitebox::NpvtDecrypter;
use super::{NapsternetDecoded, NapsternetError, NapsternetFormat};

pub fn decode_npvs(
    input: &[u8],
    password: Option<&str>,
) -> Result<NapsternetDecoded, NapsternetError> {
    let (bytes, text) = normalize_input(input);
    if let Some(text) = &text
        && text.trim_start().starts_with("NPVO1")
    {
        return decrypt_open(text);
    }
    if bytes.len() >= 9 && bytes.starts_with(b"NPVS") {
        match bytes[4] {
            5 => return decrypt_gen2(&bytes, password),
            0 | 1 => return decrypt_v1(&bytes, password),
            _ => {}
        }
    }
    if let Some(text) = &text {
        let trimmed = text.trim_start();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            let decoded_text = decode_sentinels(text);
            if let Ok(object) = serde_json::from_str::<Value>(&decoded_text) {
                let object = walk_decode_sentinels(object);
                let links = extract_all_links(&object);
                let raw_blocks = if links.is_empty() {
                    vec![serde_json::to_string_pretty(&object).unwrap_or_default()]
                } else {
                    Vec::new()
                };
                return Ok(NapsternetDecoded {
                    format: NapsternetFormat::PlainJson,
                    links,
                    raw_blocks,
                    creator_message: None,
                    metadata: None,
                });
            }
        }
    }
    Err(NapsternetError::InvalidFormat(
        "input does not match a supported NPVS format".into(),
    ))
}

fn normalize_input(input: &[u8]) -> (Vec<u8>, Option<String>) {
    match std::str::from_utf8(input) {
        Ok(text) => {
            let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            if let Some(bytes) = b64_decode_any(&clean) {
                if bytes.starts_with(b"NPVS") {
                    return (bytes, Some(text.to_string()));
                }
                if bytes.starts_with(b"NPVO1") {
                    let decoded_text = String::from_utf8_lossy(&bytes).into_owned();
                    return (bytes, Some(decoded_text));
                }
            }
            (input.to_vec(), Some(text.to_string()))
        }
        Err(_) => (input.to_vec(), None),
    }
}

fn decrypt_open(text: &str) -> Result<NapsternetDecoded, NapsternetError> {
    let body = text.trim().replace("NPVO1\n", "").replace("NPVO1", "");
    let body = body.trim();
    if body.is_empty() {
        return Err(NapsternetError::InvalidFormat(
            "the NPVO1 file is empty".into(),
        ));
    }
    let object: Value = serde_json::from_str(body)
        .map_err(|error| NapsternetError::InvalidFormat(error.to_string()))?;
    let object = walk_decode_sentinels(object);
    let configs: Vec<&Value> = match &object {
        Value::Object(map) => map
            .get("configs")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default(),
        Value::Array(items) => items.iter().collect(),
        _ => Vec::new(),
    };
    let mut links = Vec::new();
    for cfg in &configs {
        if let Some(link) = config_to_link(cfg) {
            links.push(link);
        }
    }
    if links.is_empty() && !configs.is_empty() {
        let array = Value::Array(configs.into_iter().cloned().collect());
        links = extract_links_from_value(&array);
    }
    let raw_blocks = if links.is_empty() {
        vec![serde_json::to_string_pretty(&object).unwrap_or_default()]
    } else {
        Vec::new()
    };
    Ok(NapsternetDecoded {
        format: NapsternetFormat::NpvsOpen,
        links,
        raw_blocks,
        creator_message: None,
        metadata: None,
    })
}

fn decrypt_chacha(key: &[u8], nonce: &[u8], ciphertext: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    if key.len() != 32 || nonce.len() != 12 || ciphertext.is_empty() {
        return None;
    }
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .ok()
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_be_bytes(slice.try_into().ok()?))
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_be_bytes(slice.try_into().ok()?))
}

fn policy_messages(policy: Option<&Value>) -> String {
    let Some(policy) = policy.and_then(Value::as_object) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for key in ["displayMessage", "customServerMessage"] {
        if let Some(message) = policy.get(key).and_then(Value::as_str) {
            let trimmed = message.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.replace("\r\n", "\n"));
            }
        }
    }
    parts.join("\n")
}

fn optional_message(message: String) -> Option<String> {
    (!message.is_empty()).then_some(message)
}

fn decrypt_v1(data: &[u8], password: Option<&str>) -> Result<NapsternetDecoded, NapsternetError> {
    let header_len = read_u32_be(data, 5)
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid NPVS header length".into()))?
        as usize;
    let header_end = 9usize
        .checked_add(header_len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid NPVS header length".into()))?;
    let header_raw = &data[9..header_end];
    let header: Value = serde_json::from_slice(header_raw)
        .map_err(|error| NapsternetError::InvalidFormat(error.to_string()))?;
    let header_object = header
        .as_object()
        .ok_or_else(|| NapsternetError::InvalidFormat("NPVS header is not a JSON object".into()))?;

    let body_offset = header_end;
    if body_offset + 16 > data.len() {
        return Err(NapsternetError::InvalidFormat(
            "NPVS body is truncated".into(),
        ));
    }
    let nonce = &data[body_offset..body_offset + 12];
    let body_len = read_u32_be(data, body_offset + 12).unwrap_or(0) as usize;
    let body_start = body_offset + 16;
    let body_end = body_start
        .checked_add(body_len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid NPVS body length".into()))?;
    let body_ct_tag = &data[body_start..body_end];

    let policy = header_object.get("policy");
    let creator_message = policy_messages(policy);

    let mut dek: Option<Vec<u8>> = None;
    let app_key = header_object.get("appKey").and_then(Value::as_object);
    let passphrase = header_object.get("passphrase").and_then(Value::as_object);

    if let Some(app_key) = app_key {
        let salt = app_key
            .get("salt")
            .and_then(Value::as_str)
            .and_then(b64_decode_url);
        let wrap = app_key
            .get("wrap")
            .and_then(Value::as_str)
            .and_then(b64_decode_url);
        if let (Some(salt), Some(wrap)) = (salt, wrap)
            && wrap.len() >= 28
        {
            let decrypter = NpvtDecrypter::new();
            for kdk in decrypter.custodian_kdks(&salt) {
                if let Some(plain) = decrypt_chacha(&kdk, &wrap[..12], &wrap[12..], &salt) {
                    dek = Some(plain);
                    break;
                }
            }
        }
    }

    if dek.is_none()
        && let Some(passphrase) = passphrase
    {
        let Some(password) = password else {
            return Err(NapsternetError::PasswordRequired {
                creator_message: optional_message(creator_message),
            });
        };
        let salt = passphrase
            .get("salt")
            .and_then(Value::as_str)
            .and_then(b64_decode_url)
            .ok_or_else(|| NapsternetError::InvalidFormat("invalid NPVS passphrase salt".into()))?;
        let wrap = passphrase
            .get("wrap")
            .and_then(Value::as_str)
            .and_then(b64_decode_url)
            .ok_or_else(|| NapsternetError::InvalidFormat("invalid NPVS passphrase wrap".into()))?;
        let iterations = passphrase
            .get("iters")
            .and_then(Value::as_u64)
            .unwrap_or(600_000) as u32;
        let mut derived = [0u8; 32];
        pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut derived);
        dek = decrypt_chacha(&derived, &wrap[..12], &wrap[12..], &salt);
        if dek.is_none() {
            return Err(NapsternetError::InvalidPassword);
        }
    }

    let Some(dek) = dek else {
        if passphrase.is_some() && app_key.is_none() {
            return Err(NapsternetError::PasswordRequired {
                creator_message: optional_message(creator_message),
            });
        }
        return Err(NapsternetError::InvalidFormat(
            "unable to recover the NPVS decryption key".into(),
        ));
    };

    let plaintext = decrypt_chacha(&dek, nonce, body_ct_tag, header_raw)
        .ok_or_else(|| NapsternetError::InvalidFormat("failed to decrypt NPVS payload".into()))?;
    let plaintext_text = decode_sentinels(&String::from_utf8_lossy(&plaintext));

    let mut raw_blocks = Vec::new();
    let links = if let Ok(object) = serde_json::from_str::<Value>(&plaintext_text) {
        let object = walk_decode_sentinels(object);
        let links = extract_all_links(&object);
        if links.is_empty() {
            raw_blocks.push(serde_json::to_string_pretty(&object).unwrap_or_default());
        }
        links
    } else {
        let links = extract_links_from_json(&plaintext_text);
        if links.is_empty() {
            raw_blocks.push(plaintext_text);
        }
        links
    };

    let metadata = json!({
        "configId": header_object.get("configId").cloned().unwrap_or(Value::Null),
        "policy": policy.cloned().unwrap_or(Value::Null),
    });
    Ok(NapsternetDecoded {
        format: NapsternetFormat::NpvsV1,
        links,
        raw_blocks,
        creator_message: optional_message(creator_message),
        metadata: Some(metadata),
    })
}

fn decrypt_gen2(data: &[u8], password: Option<&str>) -> Result<NapsternetDecoded, NapsternetError> {
    let header_len = read_u32_be(data, 5)
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid Gen2 header length".into()))?
        as usize;
    let header_end = 9usize
        .checked_add(header_len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid Gen2 header length".into()))?;
    let header = &data[9..header_end];
    if header.is_empty() || header[0] != 1 {
        return Err(NapsternetError::InvalidFormat(
            "unsupported Gen2 header version".into(),
        ));
    }
    if header.len() < 53 {
        return Err(NapsternetError::InvalidFormat(
            "Gen2 header is truncated".into(),
        ));
    }
    let config_id = &header[1..17];
    let method = header[50];
    let recipients = read_u16_be(header, 51).unwrap_or(0) as usize;
    let mut offset = 53 + recipients * (32 + 0x5D);
    let salt;
    let wrap;
    let iterations;
    match method {
        2 => {
            if offset + 78 > header.len() {
                return Err(NapsternetError::InvalidFormat(
                    "Gen2 AppKey header is truncated".into(),
                ));
            }
            salt = header[offset + 2..offset + 18].to_vec();
            wrap = header[offset + 18..offset + 78].to_vec();
            offset += 78;
            iterations = 0;
        }
        1 => {
            if offset + 80 > header.len() {
                return Err(NapsternetError::InvalidFormat(
                    "Gen2 passphrase header is truncated".into(),
                ));
            }
            iterations = read_u32_be(header, offset).unwrap_or(0);
            salt = header[offset + 4..offset + 20].to_vec();
            wrap = header[offset + 20..offset + 80].to_vec();
            offset += 80;
        }
        other => {
            return Err(NapsternetError::InvalidFormat(format!(
                "Gen2 decryption method {other} requires a recipient private key"
            )));
        }
    }
    let meta_len = read_u32_be(header, offset)
        .ok_or_else(|| NapsternetError::InvalidFormat("Gen2 metadata length is missing".into()))?
        as usize;
    let meta_start = offset + 4;
    let meta_end = meta_start
        .checked_add(meta_len)
        .filter(|end| *end <= header.len())
        .ok_or_else(|| NapsternetError::InvalidFormat("Gen2 metadata is truncated".into()))?;
    let meta_blob = &header[meta_start..meta_end];
    let prefix = &header[..offset];

    let nonce_offset = header_end;
    if nonce_offset + 16 > data.len() {
        return Err(NapsternetError::InvalidFormat(
            "Gen2 body is truncated".into(),
        ));
    }
    let nonce = &data[nonce_offset..nonce_offset + 12];
    let body_len = read_u32_be(data, nonce_offset + 12).unwrap_or(0) as usize;
    let body_start = nonce_offset + 16;
    let body_end = body_start
        .checked_add(body_len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| NapsternetError::InvalidFormat("invalid Gen2 body length".into()))?;
    let body = &data[body_start..body_end];

    let kdk: [u8; 32] = if method == 2 {
        let a16 = gen2_a16(&salt);
        let mut hasher = Sha256::new();
        hasher.update(b"npvtunnel/appkey/v2 ");
        hasher.update(a16);
        hasher.update(config_id);
        hasher.finalize().into()
    } else {
        let Some(password) = password else {
            return Err(NapsternetError::PasswordRequired {
                creator_message: None,
            });
        };
        let mut derived = [0u8; 32];
        pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut derived);
        derived
    };

    let dek = decrypt_chacha(&kdk, &wrap[..12], &wrap[12..], &salt).ok_or_else(|| {
        if method == 1 {
            NapsternetError::InvalidPassword
        } else {
            NapsternetError::InvalidFormat("failed to unwrap the Gen2 AppKey".into())
        }
    })?;

    let mut metadata = serde_json::Map::new();
    let mut creator_message = String::new();
    let mut metadata_key = [0u8; 32];
    if Hkdf::<Sha256>::new(Some(nonce), &dek)
        .expand(b"NPVS-v5/metadata", &mut metadata_key)
        .is_ok()
        && let Some(meta_plaintext) = decrypt_chacha(&metadata_key, nonce, meta_blob, prefix)
        && let Ok(Value::Object(parsed)) = serde_json::from_slice::<Value>(&meta_plaintext)
    {
        creator_message = policy_messages(parsed.get("policy"));
        metadata = parsed;
    }

    if body.len() < 38 || &body[..4] != b"NPF\x01" {
        return Err(NapsternetError::InvalidFormat(
            "invalid NPF body format".into(),
        ));
    }
    let content_id = &body[4..36];
    let count = read_u16_be(body, 36).unwrap_or(0) as usize;
    let mut body_offset = 38usize;
    let mut fields: HashMap<u16, Vec<u8>> = HashMap::new();

    for _ in 0..count {
        if body_offset + 6 > body.len() {
            break;
        }
        let seq = read_u16_be(body, body_offset).unwrap_or(0);
        let _flags = read_u16_be(body, body_offset + 2).unwrap_or(0);
        let blob_len = read_u16_be(body, body_offset + 4).unwrap_or(0) as usize;
        let blob_start = body_offset + 6;
        let blob_end = blob_start.saturating_add(blob_len).min(body.len());
        if blob_start > body.len() {
            break;
        }
        let blob = &body[blob_start..blob_end];
        body_offset = body_offset.saturating_add(6 + blob_len);
        if blob.len() < 16 {
            continue;
        }
        let pt_len = blob.len() - 16;
        let mut info = b"NPV-fields-v1/field/".to_vec();
        info.extend_from_slice(&seq.to_be_bytes());
        let mut field_key = [0u8; 32];
        if Hkdf::<Sha256>::new(Some(content_id), &dek)
            .expand(&info, &mut field_key)
            .is_err()
        {
            continue;
        }
        let mut aad = b"NPV-fields-v1/record/".to_vec();
        aad.extend_from_slice(content_id);
        aad.extend_from_slice(&seq.to_be_bytes());
        aad.extend_from_slice(&(pt_len as u32).to_be_bytes());
        let zero_nonce = [0u8; 12];
        if let Some(plaintext) = decrypt_chacha(&field_key, &zero_nonce, blob, &aad) {
            fields.insert(seq, plaintext);
        }
    }

    let mut links = Vec::new();
    if let Some(sentinel) = fields.get(&0xFFFF)
        && let Ok(spec) = serde_json::from_slice::<Value>(sentinel)
        && let Some(configs) = spec.get("configs").and_then(Value::as_array)
    {
        for config in configs {
            let substituted = gen2_substitute(config, &fields);
            if let Some(link) = config_to_link(&substituted) {
                links.push(link);
            }
        }
    }

    let mut raw_blocks = Vec::new();
    if links.is_empty() {
        let mut ordered = BTreeMap::new();
        for (seq, raw) in &fields {
            if *seq == 0xFFFF {
                continue;
            }
            ordered.insert(*seq, gen2_field_text(raw));
        }
        if !ordered.is_empty() {
            let lines = ordered
                .into_iter()
                .map(|(seq, text)| format!("seq={seq}: {text}"))
                .collect::<Vec<_>>()
                .join("\n");
            raw_blocks.push(lines);
        }
    }

    Ok(NapsternetDecoded {
        format: NapsternetFormat::NpvsV2,
        links,
        raw_blocks,
        creator_message: optional_message(creator_message),
        metadata: Some(Value::Object(metadata)),
    })
}

fn gen2_substitute(value: &Value, fields: &HashMap<u16, Vec<u8>>) -> Value {
    match value {
        Value::Number(number) => {
            let seq = number
                .as_i64()
                .or_else(|| number.as_f64().map(|value| value as i64))
                .unwrap_or(0);
            let raw = fields.get(&(seq as u16)).map(Vec::as_slice).unwrap_or(&[]);
            Value::String(decode_sentinels(&gen2_field_text(raw)))
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), gen2_substitute(value, fields)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| gen2_substitute(item, fields))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn gen2_field_text(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw).trim().to_string();
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        serde_json::from_str::<String>(&text)
            .unwrap_or_else(|_| text[1..text.len() - 1].to_string())
    } else {
        text
    }
}
