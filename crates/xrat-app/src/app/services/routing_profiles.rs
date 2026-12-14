use std::fs;
use std::io::Read;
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
}

pub(crate) fn load_payload(input: &str) -> Result<(HappRoutingAction, HappRoutingPayload)> {
    const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;
    let input = input.trim();
    let mut contents = String::new();
    let source = if !is_happ_routing_link(input) && Path::new(input).is_file() {
        fs::File::open(input)?
            .take(MAX_INPUT_BYTES + 1)
            .read_to_string(&mut contents)?;
        contents.as_str()
    } else {
        input
    };
    if source.len() as u64 > MAX_INPUT_BYTES {
        return Err(AppError::InvalidArgument(
            "routing input exceeds 4 MiB".into(),
        ));
    }
    parse_content(source)
}

pub(crate) fn parse_content(source: &str) -> Result<(HappRoutingAction, HappRoutingPayload)> {
    let source = source.trim();
    if is_happ_routing_link(source) {
        return parse_happ_routing_link(source)
            .map_err(|err| AppError::InvalidArgument(err.to_string()));
    }
    let decoded;
    let json = if source.starts_with('{') {
        source
    } else {
        decoded = xrat_support::decode::b64_decode_text(source).map_err(|_| {
            AppError::InvalidArgument("expected a Happ routing link, JSON, or base64 JSON".into())
        })?;
        &decoded
    };
    let mut payload: HappRoutingPayload = serde_json::from_str(json)
        .map_err(|err| AppError::InvalidArgument(format!("invalid Happ routing payload: {err}")))?;
    payload.name = payload.name.trim().to_string();
    if payload.name.is_empty() {
        return Err(AppError::InvalidArgument(
            "routing profile name cannot be empty".into(),
        ));
    }
    Ok((HappRoutingAction::Add, payload))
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
    replace: bool,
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
    let (profile, is_active) = import_payload(context, &payload, request_active, replace).await?;
    Ok(ImportedRoutingProfile { profile, is_active })
}

async fn import_payload(
    context: &AppContext,
    payload: &HappRoutingPayload,
    request_active: bool,
    replace: bool,
) -> Result<(RoutingProfile, bool)> {
    let profile = RoutingProfile::from_happ_payload(payload);
    if profile.name.is_empty() {
        return Err(AppError::InvalidArgument(
            "routing profile name cannot be empty".to_string(),
        ));
    }

    let (mut document, app_config) = read_config_document(&context.runtime_paths.config_path)?;
    if !replace
        && app_config
            .routing
            .profiles
            .iter()
            .any(|entry| entry.name == profile.name)
    {
        return Err(AppError::InvalidArgument(format!(
            "routing profile '{}' already exists. Choose another --name or use xrat routing import --replace to overwrite it.",
            profile.name
        )));
    }
    let existing_active = app_config.routing.active_profile.as_deref() == Some(&profile.name);
    let will_be_active = request_active || existing_active;

    upsert_profile_in_document(&mut document, &profile, request_active)?;
    validate_and_write_document(context, &app_config, &document)?;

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

    validate_and_write_document(context, &app_config, &document)?;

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
    let Some(previous) = app_config.routing.active_profile.clone() else {
        return Ok(None);
    };

    if let Some(routing_table) = document
        .get_mut("routing")
        .and_then(Item::as_table_like_mut)
    {
        routing_table.remove("active_profile");
    }

    validate_and_write_document(context, &app_config, &document)?;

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
    validate_and_write_document(context, &app_config, &document)?;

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

fn validate_and_write_document(
    context: &AppContext,
    before: &AppConfig,
    document: &DocumentMut,
) -> Result<AppConfig> {
    let config_path = &context.runtime_paths.config_path;
    let candidate = document.to_string();
    let app_config: AppConfig = toml::from_str(&candidate).map_err(|err| {
        AppError::InvalidArgument(format!("generated config.toml is invalid: {err}"))
    })?;
    if let Some(diagnostic) =
        crate::app::commands::validate::validate_app_config(&app_config).first()
    {
        return Err(AppError::InvalidArgument(diagnostic.clone()));
    }
    let original = fs::read(config_path).ok();
    crate::app::runtime_service::routing::validate_change(context, before, &app_config)?;
    if fs::read(config_path).ok() != original {
        return Err(AppError::InvalidArgument(
            "config changed during validation. Retry the operation".into(),
        ));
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

pub(crate) fn upsert_profile_in_document(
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

pub(crate) fn remove_profile_from_document(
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
mod tests;
