use std::fs;
use std::path::Path;

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};
use xrat_config::happ::{
    HappRoutingAction, HappRoutingPayload, encode_happ_routing_link, is_happ_routing_link,
    parse_happ_routing_link,
};

use crate::app::config::{AppConfig, RouteList, RoutingProfile, atomic_write};
use crate::app::context::AppContext;
use crate::app::{AppError, Result, events};

#[derive(Debug)]
pub(crate) struct ImportedRoutingProfile {
    pub profile: RoutingProfile,
    pub is_active: bool,
    #[allow(dead_code)]
    pub action: HappRoutingAction,
}

pub(crate) fn load_payload(input: &str) -> Result<(HappRoutingAction, HappRoutingPayload)> {
    let trimmed = input.trim();
    if is_happ_routing_link(trimmed) {
        return parse_happ_routing_link(trimmed)
            .map_err(|err| AppError::InvalidArgument(err.to_string()));
    }

    let path = Path::new(trimmed);
    if path.is_file() {
        let content = fs::read_to_string(path)?;
        let content_trimmed = content.trim();
        if is_happ_routing_link(content_trimmed) {
            return parse_happ_routing_link(content_trimmed)
                .map_err(|err| AppError::InvalidArgument(err.to_string()));
        }
        if let Ok(mut payload) = serde_json::from_str::<HappRoutingPayload>(content_trimmed) {
            return normalize_json_payload(&mut payload)
                .map(|()| (HappRoutingAction::Add, payload));
        }
    }

    if let Ok(mut payload) = serde_json::from_str::<HappRoutingPayload>(trimmed) {
        return normalize_json_payload(&mut payload).map(|()| (HappRoutingAction::Add, payload));
    }

    if let Some(mut payload) = xrat_support::decode::b64_decode_text(trimmed)
        .ok()
        .and_then(|decoded| serde_json::from_str::<HappRoutingPayload>(&decoded).ok())
    {
        return normalize_json_payload(&mut payload).map(|()| (HappRoutingAction::Add, payload));
    }

    Err(AppError::InvalidArgument(
        "expected a happ://routing/(add|onadd)/<base64> link, a JSON routing file, or raw JSON"
            .to_string(),
    ))
}

