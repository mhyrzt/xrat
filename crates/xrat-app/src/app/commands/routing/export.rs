use crate::app::context::AppContext;
use crate::app::services::routing_profiles;
use crate::cli::RoutingExportArgs;

pub async fn run(context: &AppContext, args: &RoutingExportArgs) -> crate::app::Result<()> {
    let (_is_active, profile) = routing_profiles::resolve_profile(context, args.target.as_deref())?;
    let link = routing_profiles::export_link(&profile, args.on_add)?;
    println!("{link}");
    Ok(())
}
