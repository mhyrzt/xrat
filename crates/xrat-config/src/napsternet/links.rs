use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};

use super::util::{percent_quote, urlencode_pairs};

const DEFAULT_REMARK: &str = "NPVS-Extracted";
const DEFAULT_NPVT_REMARK: &str = "NPVT-Extracted";

fn value_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => {
            if *flag {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|value| value != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

fn get_text(object: &Map<String, Value>, key: &str) -> String {
    object.get(key).map(value_text).unwrap_or_default()
}

fn get_truthy_text(object: &Map<String, Value>, key: &str) -> String {
    object
        .get(key)
        .filter(|value| truthy(value))
        .map(value_text)
        .unwrap_or_default()
}

fn first_truthy(object: &Map<String, Value>, keys: &[&str], fallback: Option<&str>) -> String {
    for key in keys {
        if let Some(value) = object.get(*key)
            && truthy(value)
        {
            return value_text(value);
        }
    }
    fallback.map(str::to_string).unwrap_or_default()
}

fn insert_nonempty(query: &mut BTreeMap<String, String>, key: &str, value: &str) {
    if !value.is_empty() {
        query.insert(key.to_string(), value.to_string());
    }
}

fn query_string(query: &BTreeMap<String, String>) -> String {
    let pairs = query
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<Vec<_>>();
    urlencode_pairs(&pairs)
}

fn is_truthy_flag(value: &str) -> bool {
    matches!(value.to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}

fn best_effort_int(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64))
            .unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

pub(crate) fn extract_links_from_json(input: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(input) else {
        return Vec::new();
    };
    extract_links_from_value(&value)
}

pub(crate) fn extract_links_from_value(value: &Value) -> Vec<String> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![value],
        _ => Vec::new(),
    };
    let mut links = Vec::new();
    for item in items {
        if item.is_object() {
            links.extend(item_to_links(item));
        }
    }
    links
}

fn item_to_links(item: &Value) -> Vec<String> {
    let Some(item_obj) = item.as_object() else {
        return Vec::new();
    };
    let profile_value = item_obj
        .get("v2rayProfile")
        .filter(|value| value.is_object())
        .unwrap_or(item);
    let Some(profile) = profile_value.as_object() else {
        return Vec::new();
    };
    let remark = first_truthy(profile, &["remarks", "remark", "ps"], None);
    let remark = if remark.is_empty() {
        first_truthy(item_obj, &["name"], Some(DEFAULT_NPVT_REMARK))
    } else {
        remark
    };

    let v2ray_json = item_obj
        .get("v2rayJson")
        .filter(|value| truthy(value))
        .or_else(|| profile.get("v2rayJson"))
        .and_then(Value::as_str);

    if let Some(v2ray_json) = v2ray_json
        && let Ok(parsed) = serde_json::from_str::<Value>(v2ray_json)
        && let Some(outbounds) = parsed.get("outbounds").and_then(Value::as_array)
    {
        let mut links = Vec::new();
        for outbound in outbounds {
            if let Some(object) = outbound.as_object() {
                let protocol = get_truthy_text(object, "protocol").to_ascii_lowercase();
                if matches!(protocol.as_str(), "trojan" | "vless" | "vmess")
                    && let Some(link) = outbound_to_link(outbound, &remark)
                {
                    links.push(link);
                }
            }
        }
        if !links.is_empty() {
            return links;
        }
    }

    legacy_profile_to_link(profile, item_obj, &remark)
        .into_iter()
        .collect()
}

