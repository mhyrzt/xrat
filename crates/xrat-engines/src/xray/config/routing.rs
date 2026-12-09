use serde_json::json;

use super::types::{Outbound, RoutingConfig, RoutingRule, XrayConfig};

#[derive(Debug, Clone)]
pub struct XrayRoutingOptions {
    pub domain_strategy: String,
    pub route_order: Option<String>,
    pub global_proxy: bool,
    pub direct: XrayRouteList,
    pub block: XrayRouteList,
    pub proxy: XrayRouteList,
}

impl Default for XrayRoutingOptions {
    fn default() -> Self {
        Self {
            domain_strategy: String::new(),
            route_order: None,
            global_proxy: true,
            direct: XrayRouteList::default(),
            block: XrayRouteList::default(),
            proxy: XrayRouteList::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct XrayRouteList {
    pub domain: Vec<String>,
    pub ip: Vec<String>,
    pub geosite: Vec<String>,
    pub geoip: Vec<String>,
}

impl XrayRouteList {
    fn domain_rules(&self) -> Vec<String> {
        self.domain
            .iter()
            .cloned()
            .chain(self.geosite.iter().map(|value| prefixed(value, "geosite:")))
            .collect()
    }

    fn ip_rules(&self) -> Vec<String> {
        self.ip
            .iter()
            .cloned()
            .chain(self.geoip.iter().map(|value| prefixed(value, "geoip:")))
            .collect()
    }

    fn is_empty(&self) -> bool {
        self.domain.is_empty()
            && self.ip.is_empty()
            && self.geosite.is_empty()
            && self.geoip.is_empty()
    }
}

pub(super) fn apply_runtime_routing(config: &mut XrayConfig, routing: Option<&XrayRoutingOptions>) {
    let Some(routing) = routing.filter(|routing| {
        !routing.direct.is_empty()
            || !routing.block.is_empty()
            || !routing.proxy.is_empty()
            || !routing.global_proxy
    }) else {
        return;
    };

    let mut rules = Vec::new();
    let mut emitted = [false; 3]; // 0 = direct, 1 = block, 2 = proxy
    if let Some(order) = routing.route_order.as_deref() {
        for part in order.split('-').map(str::trim) {
            match part {
                "direct" if !emitted[0] => {
                    append_route_rules(&mut rules, &routing.direct, "direct");
                    emitted[0] = true;
                }
                "block" if !emitted[1] => {
                    append_route_rules(&mut rules, &routing.block, "block");
                    emitted[1] = true;
                }
                "proxy" if !emitted[2] => {
                    append_route_rules(&mut rules, &routing.proxy, "proxy");
                    emitted[2] = true;
                }
                _ => {}
            }
        }
    }
    if !emitted[0] {
        append_route_rules(&mut rules, &routing.direct, "direct");
    }
    if !emitted[1] {
        append_route_rules(&mut rules, &routing.block, "block");
    }
    if !emitted[2] {
        append_route_rules(&mut rules, &routing.proxy, "proxy");
    }

    if !routing.global_proxy {
        rules.push(RoutingRule {
            kind: "field".to_string(),
            domain: None,
            ip: None,
            port: Some("0-65535".to_string()),
            network: None,
            inbound_tag: None,
            process: None,
            outbound_tag: "direct".to_string(),
        });
    }

    if (!routing.direct.is_empty() || !routing.global_proxy)
        && !config
            .outbounds
            .iter()
            .any(|outbound| outbound.tag == "direct")
    {
        config.outbounds.push(Outbound {
            tag: "direct".to_string(),
            protocol: "freedom".to_string(),
            settings: json!({}),
            stream_settings: None,
            mux: None,
        });
    }
    if !routing.block.is_empty()
        && !config
            .outbounds
            .iter()
            .any(|outbound| outbound.tag == "block")
    {
        config.outbounds.push(Outbound {
            tag: "block".to_string(),
            protocol: "blackhole".to_string(),
            settings: json!({}),
            stream_settings: None,
            mux: None,
        });
    }

    config.routing = Some(RoutingConfig {
        domain_strategy: Some(routing.domain_strategy.clone()),
        rules,
    });
}

fn append_route_rules(rules: &mut Vec<RoutingRule>, routes: &XrayRouteList, outbound_tag: &str) {
    let domains = routes.domain_rules();
    if !domains.is_empty() {
        rules.push(field_rule(Some(domains), None, None, outbound_tag));
    }

    let ips = routes.ip_rules();
    if !ips.is_empty() {
        rules.push(field_rule(None, Some(ips), None, outbound_tag));
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum XrayTunSplitMode {
    #[default]
    All,
    Blacklist,
    Whitelist,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XrayTunSplitOptions {
    pub mode: XrayTunSplitMode,
    pub processes: Vec<String>,
}

pub fn enable_tun_split_routing(config: &mut XrayConfig, split: &XrayTunSplitOptions) {
    if split.mode == XrayTunSplitMode::All {
        return;
    }
    if split.mode == XrayTunSplitMode::Blacklist && split.processes.is_empty() {
        return;
    }

    if !config
        .outbounds
        .iter()
        .any(|outbound| outbound.tag == "direct")
    {
        config.outbounds.push(Outbound {
            tag: "direct".to_string(),
            protocol: "freedom".to_string(),
            settings: json!({}),
            stream_settings: None,
            mux: None,
        });
    }
    if !config
        .outbounds
        .iter()
        .any(|outbound| outbound.tag == "block")
    {
        config.outbounds.push(Outbound {
            tag: "block".to_string(),
            protocol: "blackhole".to_string(),
            settings: json!({}),
            stream_settings: None,
            mux: None,
        });
    }

    let routing = config.routing.get_or_insert_with(|| RoutingConfig {
        domain_strategy: None,
        rules: Vec::new(),
    });

    let mut split_rules = Vec::new();
    if !routing.rules.iter().any(|rule| {
        rule.outbound_tag == "block"
            && rule.port.as_deref() == Some("443")
            && rule.network.as_deref() == Some("udp")
            && rule
                .inbound_tag
                .as_ref()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "tun-in"))
    }) {
        split_rules.push(RoutingRule {
            kind: "field".to_string(),
            domain: None,
            ip: None,
            port: Some("443".to_string()),
            network: Some("udp".to_string()),
            inbound_tag: Some(vec!["tun-in".to_string()]),
            process: None,
            outbound_tag: "block".to_string(),
        });
    }
    if !routing.rules.iter().any(|rule| {
        rule.outbound_tag == "direct"
            && rule
                .process
                .as_ref()
                .is_some_and(|procs| procs.iter().any(|proc| proc == "self/"))
    }) {
        split_rules.push(RoutingRule {
            kind: "field".to_string(),
            domain: None,
            ip: None,
            port: None,
            network: None,
            inbound_tag: Some(vec!["tun-in".to_string()]),
            process: Some(vec!["self/".to_string()]),
            outbound_tag: "direct".to_string(),
        });
    }

    match split.mode {
        XrayTunSplitMode::All => {}
        XrayTunSplitMode::Blacklist => {
            split_rules.push(RoutingRule {
                kind: "field".to_string(),
                domain: None,
                ip: None,
                port: None,
                network: None,
                inbound_tag: Some(vec!["tun-in".to_string()]),
                process: Some(split.processes.clone()),
                outbound_tag: "direct".to_string(),
            });
        }
        XrayTunSplitMode::Whitelist => {
            if !split.processes.is_empty() {
                split_rules.push(RoutingRule {
                    kind: "field".to_string(),
                    domain: None,
                    ip: None,
                    port: None,
                    network: None,
                    inbound_tag: Some(vec!["tun-in".to_string()]),
                    process: Some(split.processes.clone()),
                    outbound_tag: "proxy".to_string(),
                });
            }
            split_rules.push(RoutingRule {
                kind: "field".to_string(),
                domain: None,
                ip: None,
                port: None,
                network: None,
                inbound_tag: Some(vec!["tun-in".to_string()]),
                process: None,
                outbound_tag: "direct".to_string(),
            });
        }
    }
    if let Some(fallback_index) = routing.rules.iter().position(is_global_direct_fallback) {
        routing
            .rules
            .splice(fallback_index..fallback_index, split_rules);
    } else {
        routing.rules.extend(split_rules);
    }
}

fn is_global_direct_fallback(rule: &RoutingRule) -> bool {
    rule.outbound_tag == "direct"
        && rule.port.as_deref() == Some("0-65535")
        && rule.domain.is_none()
        && rule.ip.is_none()
        && rule.network.is_none()
        && rule.inbound_tag.is_none()
        && rule.process.is_none()
}

pub(super) fn field_rule(
    domain: Option<Vec<String>>,
    ip: Option<Vec<String>>,
    inbound_tag: Option<Vec<String>>,
    outbound_tag: &str,
) -> RoutingRule {
    RoutingRule {
        kind: "field".to_string(),
        domain,
        ip,
        port: None,
        network: None,
        inbound_tag,
        process: None,
        outbound_tag: outbound_tag.to_string(),
    }
}

fn prefixed(value: &str, prefix: &str) -> String {
    if value.starts_with(prefix) {
        value.to_string()
    } else {
        format!("{prefix}{value}")
    }
}
