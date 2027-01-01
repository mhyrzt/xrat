use serde_json::Value;

use super::assets::tables;
use super::gen2::{gen2_a16, sub7dc0};
use super::links::{config_to_link, extract_links_from_json};
use super::util::decode_sentinels;
use super::whitebox::NpvtDecrypter;
use super::{NapsternetError, decode};

const VECTORS: &str = include_str!("testdata/vectors.json");
const FIXTURES: &str = include_str!("testdata/decrypt_fixtures.json");
const LINK_VECTORS: &str = include_str!("testdata/link_vectors.json");

fn decode_b64(text: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .unwrap()
}

fn hex_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for index in (0..text.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&text[index..index + 2], 16).unwrap());
    }
    bytes
}

fn hex_u8(text: &str) -> Vec<u8> {
    hex_bytes(text)
}

#[test]
fn embedded_tables_are_available() {
    assert!(super::tables_available());
}

#[test]
fn whitebox_core_and_ctr_match_python_reference_vectors() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let decrypter = NpvtDecrypter::new();
    let table_data = tables();
    for vector in vectors["cores"].as_array().unwrap() {
        let input: [u8; 16] = hex_u8(vector["in"].as_str().unwrap()).try_into().unwrap();
        let expected = hex_bytes(vector["out"].as_str().unwrap());
        let tlast = match vector["tlast"].as_str().unwrap() {
            "tboxesLastV1" => table_data.tlast_variants[0].as_slice(),
            _ => table_data.tlast.as_slice(),
        };
        assert_eq!(decrypter.core(input, tlast).to_vec(), expected);
    }
    for vector in vectors["ctrs"].as_array().unwrap() {
        let nonce: [u8; 16] = hex_u8(vector["nonce"].as_str().unwrap())
            .try_into()
            .unwrap();
        let data = hex_bytes(vector["data"].as_str().unwrap());
        let expected = hex_bytes(vector["out"].as_str().unwrap());
        assert_eq!(
            decrypter.counter_crypt(&nonce, &data, table_data.tlast.as_slice()),
            expected
        );
    }
}

#[test]
fn gen2_tables_match_python_reference_vectors() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    for vector in vectors["a16"].as_array().unwrap() {
        let salt = hex_bytes(vector["salt"].as_str().unwrap());
        assert_eq!(
            gen2_a16(&salt).to_vec(),
            hex_bytes(vector["out"].as_str().unwrap())
        );
    }
    let block: Vec<u8> = (0..57344)
        .map(|index| ((index * 37 + 11) % 256) as u8)
        .collect();
    for vector in vectors["sub7dc0"].as_array().unwrap() {
        let index = vector["i"].as_u64().unwrap() as u32;
        let args = vector["args"].as_array().unwrap();
        let args = [
            args[0].as_u64().unwrap() as u32,
            args[1].as_u64().unwrap() as u32,
            args[2].as_u64().unwrap() as u32,
            args[3].as_u64().unwrap() as u32,
        ];
        let expected: Vec<u8> = vector["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(
            sub7dc0(&block, index, args[0], args[1], args[2], args[3]).to_vec(),
            expected
        );
    }
}

#[test]
fn sentinel_decoding_matches_python_reference_vectors() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    for vector in vectors["sentinels"].as_array().unwrap() {
        assert_eq!(
            decode_sentinels(vector["in"].as_str().unwrap()),
            vector["out"].as_str().unwrap()
        );
    }
}

#[test]
fn decrypts_all_reference_formats_like_python() {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    for (name, fixture) in fixtures.as_object().unwrap() {
        let bytes = decode_b64(fixture["content_base64"].as_str().unwrap());
        let password = fixture["password"].as_str();
        let decoded =
            decode(&bytes, Some(name), password).unwrap_or_else(|error| panic!("{name}: {error}"));
        let expected_links = fixture["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert_eq!(decoded.links, expected_links, "{name}");
        let expected_message = fixture["creator_message"].as_str().unwrap();
        assert_eq!(
            decoded.creator_message.as_deref().unwrap_or(""),
            expected_message,
            "{name}"
        );
        let expected_raw = fixture["raw_blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert_eq!(decoded.raw_blocks, expected_raw, "{name}");
    }
}

#[test]
fn link_generation_matches_python_reference_vectors() {
    let vectors: Value = serde_json::from_str(LINK_VECTORS).unwrap();
    for (name, vector) in vectors.as_object().unwrap() {
        let input = &vector["input"];
        assert_eq!(
            config_to_link(input).as_deref(),
            vector["link"].as_str(),
            "config link {name}"
        );
        let extracted = extract_links_from_json(&input.to_string());
        let expected = vector["extract"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert_eq!(extracted, expected, "extract links {name}");
    }
}

#[test]
fn decodes_pasted_base64_npvo1_content() {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    let fixture = &fixtures["npvs_open.npvs"];
    let content = fixture["content_base64"].as_str().unwrap();
    let decoded = decode(content.as_bytes(), None, None).unwrap();
    assert_eq!(decoded.format, super::NapsternetFormat::NpvsOpen);
    assert_eq!(decoded.links.len(), 1);
}

#[test]
fn decodes_optional_external_sample() {
    let Ok(path) = std::env::var("XRAT_NPVT_SAMPLE") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let decoded = decode(&bytes, None, None).unwrap();
    assert_eq!(decoded.links.len(), 35);
    assert!(
        decoded
            .links
            .iter()
            .all(|link| link.starts_with("trojan://"))
    );
}

#[test]
fn parses_ssh_share_links_from_decrypter_output() {
    let link = "ssh://user:p%40ss@ssh.example:2222?remarks=SSH%20Node&sshConfigType=1&httpProxy=127.0.0.1%3A8080#payload";
    let node = crate::parse_link(link)
        .unwrap()
        .expect("ssh link should parse");
    assert_eq!(node.protocol, xrat_model::Protocol::Ssh);
    assert_eq!(node.address, "ssh.example");
    assert_eq!(node.port, 2222);
    assert_eq!(node.username.as_deref(), Some("user"));
    assert_eq!(node.password.as_deref(), Some("p@ss"));
    assert_eq!(node.name.as_deref(), Some("SSH Node"));
    assert_eq!(node.extension_string("sshConfigType").as_deref(), Some("1"));
}

#[test]
fn password_protected_fixtures_require_and_validate_password() {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    for name in ["npvs_gen1_password.npvs", "npvs_gen2_password.npvs"] {
        let bytes = decode_b64(fixtures[name]["content_base64"].as_str().unwrap());
        assert!(matches!(
            decode(&bytes, Some(name), None),
            Err(NapsternetError::PasswordRequired { .. })
        ));
        assert_eq!(
            decode(&bytes, Some(name), Some("nope")),
            Err(NapsternetError::InvalidPassword)
        );
    }
}
