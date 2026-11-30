use crate::app::commands::output::{self, Align, Cell, Column};
use crate::app::services::gateway::Report;

pub(super) fn append(lines: &mut Vec<String>, report: &Report, color: bool, glyphs: bool) {
    if report.interfaces.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(super::section_title("IPv4 interfaces", glyphs, color));
    let columns = ["", "Interface", "Address", "Subnet", "Status"].map(|header| Column {
        header,
        align: Align::Left,
    });
    let rows = report
        .interfaces
        .iter()
        .map(|interface| {
            let marker = if interface.candidate {
                (if glyphs { "●" } else { "+" }, output::Style::Cyan)
            } else {
                (if glyphs { "○" } else { "-" }, output::Style::Dim)
            };
            vec![
                Cell::styled(marker.0, marker.1),
                Cell::plain(&interface.name),
                Cell::plain(interface.address.to_string()),
                Cell::plain(&interface.subnet),
                Cell::plain(if interface.candidate {
                    "LAN candidate"
                } else if !interface.up {
                    "down"
                } else if interface.point_to_point {
                    "point-to-point"
                } else {
                    "not a LAN candidate"
                }),
            ]
        })
        .collect::<Vec<_>>();
    lines.push(output::format_table(&columns, &rows, color));
}
