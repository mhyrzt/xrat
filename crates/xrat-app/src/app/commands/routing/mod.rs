mod clear;
mod delete;
mod export;
pub(crate) mod import;
mod list;
mod show;
mod use_cmd;

use crate::app::context::AppContext;
use crate::cli::{RoutingArgs, RoutingCommand};

pub async fn run(context: &AppContext, args: &RoutingArgs) -> crate::app::Result<()> {
    match &args.command {
        RoutingCommand::List(args) => list::run(context, args).await,
        RoutingCommand::Import(args) => import::run(context, args).await,
        RoutingCommand::Use(args) => use_cmd::run(context, args).await,
        RoutingCommand::Clear => clear::run(context).await,
        RoutingCommand::Show(args) => show::run(context, args).await,
        RoutingCommand::Delete(args) => delete::run(context, args).await,
        RoutingCommand::Export(args) => export::run(context, args).await,
    }
}
