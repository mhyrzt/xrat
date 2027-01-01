use url::Url;

use crate::ConfigParseError;
use xrat_model::{Node, Protocol};
use xrat_support::decode::b64_decode_text;

use super::super::parsing_helpers::{empty_to_none, percent_decode, query_extensions};

pub fn parse_ss(line: &str) -> Result<Node, ConfigParseError> {
    let parsed = Url::parse(line)?;
    let address = parsed
        .host_str()
        .ok_or(ConfigParseError::MissingAddressOrPort)?
        .to_string();
    let port = parsed
        .port()
        .ok_or(ConfigParseError::MissingAddressOrPort)?;
    let userinfo = parsed.username();
    if userinfo.is_empty() {
        return Err(ConfigParseError::MissingBase64Userinfo);
    }
    let decoded_userinfo = percent_decode(userinfo);
    if uuid::Uuid::parse_str(&decoded_userinfo).is_ok()
        && parsed.query().is_some_and(|query| {
            [
                "security",
                "encryption",
                "pbk",
                "flow",
                "type",
                "headerType",
            ]
            .iter()
            .any(|key| {
                query
                    .split('&')
                    .any(|pair| pair.starts_with(&format!("{key}=")))
            })
        })
    {
        let vless_line = format!("vless://{}", line.trim_start_matches("ss://"));
        return super::parse_vless(&vless_line);
    }

    let decoded = b64_decode_text(&decoded_userinfo)?;
    let (method, password) = decoded
        .split_once(':')
        .ok_or(ConfigParseError::InvalidShadowsocksUserinfo)?;

    Ok(Node {
        protocol: Protocol::Ss,
        address,
        port,
        username: None,
        uuid: None,
        password: Some(password.to_string()),
        method: Some(method.to_string()),
        network: "tcp".to_string(),
        tls: None,
        sni: None,
        host: None,
        path: None,
        name: parsed
            .fragment()
            .map(percent_decode)
            .and_then(empty_to_none),
        extensions: query_extensions(parsed.query().unwrap_or_default(), &[]),
        raw_config: line.to_string(),
    })
}
