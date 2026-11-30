use crate::app::commands::output;
use crate::app::services::gateway::Report;

pub(super) fn append(lines: &mut Vec<String>, report: &Report, color: bool, glyphs: bool) {
    lines.push(String::new());
    lines.push(super::section_title("Checks", glyphs, color));
    for check in &report.checks {
        let label = match check.name {
            "lan_interface" => "LAN interface",
            "lan_subnet" => "LAN subnet",
            "upstream_routes" => "Upstream routes",
            "upstream_topology" => "Upstream topology",
            "caller_privileges" => "Caller privileges",
            "tun_device" => "TUN device",
            "remaining_checks" => "Remaining checks",
            "policy_rules" => "Policy rules",
            "routing_tables" => "Routing tables",
            "runtime_owner" => "Runtime owner",
            "firewall_tool" => "Firewall tool",
            "engine" => "Engine preference",
            "firewall_chains" => "Firewall chains",
            "rule_marks" => "Policy marks",
            "tun_collision" => "TUN ownership",
            "network_sysctls" => "IPv4 settings",
            "dns_boundary" => "DNS boundary",
            "ipv6_boundary" => "IPv6 boundary",
            "recovery" => "Recovery",
            "interfaces" => "Interfaces",
            "platform" => "Platform",
            other => other,
        };
        let (symbol, state, style) = match check.state {
            "ok" => (if glyphs { "✓" } else { "+" }, "OK", output::Style::Green),
            "failed" => (if glyphs { "✗" } else { "!" }, "FAIL", output::Style::Red),
            "unknown" => ("?", "UNKNOWN", output::Style::Dim),
            _ => (
                if glyphs { "◐" } else { "~" },
                "INCOMPLETE",
                output::Style::Yellow,
            ),
        };
        lines.push(format!(
            "  {} {}  {}",
            output::style_text(&format!("{symbol} {state:<10}"), style, color),
            output::style_text(&format!("{label:<17}"), output::Style::Cyan, color),
            check.detail
        ));
    }
}
