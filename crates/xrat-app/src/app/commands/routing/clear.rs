use crate::app::commands::output;
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;

pub async fn run(context: &AppContext) -> crate::app::Result<()> {
    let color = output::color_enabled();
    match routing_profiles::clear_active_profile(context).await? {
        Some(previous) => {
            println!(
                "{}",
                output::success(
                    format!(
                        "Cleared active routing profile '{previous}'; inline [routing] rules now apply."
                    ),
                    color,
                )
            );
            println!(
                "{}",
                output::notice(
                    "Reconnect or restart the daemon if a session is running to apply the updated rules.",
                    color,
                )
            );
        }
        None => {
            println!(
                "{}",
                output::notice(
                    "No active routing profile is set; inline [routing] rules already apply.",
                    color,
                )
            );
        }
    }
    Ok(())
}