fn outbound_to_link(outbound: &Value, remark: &str) -> Option<String> {
    let object = outbound.as_object()?;
    let proto = get_truthy_text(object, "protocol").to_ascii_lowercase();
    let settings = object.get("settings").and_then(Value::as_object);
    let stream = object.get("streamSettings").and_then(Value::as_object);
    let network = stream
        .map(|stream| first_truthy(stream, &["network"], Some("tcp")))
        .unwrap_or_else(|| "tcp".to_string());
    let security = stream
        .map(|stream| first_truthy(stream, &["security"], Some("none")))
        .unwrap_or_else(|| "none".to_string());
    let stream = stream.cloned().unwrap_or_default();
    let settings = settings.cloned().unwrap_or_default();

    let mut extra = vec![
        ("type".to_string(), network.clone()),
        ("security".to_string(), security.clone()),
    ];
    if network == "ws"
        && let Some(ws) = stream.get("wsSettings").and_then(Value::as_object)
    {
        if let Some(path) = ws.get("path").and_then(Value::as_str)
            && !path.is_empty()
        {
            extra.push(("path".to_string(), path.to_string()));
        }
        if let Some(host) = ws
            .get("headers")
            .and_then(Value::as_object)
            .and_then(|headers| headers.get("Host"))
            .and_then(Value::as_str)
            && !host.is_empty()
        {
            extra.push(("host".to_string(), host.to_string()));
        }
    }
    if security == "tls"
        && let Some(tls) = stream.get("tlsSettings").and_then(Value::as_object)
    {
        if let Some(sni) = tls.get("serverName").and_then(Value::as_str)
            && !sni.is_empty()
        {
            extra.push(("sni".to_string(), sni.to_string()));
        }
        if let Some(fingerprint) = tls.get("fingerprint").and_then(Value::as_str)
            && !fingerprint.is_empty()
        {
            extra.push(("fp".to_string(), fingerprint.to_string()));
        }
        if let Some(alpn) = tls.get("alpn").and_then(Value::as_array) {
            let joined = alpn
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",");
            if !joined.is_empty() {
                extra.push(("alpn".to_string(), joined));
            }
        }
        extra.push((
            "allowInsecure".to_string(),
            if tls.get("allowInsecure").is_some_and(truthy) {
                "1".to_string()
            } else {
                "0".to_string()
            },
        ));
    }
    let qs = urlencode_pairs(&extra);
    let remark_q = percent_quote(remark, true);

    match proto.as_str() {
        "trojan" => {
            let server = settings
                .get("servers")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(Value::as_object)?;
            let address = server
                .get("address")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let port = server
                .get("port")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let password = server.get("password").map(value_text).unwrap_or_default();
            Some(format!(
                "trojan://{password}@{address}:{port}?{qs}#{remark_q}"
            ))
        }
        "vless" => {
            let vnext = settings
                .get("vnext")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(Value::as_object)?;
            let address = vnext
                .get("address")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let port = vnext
                .get("port")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let user = vnext
                .get("users")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(Value::as_object);
            let uuid = user.map(|user| get_text(user, "id")).unwrap_or_default();
            Some(format!("vless://{uuid}@{address}:{port}?{qs}#{remark_q}"))
        }
        "vmess" => {
            let vnext = settings
                .get("vnext")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(Value::as_object)?;
            let address = vnext
                .get("address")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let port = vnext
                .get("port")
                .filter(|value| truthy(value))
                .map(value_text)?;
            let user = vnext
                .get("users")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .and_then(Value::as_object);
            let id = user.map(|user| get_text(user, "id")).unwrap_or_default();
            let alter_id = user
                .and_then(|user| user.get("alterId"))
                .map(|value| best_effort_int(Some(value)))
                .unwrap_or(0);
            let extra_value = |key: &str| {
                extra
                    .iter()
                    .find(|(candidate, _)| candidate == key)
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default()
            };
            let host = extra_value("host");
            let sni = extra_value("sni");
            let path = extra_value("path");
            let obj = serde_json::json!({
                "v": "2",
                "ps": remark,
                "add": address,
                "port": port,
                "id": id,
                "aid": alter_id.to_string(),
                "scy": "auto",
                "net": network,
                "type": "none",
                "host": host,
                "path": path,
                "tls": security,
                "sni": sni,
            });
            let encoded = STANDARD.encode(obj.to_string().as_bytes());
            Some(format!("vmess://{encoded}"))
        }
        _ => None,
    }
}

