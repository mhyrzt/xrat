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
                        "Cleared active routing profile '{previous}'; saved the inline routing selection."
                    ),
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
        }
        None => {
            println!(
                "{}",
                output::notice(
                    "No active routing profile is set; inline routing is selected.",
                    color,
                )
            );
        }
    }
    Ok(())
}
