use crate::app::commands::output;
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::RoutingUseArgs;

pub async fn run(context: &AppContext, args: &RoutingUseArgs) -> crate::app::Result<()> {
    let profile = routing_profiles::activate_profile(context, &args.target).await?;
    let color = output::color_enabled();
    println!(
        "{}",
        output::success(
            format!("Switched active routing profile to '{}'.", profile.name),
            color,
        )
    );
    println!(
        "{}",
        output::format_kv(
            None,
            &[(
                "config",
                context.runtime_paths.config_path.display().to_string()
            )],
            color,
        )
    );
    println!(
        "{}",
        output::notice(
            "Restart a running daemon to load the saved rules. Reconnect any standalone session.",
            color,
        )
    );
    Ok(())
}