fn legacy_profile_to_link(
    profile: &Map<String, Value>,
    item: &Map<String, Value>,
    remark: &str,
) -> Option<String> {
    let server = first_truthy(profile, &["server", "address", "host", "add"], None);
    let port = first_truthy(profile, &["serverPort", "port"], None);
    if server.is_empty() || port.is_empty() {
        return None;
    }
    let proto = first_truthy(profile, &["protocol", "type"], None);
    let mut proto = proto.to_ascii_lowercase();
    if proto.is_empty() {
        proto = get_truthy_text(item, "type").to_ascii_lowercase();
    }

    let network = first_truthy(profile, &["network", "net"], Some("tcp"));
    let path = get_truthy_text(profile, "path");
    let host = get_truthy_text(profile, "host");
    let mut sni = get_truthy_text(profile, "sni");
    if sni.is_empty() {
        sni = host.clone();
    }
    let security = first_truthy(profile, &["security"], Some("tls"));
    let alpn = get_truthy_text(profile, "alpn");
    let fp = first_truthy(profile, &["fingerPrint", "fp"], None);
    let insecure = profile.get("insecure").is_some_and(truthy);
    let pbk = get_truthy_text(profile, "publicKey");
    let sid = get_truthy_text(profile, "shortId");
    let flow = get_truthy_text(profile, "flow");

    let build_query = |extra: Option<(&str, &str)>| {
        let mut query = vec![
            ("type".to_string(), network.clone()),
            ("security".to_string(), security.clone()),
        ];
        for (key, value) in [
            ("sni", &sni),
            ("path", &path),
            ("host", &host),
            ("alpn", &alpn),
            ("fp", &fp),
            ("pbk", &pbk),
            ("sid", &sid),
            ("flow", &flow),
        ] {
            if !value.is_empty() {
                query.push((key.to_string(), value.clone()));
            }
        }
        if let Some((key, value)) = extra {
            query.push((key.to_string(), value.to_string()));
        }
        urlencode_pairs(&query)
    };

    if proto.contains("ss") || proto.contains("shadowsocks") {
        let method = first_truthy(profile, &["method"], Some("aes-256-gcm"));
        let password = get_text(profile, "password");
        let user_info = STANDARD.encode(format!("{method}:{password}").as_bytes());
        let remark_q = percent_quote(remark, true);
        return Some(format!("ss://{user_info}@{server}:{port}#{remark_q}"));
    }

    if proto.contains("trojan")
        || (profile.contains_key("password")
            && !profile.contains_key("uuid")
            && !profile.contains_key("id"))
    {
        let password = get_text(profile, "password");
        let qs = build_query(Some(("allowInsecure", if insecure { "1" } else { "0" })));
        let remark_q = percent_quote(remark, true);
        return Some(format!(
            "trojan://{password}@{server}:{port}?{qs}#{remark_q}"
        ));
    }

    if proto.contains("vless") || profile.contains_key("uuid") || profile.contains_key("flow") {
        let uuid = first_truthy(profile, &["uuid", "id"], None);
        let qs = build_query(None);
        let remark_q = percent_quote(remark, true);
        return Some(format!("vless://{uuid}@{server}:{port}?{qs}#{remark_q}"));
    }

    if proto.contains("vmess") || profile.contains_key("id") {
        let uuid = first_truthy(profile, &["uuid", "id"], None);
        let alter_id = best_effort_int(profile.get("alterId"));
        let tls = if security.is_empty() {
            "none".to_string()
        } else {
            security.clone()
        };
        let obj = serde_json::json!({
            "v": "2",
            "ps": remark,
            "add": server,
            "port": port,
            "id": uuid,
            "aid": alter_id.to_string(),
            "scy": "auto",
            "net": network,
            "type": "none",
            "host": host,
            "path": path,
            "tls": tls,
            "sni": sni,
        });
        let encoded = STANDARD.encode(obj.to_string().as_bytes());
        return Some(format!("vmess://{encoded}"));
    }

    None
}

pub(crate) fn config_to_link(cfg: &Value) -> Option<String> {
    let Some(object) = cfg.as_object() else {
        return Some(cfg.to_string());
    };
    let remarks = first_truthy(object, &["name", "remarks"], Some(DEFAULT_REMARK));
    let address = get_text(object, "address");

    if let Some(profile) = object.get("v2rayProfile").and_then(Value::as_object) {
        return v2ray_profile_to_link(&remarks, &address, profile);
    }
    if let Some(ssh) = object.get("sshConfig").and_then(Value::as_object) {
        return Some(ssh_config_to_link(&remarks, ssh));
    }
    for kind in [
        "socksConfig",
        "socksProfile",
        "httpConfig",
        "httpProfile",
        "proxyConfig",
    ] {
        if let Some(profile) = object.get(kind).and_then(Value::as_object) {
            return Some(proxy_config_to_link(&remarks, &address, kind, profile));
        }
    }
    item_to_links(cfg).into_iter().next()
}

