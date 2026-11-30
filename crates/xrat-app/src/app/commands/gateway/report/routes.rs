use crate::app::commands::output::{self, Align, Cell, Column};
use crate::app::services::gateway::Report;

pub(super) fn append(lines: &mut Vec<String>, report: &Report, color: bool, glyphs: bool) {
    append_default_routes(lines, report, color, glyphs);
    append_policy_rules(lines, report, color, glyphs);
}

fn append_default_routes(lines: &mut Vec<String>, report: &Report, color: bool, glyphs: bool) {
    if report.default_routes.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(super::section_title(
        "Main-table default routes",
        glyphs,
        color,
    ));
    let columns = ["", "Interface", "Gateway", "Metric"].map(|header| Column {
        header,
        align: Align::Left,
    });
    let rows = report
        .default_routes
        .iter()
        .map(|route| {
            vec![
                Cell::styled(if glyphs { "↗" } else { ">" }, output::Style::Cyan),
                Cell::plain(&route.interface),
                Cell::plain(route.gateway.to_string()),
                Cell::plain(route.metric.to_string()),
            ]
        })
        .collect::<Vec<_>>();
    lines.push(output::format_table(&columns, &rows, color));
}

fn append_policy_rules(lines: &mut Vec<String>, report: &Report, color: bool, glyphs: bool) {
    if report.policy_rules.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(super::section_title("IPv4 policy rules", glyphs, color));
    let columns = [
        "Priority",
        "Table",
        "Action",
        "Source prefix",
        "Destination prefix",
    ]
    .map(|header| Column {
        header,
        align: Align::Left,
    });
    let rows = report
        .policy_rules
        .iter()
        .map(|rule| {
            vec![
                Cell::plain(
                    rule.priority()
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "unknown".into()),
                ),
                Cell::plain(
                    rule.attributes
                        .iter()
                        .find(|attribute| attribute.kind == 15)
                        .and_then(|attribute| <[u8; 4]>::try_from(attribute.value.as_slice()).ok())
                        .map(u32::from_ne_bytes)
                        .unwrap_or(rule.table as u32)
                        .to_string(),
                ),
                Cell::plain(rule.action.to_string()),
                Cell::plain(rule.source_prefix.to_string()),
                Cell::plain(rule.destination_prefix.to_string()),
            ]
        })
        .collect::<Vec<_>>();
    lines.push(output::format_table(&columns, &rows, color));
    lines.push("  Selectors and referenced tables require further inspection.".into());
}
