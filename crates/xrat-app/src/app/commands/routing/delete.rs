use crate::app::commands::output;
use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::RoutingDeleteArgs;

pub async fn run(context: &AppContext, args: &RoutingDeleteArgs) -> crate::app::Result<()> {
    let deleted = routing_profiles::delete_profile(context, &args.target, args.force).await?;
    println!(
        "{}",
        output::success(
            format!("Deleted routing profile '{}'.", deleted.name),
            output::color_enabled(),
        )
    );
    Ok(())
}
