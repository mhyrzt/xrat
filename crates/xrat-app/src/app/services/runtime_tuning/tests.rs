use super::prelude::*;
use super::singbox::*;
use super::xray::*;

use std::collections::BTreeMap;

#[test]
fn parses_xray_version_from_banner() {
    assert_eq!(
        parse_xray_version(
            "Xray 26.3.27 (Xray, Penetrates Everything.) d2758a0 (go1.26.1 linux/amd64)"
        ),
        Some((26, 3, 27))
    );
    assert_eq!(parse_xray_version("Xray 26.7.28"), Some((26, 7, 28)));
    assert_eq!(parse_xray_version("no version here"), None);
}

#[test]
fn xray_compatibility_uses_version_order_not_exact_banner_match() {
    use xrat_engines::xray::XrayCompatibilityTarget;

    assert_eq!(
        compatibility_for_version((26, 3, 27)),
        XrayCompatibilityTarget::StableV26_3_27
    );
    assert_eq!(
        compatibility_for_version((26, 7, 28)),
        XrayCompatibilityTarget::PrereleaseV26_7_28
    );
    assert_eq!(
        compatibility_for_version((26, 9, 30)),
        XrayCompatibilityTarget::PrereleaseV26_7_28
    );
    assert_eq!(
        compatibility_for_version((26, 11, 9)),
        XrayCompatibilityTarget::PrereleaseV26_7_28
    );
}

#[test]
fn default_dns_settings_are_omitted_from_generated_options() {
    let dns = DnsSettings::default();
    let mut xray = XrayGenOptions::default();

    apply_xray_dns_options(&mut xray, &dns).expect("default Xray DNS should be accepted");

    assert!(xray.dns.is_none());
    assert!(
        build_singbox_dns_options(&dns)
            .expect("default sing-box DNS should be accepted")
            .is_none()
    );
}

#[test]
fn xray_dns_mapping_preserves_documented_wire_fields() {
    let mut dns = DnsSettings {
        query_strategy: "UseIPv6".to_string(),
        servers: vec!["8.8.8.8".to_string()],
        use_system_hosts: false,
        disable_cache: true,
        disable_fallback: true,
        enable_parallel_query: false,
        ..Default::default()
    };
    dns.hosts.insert(
        "full:example.test".to_string(),
        DnsHostValue::Many(vec!["192.0.2.10".to_string(), "2001:db8::10".to_string()]),
    );

    let mut options = XrayGenOptions::default();
    apply_xray_dns_options(&mut options, &dns).expect("Xray DNS should map");
    let value = serde_json::to_value(options.dns.expect("DNS output")).unwrap();

    assert_eq!(value["queryStrategy"], "UseIPv6");
    assert_eq!(value["servers"], serde_json::json!(["8.8.8.8"]));
    assert_eq!(value["useSystemHosts"], false);
    assert_eq!(value["disableCache"], true);
    assert_eq!(value["disableFallback"], true);
    assert_eq!(value["enableParallelQuery"], false);
    assert_eq!(
        value["hosts"]["full:example.test"],
        serde_json::json!(["192.0.2.10", "2001:db8::10"])
    );
}

#[test]
fn singbox_dns_mapping_uses_typed_servers_and_safe_fallbacks() {
    let mut dns = DnsSettings {
        query_strategy: "UseIPv4".to_string(),
        servers: vec![
            "8.8.8.8".to_string(),
            "https://dns.google/dns-query".to_string(),
        ],
        use_system_hosts: false,
        disable_cache: true,
        ..Default::default()
    };
    dns.hosts.insert(
        "full:example.test".to_string(),
        DnsHostValue::One("192.0.2.10".to_string()),
    );

    let output = build_singbox_dns_options(&dns)
        .expect("sing-box DNS should map")
        .expect("non-default DNS should be emitted");
    let value = serde_json::to_value(output).unwrap();

    assert_eq!(value["strategy"], "ipv4_only");
    assert_eq!(value["disable_cache"], true);
    assert_eq!(value["final"], "xrat-dns-0");
    assert_eq!(value["servers"][0]["type"], "udp");
    assert_eq!(value["servers"][1]["type"], "https");
    assert_eq!(value["servers"][1]["path"], "/dns-query");
    assert_eq!(
        value["servers"][1]["domain_resolver"],
        SINGBOX_LOCAL_DNS_TAG
    );
    assert_eq!(value["servers"][2]["type"], "local");
    assert_eq!(value["servers"][3]["type"], "hosts");
    assert_eq!(value["servers"][3]["path"], serde_json::json!([]));
    assert_eq!(
        value["rules"][0]["domain"],
        serde_json::json!(["example.test"])
    );
    assert_eq!(value["rules"][0]["action"], "route");
    assert_eq!(value["rules"][0]["server"], SINGBOX_HOSTS_DNS_TAG);
}

