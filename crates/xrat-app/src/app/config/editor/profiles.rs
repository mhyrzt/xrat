use super::{prelude::*, types::*, values::*};
use crate::app::config::{RoutingProfile, RoutingSettings};
use crate::app::services::routing_profiles as service;
use xrat_config::happ::HappRoutingAction;

fn order_kind(current: &SettingValue) -> SettingKind {
    let mut options = [
        "",
        "direct-block-proxy",
        "direct-proxy-block",
        "block-direct-proxy",
        "block-proxy-direct",
        "proxy-block-direct",
        "proxy-direct-block",
    ]
    .map(String::from)
    .to_vec();
    let value = current.edit_text();
    if !options.contains(&value) {
        options.push(value);
    }
    SettingKind::Enum(options)
}

fn effective_summary(routing: &RoutingSettings) -> Result<String, String> {
    use xrat_engines::routing::{RouteGroup, RouteOrder};
    let rules = routing.effective()?;
    let groups = RouteOrder::parse(rules.route_order)?.groups().map(|group| {
        let (name, routes) = match group {
            RouteGroup::Direct => ("Direct", rules.direct),
            RouteGroup::Block => ("Block", rules.block),
            RouteGroup::Proxy => ("Proxy", rules.proxy),
        };
        let count =
            routes.domain.len() + routes.ip.len() + routes.geoip.len() + routes.geosite.len();
        format!("{name} {count}")
    });
    let fallback = if rules.global_proxy {
        "proxy"
    } else {
        "direct"
    };
    Ok(format!("{} · fallback {fallback}", groups.join(" → ")))
}

pub(super) fn populate(
    settings: &mut Vec<EditableSetting>,
    routing: &RoutingSettings,
    document: &DocumentMut,
) -> Result<(), String> {
    for setting in settings.iter_mut() {
        match setting.path.as_str() {
            "routing.active_profile" => {
                let mut options = vec![String::new()];
                options.extend(routing.profiles.iter().map(|profile| profile.name.clone()));
                setting.kind = SettingKind::Enum(options);
            }
            "routing.route_order" => setting.kind = order_kind(&setting.value),
            _ => {}
        }
    }
    let empty = SettingValue::Text(String::new());
    let saved = routing.active_profile.as_deref().unwrap_or("inline");
    for (path, label) in [
        ("routing.profiles.import", "Import Happ link or JSON"),
        ("routing.profiles.delete", "Delete by exact name"),
        ("routing.policy", "Saved / running"),
        ("routing.effective", "Saved rule order"),
    ] {
        let mut setting = build_setting(
            path.into(),
            empty.clone(),
            empty.clone(),
            SettingKind::Text,
            document,
        );
        setting.label = label.into();
        if matches!(path, "routing.policy" | "routing.effective") {
            setting.kind = SettingKind::ReadOnly;
            setting.value = SettingValue::Text(if path == "routing.policy" {
                format!("Saved: {saved}")
            } else {
                effective_summary(routing).unwrap_or_else(|error| error)
            });
            setting.original_value = setting.value.clone();
        }
        settings.push(setting);
    }
    for (index, profile) in routing.profiles.iter().enumerate() {
        let mut fields = Vec::new();
        let mut current = serde_json::to_value(profile).map_err(|error| error.to_string())?;
        current["route_order"] = serde_json::json!(profile.route_order);
        let defaults =
            serde_json::to_value(RoutingProfile::default()).map_err(|error| error.to_string())?;
        flatten_settings("routing", &current, &defaults, document, &mut fields);
        fields.retain(|field| field.path != "routing.name");
        let link = service::export_link(profile, false).map_err(|error| error.to_string())?;
        fields.push(build_setting(
            "routing.export".into(),
            SettingValue::Text(link),
            empty.clone(),
            SettingKind::ReadOnly,
            document,
        ));
        fields.push(build_setting(
            "routing.clone".into(),
            empty.clone(),
            empty.clone(),
            SettingKind::Text,
            document,
        ));
        for mut field in fields {
            let suffix = &field.path["routing.".len()..];
            if suffix == "route_order" {
                field.kind = order_kind(&field.value);
                field.default_value = empty.clone();
            }
            field.label = format!("{} · {}", profile.name, suffix.replace(['.', '_'], " "));
            field.section = format!("routing.profiles.{}", profile.name);
            field.explicit = suffix != "clone" && suffix != "export";
            field.path = format!("routing.profiles.{index}.{suffix}");
            settings.push(field);
        }
    }
    Ok(())
}

pub(super) fn apply(
    document: &mut DocumentMut,
    before: &RoutingSettings,
    changes: &[EditableSetting],
) -> Result<(), String> {
    let mut additions = Vec::new();
    let mut delete = None;
    for setting in changes.iter().filter(|setting| setting.is_dirty()) {
        let Some(key) = setting.path.strip_prefix("routing.profiles.") else {
            continue;
        };
        let input = setting.value.edit_text();
        match key {
            "import" => {
                let (action, payload) =
                    service::parse_content(&input).map_err(|err| err.to_string())?;
                if action == HappRoutingAction::OnAdd
                    && changes
                        .iter()
                        .any(|field| field.path == "routing.active_profile" && field.is_dirty())
                {
                    return Err("Save the onadd import separately from a profile switch.".into());
                }
                additions.push((
                    RoutingProfile::from_happ_payload(&payload),
                    action == HappRoutingAction::OnAdd,
                ));
            }
            "delete" => delete = Some(input),
            _ => {
                let (index, field) = key.split_once('.').ok_or("Invalid profile field")?;
                let index = index
                    .parse::<usize>()
                    .map_err(|_| "Invalid profile index")?;
                let profile = before
                    .profiles
                    .get(index)
                    .ok_or("Profile no longer exists")?;
                if field == "clone" {
                    additions.push((
                        RoutingProfile {
                            name: input,
                            ..profile.clone()
                        },
                        false,
                    ));
                    continue;
                }
                let table = document
                    .get_mut("routing")
                    .and_then(|item| item.get_mut("profiles"))
                    .and_then(Item::as_array_of_tables_mut)
                    .and_then(|profiles| profiles.get_mut(index))
                    .ok_or("Expected [[routing.profiles]] tables")?;
                if field == "route_order" && input.is_empty() {
                    table.remove(field);
                } else {
                    set_table_path(table, field, setting_item(setting)?);
                }
            }
        }
    }
    let mut names: BTreeSet<_> = before
        .profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    for (profile, activate) in additions {
        if !names.insert(profile.name.clone()) {
            return Err(format!(
                "Profile '{}' already exists. Choose a new name.",
                profile.name
            ));
        }
        service::upsert_profile_in_document(document, &profile, activate)
            .map_err(|err| err.to_string())?;
    }
    if let Some(name) = delete {
        if !before.profiles.iter().any(|profile| profile.name == name) {
            return Err("Type the exact saved profile name to delete.".into());
        }
        if document
            .get("routing")
            .and_then(|item| item.get("active_profile"))
            .and_then(Item::as_str)
            == Some(name.as_str())
        {
            return Err("Clear or switch the active profile before deleting it.".into());
        }
        service::remove_profile_from_document(document, &name, false)
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}
