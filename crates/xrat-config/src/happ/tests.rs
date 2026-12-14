use super::*;

const USER_TEST_LINK: &str = "happ://routing/add/eyJOYW1lIjogItCe0LHRhdC-0LQg0KDQpCAoRGlyZWN0IFJ1c3NpYSkiLCAiR2xvYmFsUHJveHkiOiAidHJ1ZSIsICJSb3V0ZU9yZGVyIjogImJsb2NrLXByb3h5LWRpcmVjdCIsICJEaXJlY3RTaXRlcyI6IFsiZ2Vvc2l0ZTpjYXRlZ29yeS1ydSIsICJnZW9zaXRlOnZrIiwgImdlb3NpdGU6eWFuZGV4IiwgImdlb3NpdGU6bWFpbHJ1IiwgImRvbWFpbjpydSIsICJkb21haW46c3UiLCAiZG9tYWluOnhuLS1wMWFpIiwgImRvbWFpbjp5YS5ydSIsICJkb21haW46eWFuZGV4LnJ1IiwgImRvbWFpbjp2ay5jb20iLCAiZG9tYWluOm1haWwucnUiLCAiZG9tYWluOmdvc3VzbHVnaS5ydSIsICJnZW9zaXRlOnByaXZhdGUiXSwgIkRpcmVjdElwIjogWyJnZW9pcDpydSIsICJnZW9pcDpwcml2YXRlIiwgIjEyNy4wLjAuMC84IiwgIjEwLjAuMC4wLzgiLCAiMTcyLjE2LjAuMC8xMiIsICIxOTIuMTY4LjAuMC8xNiIsICIxNjkuMjU0LjAuMC8xNiIsICIyMjQuMC4wLjAvNCIsICIyNTUuMjU1LjI1NS4yNTUiXSwgIlByb3h5U2l0ZXMiOiBbXSwgIlByb3h5SXAiOiBbXSwgIkJsb2NrU2l0ZXMiOiBbImdlb3NpdGU6Y2F0ZWdvcnktYWRzLWFsbCJdLCAiQmxvY2tJcCI6IFtdLCAiRG9tYWluU3RyYXRlZ3kiOiAiSVBJZk5vbk1hdGNoIn0=";

#[test]
fn parses_user_test_link_successfully() {
    let (action, payload) =
        parse_happ_routing_link(USER_TEST_LINK).expect("should parse valid link");
    assert_eq!(action, HappRoutingAction::Add);
    assert_eq!(payload.name, "Обход РФ (Direct Russia)");
    assert!(payload.global_proxy);
    assert_eq!(payload.route_order.as_deref(), Some("block-proxy-direct"));
    assert_eq!(payload.domain_strategy.as_deref(), Some("IPIfNonMatch"));

    assert_eq!(payload.direct_sites.len(), 13);
    assert_eq!(payload.direct_ip.len(), 9);
    assert!(payload.proxy_sites.is_empty());
    assert!(payload.proxy_ip.is_empty());
    assert_eq!(payload.block_sites, vec!["geosite:category-ads-all"]);
    assert!(payload.block_ip.is_empty());

    let direct_split = split_rules(&payload.direct_sites, &payload.direct_ip);
    assert_eq!(
        direct_split.geosite,
        vec!["category-ru", "vk", "yandex", "mailru", "private"]
    );
    assert_eq!(
        direct_split.domain,
        vec![
            "domain:ru",
            "domain:su",
            "domain:xn--p1ai",
            "domain:ya.ru",
            "domain:yandex.ru",
            "domain:vk.com",
            "domain:mail.ru",
            "domain:gosuslugi.ru",
        ]
    );
    assert_eq!(direct_split.geoip, vec!["ru", "private"]);
    assert_eq!(
        direct_split.ip,
        vec![
            "127.0.0.0/8",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "169.254.0.0/16",
            "224.0.0.0/4",
            "255.255.255.255",
        ]
    );

    let block_split = split_rules(&payload.block_sites, &payload.block_ip);
    assert_eq!(block_split.geosite, vec!["category-ads-all"]);
    assert!(block_split.domain.is_empty());
}