fn v2ray_profile_to_link(
    remarks: &str,
    address: &str,
    profile: &Map<String, Value>,
) -> Option<String> {
    let string_map: BTreeMap<String, String> = profile
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                if value.is_null() {
                    String::new()
                } else {
                    value_text(value)
                },
            )
        })
        .collect();
    let get = |key: &str| -> String { string_map.get(key).cloned().unwrap_or_default() };
    let host = first_value(&[get("server"), address.to_string()]);
    let port = first_value(&[get("serverPort"), get("port")])
        .parse::<u32>()
        .ok()?;
    let config_type = get("configType").parse::<i64>().unwrap_or(0);
    let profile_remarks = first_value(&[get("remarks"), remarks.to_string()]);
    match config_type {
        1 => Some(vmess_link(&host, port, &profile_remarks, &string_map)),
        5 => Some(vless_link(&host, port, &profile_remarks, &string_map)),
        6 => Some(trojan_link(&host, port, &profile_remarks, &string_map)),
        3 => Some(shadowsocks_link(&host, port, &profile_remarks, &string_map)),
        _ => item_to_links(&Value::Object(profile.clone()))
            .into_iter()
            .next(),
    }
}

fn first_value(values: &[String]) -> String {
    values
        .iter()
        .find(|value| !value.is_empty())
        .cloned()
        .unwrap_or_default()
}

fn p<'a>(map: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    map.get(key).map(String::as_str).unwrap_or("")
}

fn or_default<'a>(value: &'a str, default: &'a str) -> &'a str {
    if value.is_empty() { default } else { value }
}

fn vless_link(host: &str, port: u32, remarks: &str, profile: &BTreeMap<String, String>) -> String {
    let network = or_default(p(profile, "network"), "tcp");
    let security = or_default(p(profile, "security"), "none");
    let mut query = BTreeMap::new();
    query.insert("type".to_string(), network.to_string());
    query.insert("security".to_string(), security.to_string());

    match network {
        "ws" => {
            insert_nonempty(&mut query, "path", p(profile, "path"));
            insert_nonempty(&mut query, "host", p(profile, "host"));
        }
        "grpc" => {
            insert_nonempty(&mut query, "serviceName", p(profile, "serviceName"));
            let mode = first_value(&[
                p(profile, "mode").to_string(),
                p(profile, "xhttpMode").to_string(),
            ]);
            query.insert(
                "mode".to_string(),
                if mode.is_empty() {
                    "gun".to_string()
                } else {
                    mode
                },
            );
            insert_nonempty(&mut query, "authority", p(profile, "authority"));
        }
        "kcp" => {
            insert_nonempty(&mut query, "headerType", p(profile, "headerType"));
            insert_nonempty(&mut query, "seed", p(profile, "seed"));
        }
        "xhttp" | "httpupgrade" => {
            insert_nonempty(&mut query, "path", p(profile, "path"));
            insert_nonempty(&mut query, "host", p(profile, "host"));
            let mode = first_value(&[
                p(profile, "xhttpMode").to_string(),
                p(profile, "mode").to_string(),
            ]);
            insert_nonempty(&mut query, "mode", &mode);
            insert_nonempty(&mut query, "extra", p(profile, "xhttpExtra"));
        }
        "tcp" | "raw" => {
            let header_type = p(profile, "headerType");
            if !header_type.is_empty() && header_type != "none" {
                query.insert("headerType".to_string(), header_type.to_string());
                insert_nonempty(&mut query, "host", p(profile, "host"));
                insert_nonempty(&mut query, "path", p(profile, "path"));
            }
        }
        _ => {}
    }

    if security == "tls" {
        insert_nonempty(&mut query, "sni", p(profile, "sni"));
        insert_nonempty(&mut query, "fp", p(profile, "fingerPrint"));
        insert_nonempty(&mut query, "alpn", p(profile, "alpn"));
        if is_truthy_flag(p(profile, "tlsAllowInsecure")) || is_truthy_flag(p(profile, "insecure"))
        {
            query.insert("allowInsecure".to_string(), "1".to_string());
        }
    } else if security == "reality" {
        insert_nonempty(&mut query, "sni", p(profile, "sni"));
        insert_nonempty(&mut query, "fp", p(profile, "fingerPrint"));
        insert_nonempty(&mut query, "pbk", p(profile, "publicKey"));
        insert_nonempty(&mut query, "sid", p(profile, "shortId"));
        insert_nonempty(&mut query, "spx", p(profile, "spiderX"));
    }

    let method = p(profile, "method");
    query.insert(
        "encryption".to_string(),
        if method.trim().is_empty() {
            "none".to_string()
        } else {
            method.to_string()
        },
    );
    insert_nonempty(&mut query, "flow", p(profile, "flow"));

    let qs = query_string(&query);
    let remark_q = percent_quote(remarks, true);
    format!(
        "vless://{}@{host}:{port}?{qs}#{remark_q}",
        p(profile, "password")
    )
}