fn normalize_json_payload(payload: &mut HappRoutingPayload) -> Result<()> {
    payload.name = payload.name.trim().to_string();
    if payload.name.is_empty() {
        return Err(AppError::InvalidArgument(
            "routing profile name cannot be empty".to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn list_profiles(context: &AppContext) -> Result<(Option<String>, Vec<RoutingProfile>)> {
    let (_document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    Ok((
        app_config.routing.active_profile,
        app_config.routing.profiles,
    ))
}

pub(crate) async fn import_input(
    context: &AppContext,
    input: &str,
    name_override: Option<&str>,
    force_activate: bool,
) -> Result<ImportedRoutingProfile> {
    let (action, mut payload) = load_payload(input)?;
    if let Some(name) = name_override {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidArgument(
                "routing profile name cannot be empty".to_string(),
            ));
        }
        payload.name = trimmed.to_string();
    }

    let request_active = force_activate || action == HappRoutingAction::OnAdd;
    let (profile, is_active) = import_payload(context, &payload, request_active).await?;
    Ok(ImportedRoutingProfile {
        profile,
        is_active,
        action,
    })
}

pub(crate) async fn import_payload(
    context: &AppContext,
    payload: &HappRoutingPayload,
    request_active: bool,
) -> Result<(RoutingProfile, bool)> {
    let profile = RoutingProfile::from_happ_payload(payload);
    if profile.name.is_empty() {
        return Err(AppError::InvalidArgument(
            "routing profile name cannot be empty".to_string(),
        ));
    }

    let (mut document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    let existing_active = app_config.routing.active_profile.as_deref() == Some(&profile.name);
    let will_be_active = request_active || existing_active;

    upsert_profile_in_document(&mut document, &profile, request_active)?;
    validate_and_write_document(&context.runtime_paths.config_path, &document)?;

    events::record(
        &context.db,
        events::LEVEL_INFO,
        events::SOURCE_SETTINGS,
        "routing_profile_imported",
        format!("Imported routing profile '{}'", profile.name),
        None,
        None,
        Some(format!("active={will_be_active}")),
    )
    .await;

    Ok((profile, will_be_active))
}

pub(crate) async fn activate_profile(context: &AppContext, name: &str) -> Result<RoutingProfile> {
    let (mut document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    let target = find_profile(&app_config, name)?;

    let routing_table = ensure_routing_table(&mut document)?;
    routing_table.insert(
        "active_profile",
        Item::Value(Value::from(target.name.as_str())),
    );

    validate_and_write_document(&context.runtime_paths.config_path, &document)?;

    events::record(
        &context.db,
        events::LEVEL_INFO,
        events::SOURCE_SETTINGS,
        "routing_profile_activated",
        format!("Activated routing profile '{}'", target.name),
        None,
        None,
        None,
    )
    .await;

    Ok(target)
}

pub(crate) async fn clear_active_profile(context: &AppContext) -> Result<Option<String>> {
    let (mut document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    let Some(previous) = app_config.routing.active_profile else {
        return Ok(None);
    };

    if let Some(routing_table) = document
        .get_mut("routing")
        .and_then(Item::as_table_like_mut)
    {
        routing_table.remove("active_profile");
    }

    validate_and_write_document(&context.runtime_paths.config_path, &document)?;

    events::record(
        &context.db,
        events::LEVEL_INFO,
        events::SOURCE_SETTINGS,
        "routing_profile_cleared",
        format!("Cleared active routing profile '{previous}'"),
        None,
        None,
        None,
    )
    .await;

    Ok(Some(previous))
}

pub(crate) fn resolve_profile(
    context: &AppContext,
    target: Option<&str>,
) -> Result<(bool, RoutingProfile)> {
    let (_document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    let active_name = app_config.routing.active_profile.as_deref();
    let profile = match target {
        Some(name) => find_profile(&app_config, name)?,
        None => {
            let active = active_name.ok_or_else(|| {
                AppError::InvalidArgument("no active routing profile set".to_string())
            })?;
            find_profile(&app_config, active)?
        }
    };
    let is_active = active_name == Some(profile.name.as_str());
    Ok((is_active, profile))
}

pub(crate) async fn delete_profile(
    context: &AppContext,
    target: &str,
    force: bool,
) -> Result<RoutingProfile> {
    let (mut document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    let profile = find_profile(&app_config, target)?;
    let is_active = app_config.routing.active_profile.as_deref() == Some(profile.name.as_str());
    if is_active && !force {
        return Err(AppError::InvalidArgument(format!(
            "routing profile '{}' is currently active; use --force to delete anyway",
            profile.name
        )));
    }

    remove_profile_from_document(&mut document, &profile.name, is_active)?;
    validate_and_write_document(&context.runtime_paths.config_path, &document)?;

    events::record(
        &context.db,
        events::LEVEL_INFO,
        events::SOURCE_SETTINGS,
        "routing_profile_deleted",
        format!("Deleted routing profile '{}'", profile.name),
        None,
        None,
        Some(format!("force={force}")),
    )
    .await;

    Ok(profile)
}

pub(crate) fn export_link(profile: &RoutingProfile, on_add: bool) -> Result<String> {
    let payload = profile.to_happ_payload();
    encode_happ_routing_link(&payload, on_add)
        .map_err(|err| AppError::InvalidArgument(err.to_string()))
}

fn find_profile(app_config: &AppConfig, name: &str) -> Result<RoutingProfile> {
    app_config
        .routing
        .profiles
        .iter()
        .find(|entry| entry.name == name)
        .cloned()
        .ok_or_else(|| AppError::InvalidArgument(format!("routing profile not found: {name}")))
}

fn read_config_document(config_path: &Path) -> Result<(DocumentMut, AppConfig)> {
    let content = if config_path.exists() {
        fs::read_to_string(config_path)?
    } else {
        String::new()
    };
    let document: DocumentMut = content.parse().map_err(|err| {
        AppError::InvalidArgument(format!("invalid TOML in {}: {err}", config_path.display()))
    })?;
    let app_config: AppConfig = toml::from_str(&content).map_err(|err| {
        AppError::InvalidArgument(format!(
            "invalid config in {}: {err}",
            config_path.display()
        ))
    })?;
    Ok((document, app_config))
}

fn validate_and_write_document(config_path: &Path, document: &DocumentMut) -> Result<AppConfig> {
    let candidate = document.to_string();
    let app_config: AppConfig = toml::from_str(&candidate).map_err(|err| {
        AppError::InvalidArgument(format!("generated config.toml is invalid: {err}"))
    })?;
    if let Some(diagnostic) =
        crate::app::commands::validate::validate_app_config(&app_config).first()
    {
        return Err(AppError::InvalidArgument(diagnostic.clone()));
    }
    write_config_file(config_path, &candidate)?;
    Ok(app_config)
}

fn ensure_routing_table(document: &mut DocumentMut) -> Result<&mut dyn toml_edit::TableLike> {
    document
        .entry("routing")
        .or_insert_with(|| {
            let mut table = Table::new();
            table.set_implicit(true);
            Item::Table(table)
        })
        .as_table_like_mut()
        .ok_or_else(|| AppError::InvalidArgument("routing is not a table in config.toml".into()))
}

fn upsert_profile_in_document(
    document: &mut DocumentMut,
    profile: &RoutingProfile,
    set_active: bool,
) -> Result<()> {
    let routing_table = ensure_routing_table(document)?;
    if set_active {
        routing_table.insert(
            "active_profile",
            Item::Value(Value::from(profile.name.as_str())),
        );
    }

    let profiles_item = routing_table
        .entry("profiles")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()));
    let profiles_array = profiles_item.as_array_of_tables_mut().ok_or_else(|| {
        AppError::InvalidArgument(
            "routing.profiles is not an array of tables in config.toml".into(),
        )
    })?;

    let profile_table = make_profile_table(profile);
    let existing_index = profiles_array
        .iter()
        .position(|entry| entry.get("name").and_then(Item::as_str) == Some(profile.name.as_str()));

    if let Some(index) = existing_index {
        if let Some(slot) = profiles_array.get_mut(index) {
            *slot = profile_table;
        }
    } else {
        profiles_array.push(profile_table);
    }

    Ok(())
}

fn remove_profile_from_document(
    document: &mut DocumentMut,
    name: &str,
    clear_active: bool,
) -> Result<()> {
    let routing_table = ensure_routing_table(document)?;
    if clear_active {
        routing_table.remove("active_profile");
    }

    let remove_profiles_key = {
        let profiles_array = routing_table
            .get_mut("profiles")
            .and_then(Item::as_array_of_tables_mut)
            .ok_or_else(|| {
                AppError::InvalidArgument(format!("routing profile not found: {name}"))
            })?;
        let index = profiles_array
            .iter()
            .position(|entry| entry.get("name").and_then(Item::as_str) == Some(name))
            .ok_or_else(|| {
                AppError::InvalidArgument(format!("routing profile not found: {name}"))
            })?;
        profiles_array.remove(index);
        profiles_array.is_empty()
    };

    if remove_profiles_key {
        routing_table.remove("profiles");
    }
    Ok(())
}

fn make_profile_table(profile: &RoutingProfile) -> Table {
    let mut table = Table::new();
    table.insert("name", Item::Value(Value::from(profile.name.as_str())));
    table.insert(
        "domain_strategy",
        Item::Value(Value::from(profile.domain_strategy.as_str())),
    );
    if let Some(order) = profile.route_order.as_deref() {
        table.insert("route_order", Item::Value(Value::from(order)));
    }
    table.insert(
        "global_proxy",
        Item::Value(Value::from(profile.global_proxy)),
    );
    insert_route_table(&mut table, "direct", &profile.direct);
    insert_route_table(&mut table, "block", &profile.block);
    insert_route_table(&mut table, "proxy", &profile.proxy);
    table
}

fn insert_route_table(parent: &mut Table, key: &str, routes: &RouteList) {
    let mut subtable = Table::new();
    for (field, values) in [
        ("domain", &routes.domain),
        ("ip", &routes.ip),
        ("geosite", &routes.geosite),
        ("geoip", &routes.geoip),
    ] {
        if !values.is_empty() {
            subtable.insert(
                field,
                Item::Value(Value::Array(Array::from_iter(
                    values.iter().map(String::as_str),
                ))),
            );
        }
    }
    if !subtable.is_empty() {
        parent.insert(key, Item::Table(subtable));
    }
}

fn write_config_file(config_path: &Path, candidate: &str) -> Result<()> {
    if let Some(parent) = config_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    atomic_write(config_path, candidate.as_bytes()).map_err(AppError::InvalidArgument)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::TestAppBuilder;

    const SAMPLE_LINK: &str = "happ://routing/add/eyJOYW1lIjogIlRlc3QgUHJvZmlsZSIsICJHbG9iYWxQcm94eSI6ICJ0cnVlIiwgIlJvdXRlT3JkZXIiOiAiYmxvY2stcHJveHktZGlyZWN0IiwgIkRpcmVjdFNpdGVzIjogWyJnZW9zaXRlOnZrIiwgImRvbWFpbjpydSJdLCAiRGlyZWN0SXAiOiBbImdlb2lwOnJ1IiwgIjEwLjAuMC4wLzgiXSwgIlByb3h5U2l0ZXMiOiBbXSwgIlByb3h5SXAiOiBbXSwgIkJsb2NrU2l0ZXMiOiBbImdlb3NpdGU6Y2F0ZWdvcnktYWRzLWFsbCJdLCAiQmxvY2tJcCI6IFtdLCAiRG9tYWluU3RyYXRlZ3kiOiAiSVBJZk5vbk1hdGNoIn0=";

    #[tokio::test]
    async fn import_activate_reimport_clear_and_delete_preserve_inline_routing() {
        let context = TestAppBuilder::new("routing-profile-toml").build().await;
        fs::write(
            &context.runtime_paths.config_path,
            "[routing]\ndomain_strategy = \"AsIs\"\n\n[routing.direct]\ndomain = [\"domain:inline.local\"]\n",
        )
        .unwrap();

        let imported = import_input(&context, SAMPLE_LINK, None, true)
            .await
            .expect("import with --use should succeed");
        assert!(imported.is_active);
        let (active_name, profiles) = list_profiles(&context).unwrap();
        assert_eq!(active_name.as_deref(), Some("Test Profile"));
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].direct.geosite, vec!["vk"]);

        // Re-importing updated rules without --use preserves active state and updates in place.
        let updated_json = r#"{"Name":"Test Profile","GlobalProxy":false,"RouteOrder":"direct-block-proxy","DomainStrategy":"AsIs","DirectSites":["domain:su"],"DirectIp":[],"ProxySites":[],"ProxyIp":[],"BlockSites":[],"BlockIp":[]}"#;
        let updated = import_input(&context, updated_json, None, false)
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
        let err = import_input(&context, invalid_json, None, true)
            .await
            .expect_err("invalid config must be rejected");
        assert!(
            err.to_string().contains("domain_strategy") || err.to_string().contains("route_order")
        );
        let after = fs::read_to_string(&context.runtime_paths.config_path).unwrap();
        assert_eq!(after, before);
    }

    #[tokio::test]
    async fn export_round_trips_profile_to_happ_link() {
        let context = TestAppBuilder::new("routing-profile-export").build().await;
        let imported = import_input(&context, SAMPLE_LINK, None, false)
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
}
