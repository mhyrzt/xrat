use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HappParseError {
    #[error("link scheme is not happ://")]
    InvalidScheme,
    #[error("link path is not routing/add or routing/onadd")]
    InvalidAction,
    #[error("missing base64 routing payload")]
    EmptyPayload,
    #[error("routing profile name cannot be empty")]
    EmptyName,
    #[error("base64 decoding failed: {0}")]
    Base64(String),
    #[error("json parsing failed: {0}")]
    Json(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HappRoutingAction {
    Add,
    OnAdd,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct HappRoutingPayload {
    pub name: String,
    #[serde(
        default = "default_global_proxy",
        deserialize_with = "deserialize_bool_or_string"
    )]
    pub global_proxy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain_strategy: Option<String>,
    #[serde(default)]
    pub direct_sites: Vec<String>,
    #[serde(default)]
    pub direct_ip: Vec<String>,
    #[serde(default)]
    pub proxy_sites: Vec<String>,
    #[serde(default)]
    pub proxy_ip: Vec<String>,
    #[serde(default)]
    pub block_sites: Vec<String>,
    #[serde(default)]
    pub block_ip: Vec<String>,
}

fn default_global_proxy() -> bool {
    true
}

fn deserialize_bool_or_string<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Bool(flag) => Ok(flag),
        serde_json::Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            other => Err(serde::de::Error::custom(format!(
                "invalid boolean string {other:?}"
            ))),
        },
        serde_json::Value::Number(num) => match num.as_u64() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(serde::de::Error::custom("GlobalProxy must be 0 or 1")),
        },
        other => Err(serde::de::Error::custom(format!(
            "expected boolean or string, got {other:?}"
        ))),
    }
}

/// Returns true if the trimmed input starts with `happ://` (case-insensitive).
pub fn is_happ_routing_link(input: &str) -> bool {
    let trimmed = input.trim();
    trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("happ://"))
}

fn strip_ascii_prefix<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let head = value.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &value[prefix.len()..])
}

/// Parses a `happ://routing/add/<base64>` or `happ://routing/onadd/<base64>` link.
pub fn parse_happ_routing_link(
    link: &str,
) -> Result<(HappRoutingAction, HappRoutingPayload), HappParseError> {
    let link = link.trim();
    let Some(remainder) = strip_ascii_prefix(link, "happ://") else {
        return Err(HappParseError::InvalidScheme);
    };

    let (action, b64_payload) = if let Some(payload) = strip_ascii_prefix(remainder, "routing/add/")
        .or_else(|| strip_ascii_prefix(remainder, "routing/add"))
    {
        (HappRoutingAction::Add, payload.trim_start_matches('/'))
    } else if let Some(payload) = strip_ascii_prefix(remainder, "routing/onadd/")
        .or_else(|| strip_ascii_prefix(remainder, "routing/onadd"))
    {
        (HappRoutingAction::OnAdd, payload.trim_start_matches('/'))
    } else {
        return Err(HappParseError::InvalidAction);
    };

    let b64_payload = b64_payload.trim();
    if b64_payload.is_empty() {
        return Err(HappParseError::EmptyPayload);
    }

    let decoded_text = xrat_support::decode::b64_decode_text(b64_payload)
        .map_err(|err| HappParseError::Base64(err.to_string()))?;

    let mut payload: HappRoutingPayload =
        serde_json::from_str(&decoded_text).map_err(|err| HappParseError::Json(err.to_string()))?;
    payload.name = payload.name.trim().to_string();
    if payload.name.is_empty() {
        return Err(HappParseError::EmptyName);
    }

    Ok((action, payload))
}

/// Encodes a `HappRoutingPayload` into a `happ://routing/(add|onadd)/<base64>` link.
pub fn encode_happ_routing_link(
    payload: &HappRoutingPayload,
    on_add: bool,
) -> Result<String, HappParseError> {
    use base64::Engine;

    let json_text =
        serde_json::to_string(payload).map_err(|err| HappParseError::Json(err.to_string()))?;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json_text.as_bytes());
    let action_str = if on_add {
        "routing/onadd"
    } else {
        "routing/add"
    };
    Ok(format!("happ://{action_str}/{b64}"))
}

/// Normalized category split for sites and IPs into domain/geosite and ip/geoip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitRules {
    pub domain: Vec<String>,
    pub geosite: Vec<String>,
    pub ip: Vec<String>,
    pub geoip: Vec<String>,
}

pub fn split_site_rules(sites: &[String]) -> (Vec<String>, Vec<String>) {
    let mut domain = Vec::new();
    let mut geosite = Vec::new();
    for site in sites {
        let trimmed = site.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(category) = trimmed.strip_prefix("geosite:") {
            let category = category.trim();
            if !category.is_empty() {
                geosite.push(category.to_string());
            }
        } else {
            domain.push(trimmed.to_string());
        }
    }
    (domain, geosite)
}

pub fn split_ip_rules(ips: &[String]) -> (Vec<String>, Vec<String>) {
    let mut ip = Vec::new();
    let mut geoip = Vec::new();
    for entry in ips {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(category) = trimmed.strip_prefix("geoip:") {
            let category = category.trim();
            if !category.is_empty() {
                geoip.push(category.to_string());
            }
        } else {
            ip.push(trimmed.to_string());
        }
    }
    (ip, geoip)
}

pub fn split_rules(sites: &[String], ips: &[String]) -> SplitRules {
    let (domain, geosite) = split_site_rules(sites);
    let (ip, geoip) = split_ip_rules(ips);
    SplitRules {
        domain,
        geosite,
        ip,
        geoip,
    }
}
