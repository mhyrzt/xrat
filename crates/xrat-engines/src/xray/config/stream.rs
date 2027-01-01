use serde_json::json;
use std::collections::HashMap;

use super::XrayCompatibilityTarget;
use super::extensions::ExtensionResolver;
use super::types::{
    GrpcSettings, HttpUpgradeSettings, KcpSettings, RawSettings, RealitySettings, StreamSettings,
    TlsSettings, WsSettings, XhttpSettings,
};
use xrat_model::{Node, Protocol};

pub(super) fn build_stream_settings(
    node: &Node,
    extensions: &mut ExtensionResolver,
    compatibility: XrayCompatibilityTarget,
) -> Result<Option<StreamSettings>, String> {
    if node.protocol == Protocol::Hy2 {
        return build_hy2_stream_settings(node, extensions, compatibility).map(Some);
    }
    let network = match node.network.to_ascii_lowercase().as_str() {
        "" | "tcp" | "raw" => "raw",
        "ws" | "websocket" => "websocket",
        "kcp" | "mkcp" => "mkcp",
        "splithttp" | "xhttp" => "xhttp",
        "grpc" => "grpc",
        "httpupgrade" => "httpupgrade",
        "hysteria" => "hysteria",
        "http" | "h2" | "h3" | "quic" => {
            return Err(format!("removed Xray transport method {:?}", node.network));
        }
        _ => {
            return Err(format!(
                "unsupported Xray transport method {:?}",
                node.network
            ));
        }
    };

    if matches!(node.protocol, Protocol::Socks5 | Protocol::Http) {
        return Ok(None);
    }
    if !matches!(node.protocol, Protocol::Vless | Protocol::Vmess) {
        let _ = extensions.string("encryption")?;
    }
    let security = match node.tls.as_deref().unwrap_or("none") {
        "" | "none" => Some("none".to_string()),
        "tls" => Some("tls".to_string()),
        "reality" => {
            if !matches!(network, "raw" | "xhttp" | "grpc") {
                return Err(format!(
                    "REALITY is incompatible with Xray transport method {network:?}"
                ));
            }
            Some("reality".to_string())
        }
        value => return Err(format!("unsupported Xray transport security {value:?}")),
    };
    let modern = matches!(compatibility, XrayCompatibilityTarget::PrereleaseV26_7_28);
    let tls_settings = if node.tls.as_deref() == Some("tls") {
        let alpn = extensions.string("alpn")?.map(|value| {
            value
                .split(',')
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
        });
        let allow_insecure = take_allow_insecure(extensions)?;
        Some(TlsSettings {
            server_name: node.sni.clone().unwrap_or_else(|| node.address.clone()),
            allow_insecure: (!modern).then_some(allow_insecure).flatten(),
            fingerprint: extensions.string("fp")?,
            alpn: alpn.filter(|parts| !parts.is_empty()),
            cipher_suites: extensions
                .alias_string("cipherSuites", &["cs"])?
                .filter(|value| !value.is_empty()),
            ech_config_list: extensions.string("ech")?,
            pinned_peer_cert_sha256: extensions
                .alias_string("pcs", &["pinSHA256"])?
                .filter(|value| !value.is_empty()),
            verify_peer_cert_by_name: extensions.string("vcn")?,
        })
    } else {
        None
    };

    let reality_settings = if node.tls.as_deref() == Some("reality") {
        let _ = take_allow_insecure(extensions)?;
        let public_key = extensions
            .alias_string("password", &["pbk"])?
            .filter(|value| !value.is_empty())
            .ok_or("REALITY requires password (link parameter pbk/password)")?;
        Some(RealitySettings {
            server_name: node.sni.clone().unwrap_or_else(|| node.address.clone()),
            public_key,
            short_id: extensions.string("sid")?,
            spider_x: extensions
                .string("spx")?
                .map(|value| decode_percent_once(&value)),
            fingerprint: Some(
                extensions
                    .string("fp")?
                    .unwrap_or_else(|| "chrome".to_string()),
            ),
            mldsa65_verify: extensions.alias_string("mldsa65Verify", &["pqv"])?,
        })
    } else {
        None
    };

    if tls_settings.is_none() {
        let _ = take_allow_insecure(extensions)?;
        let _ = extensions.string("alpn")?;
        let _ = extensions.string("fp")?;
        let _ = extensions.alias_string("cipherSuites", &["cs"])?;
        let _ = extensions.string("ech")?;
        let _ = extensions.alias_string("pcs", &["pinSHA256"])?;
        let _ = extensions.string("vcn")?;
    }
    if reality_settings.is_none() {
        let _ = extensions.alias_string("password", &["pbk"])?;
        let _ = extensions.string("sid")?;
        let _ = extensions.string("spx")?;
        let _ = extensions.alias_string("mldsa65Verify", &["pqv"])?;
    }

    let ws_settings = if network == "websocket" {
        if let Some(header_type) = extensions.alias_string("headerType", &["headertype"])?
            && !matches!(
                header_type.to_ascii_lowercase().as_str(),
                "" | "none" | "tcp"
            )
        {
            return Err(format!(
                "unsupported WebSocket link parameter \"headerType\" value {header_type:?}"
            ));
        }
        let mut headers = HashMap::new();
        if let Some(host) = &node.host {
            headers.insert("Host".to_string(), host.clone());
        }
        if let Some(extra_headers) = extensions.object("headers")? {
            for (key, value) in extra_headers {
                let Some(value) = value.as_str() else {
                    continue;
                };
                if key.eq_ignore_ascii_case("host") && value.is_empty() {
                    continue;
                }
                headers.insert(key, value.to_string());
            }
        }
        Some(WsSettings {
            host: node.host.clone(),
            path: websocket_path(node, extensions)?,
            headers: if headers.is_empty() {
                None
            } else {
                Some(headers)
            },
            heartbeat_period: extensions.u64("heartbeatPeriod")?,
        })
    } else {
        None
    };

    let grpc_settings = if network == "grpc" {
        if let Some(header_type) = extensions.alias_string("headerType", &["headertype"])?
            && !matches!(
                header_type.to_ascii_lowercase().as_str(),
                "" | "none" | "tcp"
            )
        {
            return Err(format!(
                "unsupported gRPC link parameter \"headerType\" value {header_type:?}"
            ));
        }
        let mode = extensions.string("mode")?;
        Some(GrpcSettings {
            service_name: extensions
                .string("serviceName")?
                .or_else(|| node.path.clone())
                .unwrap_or_default(),
            authority: extensions.string("authority")?,
            multi_mode: extensions
                .boolean("multiMode")?
                .or_else(|| mode.map(|value| value == "multi")),
            idle_timeout: extensions.alias_u64("idleTimeout", &["idle_timeout"])?,
            health_check_timeout: extensions
                .alias_u64("healthCheckTimeout", &["health_check_timeout"])?,
            permit_without_stream: extensions
                .alias_bool("permitWithoutStream", &["permit_without_stream"])?,
            initial_windows_size: extensions
                .i64("initial_windows_size")?
                .or(extensions.i64("initialWindowsSize")?),
            user_agent: extensions.alias_string("userAgent", &["user_agent"])?,
        })
    } else {
        None
    };

    let raw_header_type = if network == "raw" {
        extensions.alias_string("headerType", &["headertype"])?
    } else {
        None
    };
    let raw_header_type = raw_header_type.map(|value| value.to_ascii_lowercase());
    if let Some(header_type) = raw_header_type.as_deref()
        && !matches!(header_type, "" | "none" | "tcp" | "http")
    {
        return Err(format!("unsupported Xray raw header type {header_type:?}"));
    }
    let raw_settings = if network == "raw" && raw_header_type.as_deref() == Some("http") {
        Some(RawSettings {
            header: Some(json!({
                "type": "http",
                "request": {
                    "path": [node.path.as_deref().unwrap_or("/")]
                }
            })),
        })
    } else {
        None
    };

    let xhttp_settings = if network == "xhttp" {
        if let Some(header_type) = extensions.alias_string("headerType", &["headertype"])?
            && !matches!(
                header_type.to_ascii_lowercase().as_str(),
                "" | "none" | "tcp"
            )
        {
            return Err(format!(
                "unsupported XHTTP link parameter \"headerType\" value {header_type:?}"
            ));
        }
        let mode = extensions.string("mode")?;
        Some(XhttpSettings {
            host: node.host.clone(),
            path: node.path.clone().unwrap_or_else(|| "/".to_string()),
            extra: build_xhttp_extra(node, mode.as_deref(), extensions)?,
            mode,
        })
    } else {
        None
    };

    if !matches!(network, "grpc" | "xhttp") {
        let _ = extensions.string("mode")?;
    }
    if network != "grpc" {
        let _ = extensions.string("serviceName")?;
    }

    let kcp_settings = if network == "mkcp" {
        let seed = extensions.string("seed")?;
        let header_type = extensions.alias_string("headerType", &["headertype"])?;
        let congestion = extensions.boolean("congestion")?;
        let read_buffer_size = extensions.u64("readBufferSize")?;
        let write_buffer_size = extensions.u64("writeBufferSize")?;
        let cwnd_multiplier = extensions.u64("cwndMultiplier")?;
        let max_sending_window = extensions.u64("maxSendingWindow")?;
        match compatibility {
            XrayCompatibilityTarget::StableV26_3_27
                if cwnd_multiplier.is_some() || max_sending_window.is_some() =>
            {
                return Err(
                    "cwndMultiplier/maxSendingWindow require Xray prerelease v26.7.28".to_string(),
                );
            }
            XrayCompatibilityTarget::StableV26_3_27 if seed.is_some() || header_type.is_some() => {
                return Err(
                    "seed/headerType are parsed by Xray v26.3.27 but rejected during build; use finalmask instead"
                        .to_string(),
                );
            }
            XrayCompatibilityTarget::PrereleaseV26_7_28
                if seed.is_some()
                    || header_type.is_some()
                    || congestion.is_some()
                    || read_buffer_size.is_some()
                    || write_buffer_size.is_some() =>
            {
                return Err(
                    "seed/headerType/congestion/buffer settings are not supported by Xray prerelease v26.7.28"
                        .to_string(),
                );
            }
            _ => {}
        }
        Some(KcpSettings {
            mtu: extensions.u64("mtu")?,
            tti: extensions.u64("tti")?,
            uplink_capacity: extensions.u64("uplinkCapacity")?,
            downlink_capacity: extensions.u64("downlinkCapacity")?,
            congestion,
            read_buffer_size,
            write_buffer_size,
            header: header_type.map(|kind| json!({"type": kind})),
            seed,
            cwnd_multiplier,
            max_sending_window,
        })
    } else {
        None
    };

    let httpupgrade_settings = (network == "httpupgrade").then(|| HttpUpgradeSettings {
        path: node.path.clone().unwrap_or_else(|| "/".to_string()),
        host: node.host.clone(),
        headers: None,
        accept_proxy_protocol: None,
    });

    if network == "hysteria" {
        return Err("Xray Hysteria links require complete hysteriaSettings and are not representable by common share links".to_string());
    }

    let finalmask = extensions.object("fm")?.map(serde_json::Value::Object);

    Ok(Some(StreamSettings {
        network: matches!(compatibility, XrayCompatibilityTarget::StableV26_3_27)
            .then(|| network.to_string())
            .unwrap_or_default(),
        method: matches!(compatibility, XrayCompatibilityTarget::PrereleaseV26_7_28)
            .then(|| network.to_string())
            .unwrap_or_default(),
        security,
        tls_settings,
        reality_settings,
        ws_settings,
        raw_settings,
        kcp_settings,
        grpc_settings,
        xhttp_settings,
        httpupgrade_settings,
        hysteria_settings: None,
        finalmask,
        sockopt: None,
    }))
}