#[test]
fn singbox_dns_mapping_rejects_unrepresentable_settings() {
    let mut dns = DnsSettings {
        servers: vec!["1.1.1.1".to_string()],
        ..Default::default()
    };
    let error =
        build_singbox_dns_options(&dns).expect_err("UseSystem must not be silently remapped");
    assert!(
        error
            .to_string()
            .contains("no exact modern sing-box equivalent")
    );

    dns.query_strategy = "UseIPv4".to_string();
    dns.disable_fallback = true;
    let error = build_singbox_dns_options(&dns).expect_err("fallback must be rejected");
    assert!(error.to_string().contains("disable_fallback"));
}

#[test]
fn singbox_dns_mapping_rejects_advanced_hosts_and_unsupported_servers() {
    let mut hosts = BTreeMap::new();
    hosts.insert(
        "domain:example.test".to_string(),
        DnsHostValue::One("192.0.2.10".to_string()),
    );
    let dns = DnsSettings {
        query_strategy: "UseIPv4".to_string(),
        hosts,
        ..Default::default()
    };
    let error = build_singbox_dns_options(&dns).expect_err("domain: keys must be rejected");
    assert!(error.to_string().contains("not an exact hostname"));

    let dns = DnsSettings {
        query_strategy: "UseIPv4".to_string(),
        servers: vec!["h2c://dns.example/dns-query".to_string()],
        ..Default::default()
    };
    let error = build_singbox_dns_options(&dns).expect_err("h2c must be rejected");
    assert!(
        error
            .to_string()
            .contains("no safe modern sing-box mapping")
    );
}

#[test]
fn runtime_routing_tuning_uses_active_profile() {
    use crate::app::config::{RouteList, RoutingProfile, RoutingSettings};
    use xrat_engines::xray::XrayGenOptions;

    let routing = RoutingSettings {
        active_profile: Some("RussiaDirect".to_string()),
        domain_strategy: "AsIs".to_string(),
        direct: RouteList {
            domain: vec!["domain:inline.example".to_string()],
            ..Default::default()
        },
        profiles: vec![RoutingProfile {
            name: "RussiaDirect".to_string(),
            domain_strategy: "IPIfNonMatch".to_string(),
            route_order: Some("block-proxy-direct".to_string()),
            global_proxy: false,
            direct: RouteList {
                domain: vec!["domain:ru".to_string()],
                ip: vec!["10.0.0.0/8".to_string()],
                geosite: vec!["category-ru".to_string()],
                geoip: vec!["ru".to_string()],
            },
            ..Default::default()
        }],
        ..Default::default()
    };

    let mut xray_options = XrayGenOptions::default();
    apply_xray_routing_options(&mut xray_options, &routing).expect("xray routing should resolve");
    let xray_routing = xray_options
        .routing
        .expect("xray routing options should exist");
    assert_eq!(xray_routing.domain_strategy, "IPIfNonMatch");
    assert_eq!(
        xray_routing.route_order,
        xrat_engines::routing::RouteOrder::parse(Some("block-proxy-direct")).unwrap()
    );
    assert!(!xray_routing.global_proxy);
    assert_eq!(xray_routing.direct.domain, vec!["domain:ru"]);
    assert_eq!(xray_routing.direct.geosite, vec!["category-ru"]);

    let singbox_routing =
        build_singbox_routing_options(&routing).expect("singbox routing should resolve");
    assert_eq!(
        singbox_routing.route_order,
        xrat_engines::routing::RouteOrder::parse(Some("block-proxy-direct")).unwrap()
    );
    assert!(!singbox_routing.global_proxy);
    assert_eq!(singbox_routing.direct.domain, vec!["domain:ru"]);

    let mut missing = routing.clone();
    missing.active_profile = Some("Missing".to_string());
    assert!(apply_xray_routing_options(&mut XrayGenOptions::default(), &missing).is_err());
    assert!(build_singbox_routing_options(&missing).is_err());
}