#[test]
fn parses_onadd_scheme() {
    let link = USER_TEST_LINK.replace("routing/add/", "routing/onadd/");
    let (action, payload) = parse_happ_routing_link(&link).expect("should parse onadd");
    assert_eq!(action, HappRoutingAction::OnAdd);
    assert_eq!(payload.name, "Обход РФ (Direct Russia)");
}

#[test]
fn roundtrip_encoding_and_parsing() {
    let (_, original) = parse_happ_routing_link(USER_TEST_LINK).unwrap();
    let encoded = encode_happ_routing_link(&original, true).unwrap();
    assert!(encoded.starts_with("happ://routing/onadd/"));

    let (action, decoded) = parse_happ_routing_link(&encoded).unwrap();
    assert_eq!(action, HappRoutingAction::OnAdd);
    assert_eq!(decoded.name, original.name);
    assert_eq!(decoded.global_proxy, original.global_proxy);
    assert_eq!(decoded.route_order, original.route_order);
    assert_eq!(decoded.domain_strategy, original.domain_strategy);
    assert_eq!(decoded.direct_sites, original.direct_sites);
    assert_eq!(decoded.direct_ip, original.direct_ip);
}

#[test]
fn handles_boolean_variations_in_global_proxy() {
    let json_bool = r#"{"Name":"Test","GlobalProxy":false}"#;
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(json_bool);
    let link = format!("happ://routing/add/{b64}");
    let (_, payload) = parse_happ_routing_link(&link).unwrap();
    assert!(!payload.global_proxy);

    let json_num = r#"{"Name":"Test","GlobalProxy":1}"#;
    let b64 = base64::engine::general_purpose::STANDARD.encode(json_num);
    let link = format!("happ://routing/add/{b64}");
    let (_, payload) = parse_happ_routing_link(&link).unwrap();
    assert!(payload.global_proxy);
}

#[test]
fn rejects_invalid_links() {
    assert_eq!(
        parse_happ_routing_link("https://example.com"),
        Err(HappParseError::InvalidScheme)
    );
    assert_eq!(
        parse_happ_routing_link("happ://other/path"),
        Err(HappParseError::InvalidAction)
    );
    assert_eq!(
        parse_happ_routing_link("happ://routing/add/"),
        Err(HappParseError::EmptyPayload)
    );
}

#[test]
fn parses_case_insensitive_scheme_and_action() {
    let upper = USER_TEST_LINK.replacen("happ://routing/add/", "HAPP://ROUTING/ONADD/", 1);
    assert!(is_happ_routing_link(&upper));
    let (action, payload) = parse_happ_routing_link(&upper).expect("should parse uppercase prefix");
    assert_eq!(action, HappRoutingAction::OnAdd);
    assert_eq!(payload.name, "Обход РФ (Direct Russia)");
}

#[test]
fn rejects_empty_profile_name_and_skips_blank_categories() {
    use base64::Engine;
    let empty_name_json = r#"{"Name":"   ","GlobalProxy":true}"#;
    let b64 = base64::engine::general_purpose::STANDARD.encode(empty_name_json);
    assert_eq!(
        parse_happ_routing_link(&format!("happ://routing/add/{b64}")),
        Err(HappParseError::EmptyName)
    );

    let split = split_rules(
        &[
            "geosite:".to_string(),
            "geosite:  ".to_string(),
            "geosite:vk".to_string(),
            "   ".to_string(),
        ],
        &[
            "geoip:".to_string(),
            "geoip: ".to_string(),
            "geoip:ru".to_string(),
        ],
    );
    assert_eq!(split.geosite, vec!["vk"]);
    assert!(split.domain.is_empty());
    assert_eq!(split.geoip, vec!["ru"]);
    assert!(split.ip.is_empty());
}

#[test]
fn rejects_ambiguous_policy_values() {
    for value in ["-1", "2", "0.5", "null"] {
        let json = format!(r#"{{"Name":"Policy","GlobalProxy":{value}}}"#);
        assert!(serde_json::from_str::<HappRoutingPayload>(&json).is_err());
    }
    assert!(
        serde_json::from_str::<HappRoutingPayload>(
            r#"{"Name":"Policy","ProxySite":["example.org"]}"#
        )
        .is_err()
    );
}