fn build_hy2_stream_settings(
    node: &Node,
    extensions: &mut ExtensionResolver,
    compatibility: XrayCompatibilityTarget,
) -> Result<StreamSettings, String> {
    if node.network != "udp" && node.network != "hysteria" {
        return Err(format!(
            "Hy2 requires udp/hysteria transport, got {:?}",
            node.network
        ));
    }
    if node.tls.as_deref() != Some("tls") {
        return Err("Hy2 requires TLS for Xray Hysteria transport".to_string());
    }
    let auth = node
        .password
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or("Hy2 requires a non-empty authentication password")?;
    let modern = matches!(compatibility, XrayCompatibilityTarget::PrereleaseV26_7_28);
    let _ = extensions.string("security")?;
    let _ = extensions.string("encryption")?;
    let _ = extensions.alias_string("headerType", &["headertype"])?;
    let allow_insecure = take_allow_insecure(extensions)?;
    let alpn = extensions
        .string("alpn")?
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|values| !values.is_empty());
    let pin_sha256 = extensions
        .alias_string("pinSHA256", &["pcs"])?
        .filter(|value| !value.is_empty());
    if pin_sha256.is_some() && matches!(compatibility, XrayCompatibilityTarget::StableV26_3_27) {
        return Err("pinSHA256 requires a patched Xray version (v26.7.11 or newer); stable v26.3.27 has a certificate-pinning vulnerability".to_string());
    }
    let ech = extensions.string("ech")?;
    let fingerprint = extensions.string("fp")?.filter(|value| !value.is_empty());
    let _ = extensions.object("fm")?;
    let tls_settings = TlsSettings {
        server_name: node.sni.clone().unwrap_or_else(|| node.address.clone()),
        allow_insecure: (!modern).then_some(allow_insecure).flatten(),
        fingerprint,
        alpn,
        cipher_suites: None,
        ech_config_list: ech,
        pinned_peer_cert_sha256: pin_sha256,
        verify_peer_cert_by_name: None,
    };
    Ok(StreamSettings {
        network: matches!(compatibility, XrayCompatibilityTarget::StableV26_3_27)
            .then(|| "hysteria".to_string())
            .unwrap_or_default(),
        method: matches!(compatibility, XrayCompatibilityTarget::PrereleaseV26_7_28)
            .then(|| "hysteria".to_string())
            .unwrap_or_default(),
        security: Some("tls".to_string()),
        tls_settings: Some(tls_settings),
        reality_settings: None,
        ws_settings: None,
        raw_settings: None,
        kcp_settings: None,
        grpc_settings: None,
        xhttp_settings: None,
        httpupgrade_settings: None,
        hysteria_settings: Some(json!({"version": 2, "auth": auth})),
        finalmask: None,
        sockopt: None,
    })
}

