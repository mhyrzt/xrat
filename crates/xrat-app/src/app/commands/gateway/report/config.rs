use crate::app::commands::output;
use crate::app::services::gateway;

pub(super) fn append(
    lines: &mut Vec<String>,
    settings: &gateway::EffectiveSettings,
    color: bool,
    glyphs: bool,
) {
    let value = |setting: &gateway::ValueWithSource<Option<String>>| match &setting.value {
        Some(value) => format!("{value} ({})", setting.source),
        None => "not determined".to_string(),
    };
    let local = if settings.local_subnets.value.is_empty() {
        "none".to_string()
    } else {
        format!(
            "{} ({})",
            settings.local_subnets.value.join(", "),
            settings.local_subnets.source
        )
    };
    let rows = [
        ("LAN interface", value(&settings.interface)),
        ("LAN subnet", value(&settings.lan_subnet)),
        ("Extra local subnets", local),
    ];
    lines.push(super::section_title("Configuration", glyphs, color));
    lines.push(output::format_kv(None, &rows, color));
}