fn trojan_link(host: &str, port: u32, remarks: &str, profile: &BTreeMap<String, String>) -> String {
    let network = or_default(p(profile, "network"), "tcp");
    let security = or_default(p(profile, "security"), "none");
    let mut query = BTreeMap::new();
    query.insert("type".to_string(), network.to_string());
    query.insert("security".to_string(), security.to_string());
    match network {
        "ws" => {
            insert_nonempty(&mut query, "path", p(profile, "path"));
            insert_nonempty(&mut query, "host", p(profile, "host"));
        }
        "grpc" => {
            insert_nonempty(&mut query, "serviceName", p(profile, "serviceName"));
            let mode = first_value(&[p(profile, "mode").to_string(), "gun".to_string()]);
            query.insert("mode".to_string(), mode);
            insert_nonempty(&mut query, "authority", p(profile, "authority"));
        }
        _ => {}
    }
    if security == "tls" {
        insert_nonempty(&mut query, "sni", p(profile, "sni"));
        insert_nonempty(&mut query, "fp", p(profile, "fingerPrint"));
        insert_nonempty(&mut query, "alpn", p(profile, "alpn"));
        if is_truthy_flag(p(profile, "tlsAllowInsecure")) || is_truthy_flag(p(profile, "insecure"))
        {
            query.insert("allowInsecure".to_string(), "1".to_string());
        }
    }
    insert_nonempty(&mut query, "flow", p(profile, "flow"));
    let qs = query_string(&query);
    let remark_q = percent_quote(remarks, true);
    format!(
        "trojan://{}@{host}:{port}?{qs}#{remark_q}",
        percent_quote(p(profile, "password"), true)
    )
}

fn vmess_link(host: &str, port: u32, remarks: &str, profile: &BTreeMap<String, String>) -> String {
    let mut network = or_default(p(profile, "network"), "tcp").to_string();
    let mut header_type = or_default(p(profile, "headerType"), "none").to_string();
    let mut host_header = p(profile, "host").to_string();
    let mut path = p(profile, "path").to_string();
    if network == "kcp" {
        if path.is_empty() {
            path = p(profile, "seed").to_string();
        }
    } else if network == "grpc" {
        header_type = p(profile, "mode").to_string();
        if path.is_empty() {
            path = p(profile, "serviceName").to_string();
        }
        if host_header.is_empty() {
            host_header = p(profile, "authority").to_string();
        }
    }
    if network.is_empty() {
        network = "tcp".to_string();
    }
    let security = p(profile, "security");
    let tls = if matches!(security, "tls" | "reality") {
        "tls"
    } else {
        ""
    };
    let insecure = if security == "tls" {
        if is_truthy_flag(p(profile, "tlsAllowInsecure")) || is_truthy_flag(p(profile, "insecure"))
        {
            "1"
        } else {
            "0"
        }
    } else {
        ""
    };
    let alter_id = p(profile, "alterId");
    let alter_id = alter_id.parse::<i64>().unwrap_or(0);
    let method = p(profile, "method");
    let obj = serde_json::json!({
        "v": "2",
        "ps": remarks,
        "add": host,
        "port": port.to_string(),
        "id": p(profile, "password"),
        "aid": alter_id.to_string(),
        "scy": if method.is_empty() { "auto" } else { method },
        "net": network,
        "type": header_type,
        "host": host_header,
        "path": path,
        "tls": tls,
        "sni": p(profile, "sni"),
        "fp": p(profile, "fingerPrint"),
        "alpn": p(profile, "alpn"),
        "insecure": insecure,
    });
    let encoded = STANDARD.encode(obj.to_string().as_bytes());
    format!("vmess://{encoded}")
}