fn websocket_path(node: &Node, extensions: &mut ExtensionResolver) -> Result<String, String> {
    let mut path = node.path.clone().unwrap_or_else(|| "/".to_string());
    if let Some(early_data) = extensions.u64("ed")? {
        path.push(if path.contains('?') { '&' } else { '?' });
        path.push_str(&format!("ed={early_data}"));
    }
    Ok(path)
}

fn build_xhttp_extra(
    node: &Node,
    mode: Option<&str>,
    extensions: &mut ExtensionResolver,
) -> Result<Option<serde_json::Value>, String> {
    let mut extra = serde_json::Map::new();

    if let Some(value) = extensions.alias_string("x_padding_bytes", &["x_padding bytes"])? {
        extra.insert("xPaddingBytes".to_string(), json!(value));
    }
    if let Some(official) = extensions.object("extra")? {
        extra.extend(official);
    }

    for key in [
        "xPaddingBytes",
        "xPaddingKey",
        "xPaddingHeader",
        "xPaddingPlacement",
        "xPaddingMethod",
        "uplinkHTTPMethod",
        "sessionIDPlacement",
        "sessionIDKey",
        "sessionIDTable",
        "sessionIDLength",
        "seqPlacement",
        "seqKey",
        "uplinkDataPlacement",
        "uplinkDataKey",
        "uplinkChunkSize",
        "scMaxEachPostBytes",
        "scMinPostsIntervalMs",
        "scStreamUpServerSecs",
    ] {
        if let Some(value) = extensions.string(key)? {
            extra.insert(key.to_string(), json!(value));
        }
    }
    for key in ["xPaddingObfsMode", "noGRPCHeader", "noSSEHeader"] {
        if let Some(value) = extensions.boolean(key)? {
            extra.insert(key.to_string(), json!(value));
        }
    }
    for key in ["scMaxBufferedPosts", "serverMaxHeaderBytes"] {
        if let Some(value) = extensions.i64(key)? {
            extra.insert(key.to_string(), json!(value));
        }
    }
    for key in ["headers", "xmux", "downloadSettings"] {
        if let Some(value) = extensions.object(key)? {
            extra.insert(key.to_string(), serde_json::Value::Object(value));
        }
    }

    remove_matching_structural(&mut extra, "host", node.host.as_deref());
    remove_matching_structural(
        &mut extra,
        "path",
        Some(node.path.as_deref().unwrap_or("/")),
    );
    remove_matching_structural(&mut extra, "mode", mode);

    let value = serde_json::Value::Object(extra);
    let value = normalize_integral_floats(value);
    Ok((!value.as_object().is_some_and(|object| object.is_empty())).then_some(value))
}

