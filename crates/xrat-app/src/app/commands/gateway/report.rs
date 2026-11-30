mod checks;
mod config;
mod interfaces;
mod routes;

use crate::app::services::gateway;
use std::io::IsTerminal;

use super::super::output;

pub(super) fn format_report(
    action: &str,
    settings: &gateway::EffectiveSettings,
    report: Option<&gateway::Report>,
    message: &str,
) -> String {
    let color = output::color_enabled();
    let glyphs = std::io::stdout().is_terminal();
    let title = |text: &str| output::style_text(text, output::Style::Cyan, color);
    let mut lines = vec![
        title(&format!(
            "{} XRAT Gateway · {action}",
            if glyphs { "◆" } else { "*" }
        )),
        String::new(),
    ];
    config::append(&mut lines, settings, color, glyphs);
    if let Some(report) = report {
        interfaces::append(&mut lines, report, color, glyphs);
        routes::append(&mut lines, report, color, glyphs);
        checks::append(&mut lines, report, color, glyphs);
    }
    lines.push(String::new());
    lines.push(format!(
        "{} {message}",
        output::style_text(if glyphs { "⚠" } else { "!" }, output::Style::Yellow, color)
    ));
    lines.join("\n")
}

fn section_title(text: &str, glyphs: bool, color: bool) -> String {
    let text = if glyphs {
        format!("▸ {text}")
    } else {
        text.to_string()
    };
    output::style_text(&text, output::Style::Cyan, color)
}
