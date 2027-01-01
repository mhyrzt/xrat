use url::Url;

use crate::ConfigParseError;
use xrat_model::{Node, Protocol};

use super::super::parsing_helpers::{
    empty_to_none, parse_query_pairs, password_or_none, percent_decode, query_extensions,
    username_or_none,
};

pub fn parse_ssh(line: &str) -> Result<Node, ConfigParseError> {
    let parsed = Url::parse(line)?;
    let address = parsed
        .host_str()
        .ok_or(ConfigParseError::MissingAddressOrPort)?
        .to_string();
    let port = parsed.port().unwrap_or(22);
    let query = parse_query_pairs(parsed.query().unwrap_or_default());
    let name = query
        .get("remarks")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            parsed
                .fragment()
                .map(percent_decode)
                .and_then(empty_to_none)
        });

    Ok(Node {
        protocol: Protocol::Ssh,
        address,
        port,
        username: username_or_none(&parsed),
        uuid: None,
        password: password_or_none(&parsed),
        method: None,
        network: "tcp".to_string(),
        tls: None,
        sni: None,
        host: None,
        path: None,
        name,
        extensions: query_extensions(parsed.query().unwrap_or_default(), &["remarks"]),
        raw_config: line.to_string(),
    })
}