fn remove_matching_structural(
    extra: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    outer: Option<&str>,
) {
    let Some(value) = extra.remove(key) else {
        return;
    };
    if value.as_str() == outer {
        return;
    }
    tracing::debug!(
        key,
        "ignoring nested XHTTP extra field that conflicts with the outer link parameter"
    );
}

fn normalize_integral_floats(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => {
            if number.is_f64()
                && let Some(float) = number.as_f64()
                && float.fract() == 0.0
                && float >= i64::MIN as f64
                && float <= i64::MAX as f64
            {
                return json!(float as i64);
            }
            serde_json::Value::Number(number)
        }
        serde_json::Value::Array(values) => {
            serde_json::Value::Array(values.into_iter().map(normalize_integral_floats).collect())
        }
        serde_json::Value::Object(values) => serde_json::Value::Object(
            values
                .into_iter()
                .map(|(key, value)| (key, normalize_integral_floats(value)))
                .collect(),
        ),
        other => other,
    }
}

fn take_allow_insecure(extensions: &mut ExtensionResolver) -> Result<Option<bool>, String> {
    extensions.alias_bool(
        "allowInsecure",
        &[
            "insecure",
            "allowinsecure",
            "allow_insecure",
            "allow-insecure",
            "skip-cert-verify",
            "skip_cert_verify",
        ],
    )
}

fn decode_percent_once(value: &str) -> String {
    xrat_config::percent_decode(value)
}
