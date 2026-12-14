use serde_json::json;

use crate::app::commands::output::{self, Align, Cell, Column, Style};
use crate::app::config::{RouteList, RoutingProfile};
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::{ListFormat, RoutingListArgs};

pub async fn run(context: &AppContext, args: &RoutingListArgs) -> crate::app::Result<()> {
    let (active_name, profiles) = routing_profiles::list_profiles(context)?;
    if args.format == ListFormat::Table {
        println!(
            "{}",
            crate::app::runtime_service::routing::summary(context, &context.app_config.routing)
                .await
        );
    }
    let rendered = format_routing_profiles(&profiles, active_name.as_deref(), args.format)?;
    if !rendered.is_empty() {
        println!("{rendered}");
    }
    Ok(())
}

fn route_list_count(routes: &RouteList) -> usize {
    routes.domain.len() + routes.ip.len() + routes.geosite.len() + routes.geoip.len()
}

pub(crate) fn profile_summary_json(profile: &RoutingProfile, is_active: bool) -> serde_json::Value {
    json!({
        "name": profile.name,
        "is_active": is_active,
        "global_proxy": profile.global_proxy,
        "route_order": profile.route_order,
        "domain_strategy": profile.domain_strategy,
        "direct_rules_count": route_list_count(&profile.direct),
        "block_rules_count": route_list_count(&profile.block),
        "proxy_rules_count": route_list_count(&profile.proxy),
    })
}

pub(crate) fn format_profile_tsv_row(profile: &RoutingProfile, is_active: bool) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        is_active,
        profile.name,
        profile.global_proxy,
        profile.route_order.as_deref().unwrap_or("-"),
        profile.domain_strategy,
        route_list_count(&profile.direct),
        route_list_count(&profile.block),
        route_list_count(&profile.proxy),
    )
}

pub(crate) fn format_routing_profiles_table(
    profiles: &[RoutingProfile],
    active_name: Option<&str>,
) -> String {
    let columns = [
        Column {
            header: "ACT",
            align: Align::Left,
        },
        Column {
            header: "NAME",
            align: Align::Left,
        },
        Column {
            header: "ORDER",
            align: Align::Left,
        },
        Column {
            header: "STRATEGY",
            align: Align::Left,
        },
        Column {
            header: "DIRECT",
            align: Align::Right,
        },
        Column {
            header: "BLOCK",
            align: Align::Right,
        },
        Column {
            header: "PROXY",
            align: Align::Right,
        },
    ];

    let rows = profiles
        .iter()
        .map(|profile| {
            let is_active = active_name == Some(profile.name.as_str());
            let active_cell = if is_active {
                Cell::styled("*", Style::Green)
            } else {
                Cell::plain("")
            };
            vec![
                active_cell,
                Cell::plain(&profile.name),
                Cell::plain(profile.route_order.as_deref().unwrap_or("-")),
                Cell::plain(&profile.domain_strategy),
                Cell::plain(route_list_count(&profile.direct).to_string()),
                Cell::plain(route_list_count(&profile.block).to_string()),
                Cell::plain(route_list_count(&profile.proxy).to_string()),
            ]
        })
        .collect::<Vec<_>>();

    output::format_table(&columns, &rows, output::color_enabled())
}

pub fn format_routing_profiles(
    profiles: &[RoutingProfile],
    active_name: Option<&str>,
    format: ListFormat,
) -> crate::app::Result<String> {
    match format {
        ListFormat::Json => {
            let list = profiles
                .iter()
                .map(|profile| {
                    profile_summary_json(profile, active_name == Some(profile.name.as_str()))
                })
                .collect::<Vec<_>>();
            Ok(serde_json::to_string_pretty(&list)?)
        }
        ListFormat::Tsv => {
            let mut lines = Vec::with_capacity(profiles.len() + 1);
            lines.push(
                "active\tname\tglobal_proxy\torder\tstrategy\tdirect\tblock\tproxy".to_string(),
            );
            for profile in profiles {
                lines.push(format_profile_tsv_row(
                    profile,
                    active_name == Some(profile.name.as_str()),
                ));
            }
            Ok(lines.join("\n"))
        }
        ListFormat::Table => {
            if profiles.is_empty() {
                return Ok("No routing profiles configured in config.toml.".to_string());
            }
            Ok(format_routing_profiles_table(profiles, active_name))
        }
    }
}
