use super::list::{format_profile_tsv_row, format_routing_profiles_table, profile_summary_json};
use crate::app::commands::output;
use crate::app::config::RoutingProfile;
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::{ListFormat, RoutingImportArgs};

pub async fn run(context: &AppContext, args: &RoutingImportArgs) -> crate::app::Result<()> {
    let imported = routing_profiles::import_input(
        context,
        &args.input,
        args.name.as_deref(),
        args.r#use,
        args.replace,
    )
    .await?;

    print_imported_profile(&imported.profile, imported.is_active, args.format)
}

pub(crate) fn print_imported_profile(
    profile: &RoutingProfile,
    is_active: bool,
    format: ListFormat,
) -> crate::app::Result<()> {
    match format {
        ListFormat::Json => {
            println!(
                "{}",
                serde_json::to_string_pretty(&profile_summary_json(profile, is_active))?
            );
        }
        ListFormat::Tsv => {
            println!("{}", format_profile_tsv_row(profile, is_active));
        }
        ListFormat::Table => {
            let message = if is_active {
                format!(
                    "Saved active routing profile '{}'. Restart a running daemon to load changes. Reconnect any standalone session.",
                    profile.name
                )
            } else {
                format!("Imported routing profile '{}'.", profile.name)
            };
            println!("{}", output::success(message, output::color_enabled()));
            let active_name = is_active.then_some(profile.name.as_str());
            println!(
                "{}",
                format_routing_profiles_table(std::slice::from_ref(profile), active_name)
            );
        }
    }

    Ok(())
}