fn shadowsocks_link(
    host: &str,
    port: u32,
    remarks: &str,
    profile: &BTreeMap<String, String>,
) -> String {
    let method = or_default(p(profile, "method"), "aes-256-gcm");
    let password = p(profile, "password");
    let user_info = STANDARD.encode(format!("{method}:{password}").as_bytes());
    let remark_q = percent_quote(remarks, true);
    format!("ss://{user_info}@{host}:{port}#{remark_q}")
}

fn ssh_config_to_link(remarks: &str, config: &Map<String, Value>) -> String {
    let host = get_text(config, "sshHost");
    let port = get_text(config, "sshPort");
    let target = if port.is_empty() {
        host
    } else {
        format!("{host}:{port}")
    };
    let mut query = BTreeMap::new();
    query.insert("remarks".to_string(), remarks.to_string());
    let config_type = get_truthy_text(config, "sshConfigType");
    insert_nonempty(&mut query, "sshConfigType", &config_type);
    let http_proxy = get_truthy_text(config, "httpProxy");
    insert_nonempty(&mut query, "httpProxy", &http_proxy);
    let qs = query_string(&query);
    let user = percent_quote(&get_text(config, "sshUsername"), true);
    let password = percent_quote(&get_text(config, "sshPassword"), true);
    let payload = get_text(config, "payload");
    format!("ssh://{user}:{password}@{target}?{qs}#{payload}")
}

fn proxy_config_to_link(
    remarks: &str,
    address: &str,
    kind: &str,
    profile: &Map<String, Value>,
) -> String {
    let scheme = kind
        .replace("Config", "")
        .replace("Profile", "")
        .to_ascii_lowercase();
    let host = first_truthy(profile, &["server", "host"], Some(address));
    let port = first_truthy(profile, &["serverPort", "port", "localPort"], None);
    let target = if port.is_empty() {
        host
    } else {
        format!("{host}:{port}")
    };
    let mut pairs = vec![("remarks".to_string(), remarks.to_string())];
    let mut keys = profile.keys().collect::<Vec<_>>();
    keys.sort();
    for key in keys {
        if matches!(
            key.as_str(),
            "remarks" | "server" | "host" | "port" | "serverPort" | "localPort"
        ) {
            continue;
        }
        let value = &profile[key];
        if truthy(value) {
            pairs.push((key.clone(), value_text(value)));
        }
    }
    let qs = urlencode_pairs(&pairs);
    let user = get_text(profile, "username");
    let password = get_text(profile, "password");
    let auth = if !user.is_empty() && !password.is_empty() {
        format!(
            "{}:{}@",
            percent_quote(&user, true),
            percent_quote(&password, true)
        )
    } else if !password.is_empty() {
        format!("{}@", percent_quote(&password, true))
    } else {
        String::new()
    };
    format!("{scheme}://{auth}{target}?{qs}")
}

pub(crate) fn extract_all_links(value: &Value) -> Vec<String> {
    let configs: Vec<&Value> = match value {
        Value::Object(object) => {
            if let Some(items) = object.get("configs").and_then(Value::as_array) {
                items.iter().collect()
            } else {
                vec![value]
            }
        }
        Value::Array(items) => items.iter().collect(),
        _ => Vec::new(),
    };
    let mut links = Vec::new();
    for item in configs {
        if item.is_object() {
            if let Some(link) = config_to_link(item) {
                links.push(link);
            } else {
                links.extend(extract_links_from_value(item));
            }
        }
    }
    links
}
