use serde_json::json;

use crate::app::commands::output;
use crate::app::config::RouteList;
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::{ListFormat, RoutingShowArgs};

pub async fn run(context: &AppContext, args: &RoutingShowArgs) -> crate::app::Result<()> {
    let (is_active, profile) = routing_profiles::resolve_profile(context, args.target.as_deref())?;

    match args.format {
        ListFormat::Json => {
            let json_value = json!({
                "name": profile.name,
                "is_active": is_active,
                "global_proxy": profile.global_proxy,
                "route_order": profile.route_order,
                "domain_strategy": profile.domain_strategy,
                "direct": route_list_json(&profile.direct),
                "block": route_list_json(&profile.block),
                "proxy": route_list_json(&profile.proxy),
            });
            println!("{}", serde_json::to_string_pretty(&json_value)?);
        }
        ListFormat::Tsv => {
            println!("name\t{}", profile.name);
            println!("active\t{is_active}");
            println!("global_proxy\t{}", profile.global_proxy);
            println!(
                "route_order\t{}",
                profile.route_order.as_deref().unwrap_or("-")
            );
            println!("domain_strategy\t{}", profile.domain_strategy);
            println!("direct_sites\t{}", profile.direct.to_happ_sites().join(","));
            println!("direct_ip\t{}", profile.direct.to_happ_ips().join(","));
            println!("block_sites\t{}", profile.block.to_happ_sites().join(","));
            println!("block_ip\t{}", profile.block.to_happ_ips().join(","));
            println!("proxy_sites\t{}", profile.proxy.to_happ_sites().join(","));
            println!("proxy_ip\t{}", profile.proxy.to_happ_ips().join(","));
        }
        ListFormat::Table => {
            let color = output::color_enabled();
            println!(
                "{}",
                output::format_kv(
                    Some(&format!("Routing Profile: {}", profile.name)),
                    &[
                        (
                            "Active",
                            if is_active { "Yes (*)" } else { "No" }.to_string()
                        ),
                        ("Global Proxy", profile.global_proxy.to_string()),
                        (
                            "Route Order",
                            profile.route_order.as_deref().unwrap_or("-").to_string()
                        ),
                        ("Domain Strategy", profile.domain_strategy.clone()),
                    ],
                    color,
                )
            );

            print_rule_group("Direct Rules (Bypass)", &profile.direct, color);
            print_rule_group("Block Rules (Rejected)", &profile.block, color);
            print_rule_group("Proxy Rules (Proxied)", &profile.proxy, color);
        }
    }

    Ok(())
}

fn route_list_json(routes: &RouteList) -> serde_json::Value {
    json!({
        "domains": routes.domain,
        "geosites": routes.geosite,
        "ips": routes.ip,
        "geoips": routes.geoip,
    })
}

fn print_rule_group(title: &str, routes: &RouteList, color: bool) {
    let mut rows = Vec::new();
    if !routes.geosite.is_empty() {
        rows.push(("Geosites", routes.geosite.join(", ")));
    }
    if !routes.domain.is_empty() {
        rows.push(("Domains", routes.domain.join(", ")));
    }
    if !routes.geoip.is_empty() {
        rows.push(("GeoIPs", routes.geoip.join(", ")));
    }
    if !routes.ip.is_empty() {
        rows.push(("IPs/CIDR", routes.ip.join(", ")));
    }
    if rows.is_empty() {
        rows.push(("Rules", "(none)".to_string()));
    }
    println!("{}", output::format_kv(Some(title), &rows, color));
}
