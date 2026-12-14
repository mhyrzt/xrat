use super::*;
use crate::app::tests::TestAppBuilder;

const SAMPLE_LINK: &str = "happ://routing/add/eyJOYW1lIjogIlRlc3QgUHJvZmlsZSIsICJHbG9iYWxQcm94eSI6ICJ0cnVlIiwgIlJvdXRlT3JkZXIiOiAiYmxvY2stcHJveHktZGlyZWN0IiwgIkRpcmVjdFNpdGVzIjogWyJnZW9zaXRlOnZrIiwgImRvbWFpbjpydSJdLCAiRGlyZWN0SXAiOiBbImdlb2lwOnJ1IiwgIjEwLjAuMC4wLzgiXSwgIlByb3h5U2l0ZXMiOiBbXSwgIlByb3h5SXAiOiBbXSwgIkJsb2NrU2l0ZXMiOiBbImdlb3NpdGU6Y2F0ZWdvcnktYWRzLWFsbCJdLCAiQmxvY2tJcCI6IFtdLCAiRG9tYWluU3RyYXRlZ3kiOiAiSVBJZk5vbk1hdGNoIn0=";

#[cfg(unix)]
#[tokio::test]
async fn import_activate_reimport_clear_and_delete_preserve_inline_routing() {
    let mut context = TestAppBuilder::new("routing-profile-toml").build().await;
    context.runtime_paths.xray_path = "/bin/true".into();
    fs::write(
            &context.runtime_paths.config_path,
            "[routing]\ndomain_strategy = \"AsIs\"\n\n[routing.direct]\ndomain = [\"domain:inline.local\"]\n",
        )
        .unwrap();

    let imported = import_input(&context, SAMPLE_LINK, None, true, false)
        .await
        .expect("import with --use should succeed");
    assert!(imported.is_active);
    let (active_name, profiles) = list_profiles(&context).unwrap();
    assert_eq!(active_name.as_deref(), Some("Test Profile"));
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].direct.geosite, vec!["vk"]);

    // Re-importing updated rules without --use preserves active state and updates in place.
    let updated_json = r#"{"Name":"Test Profile","GlobalProxy":false,"RouteOrder":"direct-block-proxy","DomainStrategy":"AsIs","DirectSites":["domain:su"],"DirectIp":[],"ProxySites":[],"ProxyIp":[],"BlockSites":[],"BlockIp":[]}"#;
    let before = fs::read(&context.runtime_paths.config_path).unwrap();
    for input in [
        updated_json,
        &SAMPLE_LINK.replace("/add/", "/onadd/"),
        r#"{"Name":"Other","ProxySite":["example.com"]}"#,
        r#"{"Name":"Other","GlobalProxy":0.5}"#,
    ] {
        assert!(
            import_input(&context, input, None, false, false)
                .await
                .is_err()
        );
        assert_eq!(
            fs::read(&context.runtime_paths.config_path).unwrap(),
            before
        );
    }
    context.runtime_paths.xray_path = "/bin/false".into();
    assert!(
        import_input(&context, updated_json, None, false, true)
            .await
            .is_err()
    );
    assert_eq!(
        fs::read(&context.runtime_paths.config_path).unwrap(),
        before
    );
    context.runtime_paths.xray_path = "/bin/true".into();
    let updated = import_input(&context, updated_json, None, false, true)
        .await
        .expect("re-import should succeed");
    assert!(updated.is_active);
    let (active_name, profiles) = list_profiles(&context).unwrap();
    assert_eq!(active_name.as_deref(), Some("Test Profile"));
    assert_eq!(profiles.len(), 1);
    assert!(!profiles[0].global_proxy);
    assert_eq!(profiles[0].direct.domain, vec!["domain:su"]);

    // Inline [routing] rules stayed untouched and effective() uses active profile.
    let (_doc, parsed) = read_config_document(&context.runtime_paths.config_path).unwrap();
    assert_eq!(parsed.routing.direct.domain, vec!["domain:inline.local"]);
    assert_eq!(
        parsed.routing.effective().unwrap().direct.domain,
        vec!["domain:su"]
    );

    // Clearing active profile restores inline rules without deleting profile.
    let cleared = clear_active_profile(&context).await.unwrap();
    assert_eq!(cleared.as_deref(), Some("Test Profile"));
    assert_eq!(clear_active_profile(&context).await.unwrap(), None);
    let (_doc, parsed_after_clear) =
        read_config_document(&context.runtime_paths.config_path).unwrap();
    assert_eq!(
        parsed_after_clear
            .routing
            .effective()
            .unwrap()
            .direct
            .domain,
        vec!["domain:inline.local"]
    );

    // Re-activate and verify active delete guard without --force.
    activate_profile(&context, "Test Profile").await.unwrap();
    let err = delete_profile(&context, "Test Profile", false)
        .await
        .expect_err("deleting active profile without --force should fail");
    assert!(err.to_string().contains("--force"));

    // Forced delete removes both the profile and active_profile.
    delete_profile(&context, "Test Profile", true)
        .await
        .expect("forced delete should succeed");
    let (active_after_delete, profiles_after_delete) = list_profiles(&context).unwrap();
    assert_eq!(active_after_delete, None);
    assert!(profiles_after_delete.is_empty());
}

#[tokio::test]
async fn invalid_strategy_or_order_is_rejected_before_config_mutation() {
    let context = TestAppBuilder::new("routing-profile-invalid-toml")
        .build()
        .await;
    let before = "[routing]\nglobal_proxy = true\n";
    fs::write(&context.runtime_paths.config_path, before).unwrap();

    let invalid_json = r#"{"Name":"Broken","GlobalProxy":true,"RouteOrder":"invalid-order","DomainStrategy":"InvalidStrategy","DirectSites":[],"DirectIp":[],"ProxySites":[],"ProxyIp":[],"BlockSites":[],"BlockIp":[]}"#;
    let err = import_input(&context, invalid_json, None, true, false)
        .await
        .expect_err("invalid config must be rejected");
    assert!(err.to_string().contains("domain_strategy") || err.to_string().contains("route_order"));
    let after = fs::read_to_string(&context.runtime_paths.config_path).unwrap();
    assert_eq!(after, before);
}

#[tokio::test]
async fn export_round_trips_profile_to_happ_link() {
    let context = TestAppBuilder::new("routing-profile-export").build().await;
    let imported = import_input(&context, SAMPLE_LINK, None, false, false)
        .await
        .expect("import should succeed");
    let link = export_link(&imported.profile, true).expect("export should succeed");
    assert!(link.starts_with("happ://routing/onadd/"));
    let (action, decoded) = load_payload(&link).expect("exported link should parse");
    assert_eq!(action, HappRoutingAction::OnAdd);
    assert_eq!(
        RoutingProfile::from_happ_payload(&decoded),
        imported.profile
    );
}
