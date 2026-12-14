use clap::{Args, Subcommand};

use super::ListFormat;

#[derive(Debug, Args)]
#[command(
    about = "Manage named routing profiles, import happ:// deeplinks, and switch active routing rules."
)]
pub struct RoutingArgs {
    #[command(subcommand)]
    pub command: RoutingCommand,
}

#[derive(Debug, Subcommand)]
pub enum RoutingCommand {
    #[command(about = "List routing profiles configured in config.toml.")]
    List(RoutingListArgs),

    #[command(about = "Import a routing profile from a happ://routing/(add|onadd) link or file.")]
    Import(RoutingImportArgs),

    #[command(about = "Switch [routing].active_profile in config.toml.")]
    Use(RoutingUseArgs),

    #[command(
        about = "Clear [routing].active_profile in config.toml and restore inline [routing] rules."
    )]
    Clear,

    #[command(about = "Show details of a routing profile (or active profile).")]
    Show(RoutingShowArgs),

    #[command(about = "Delete a routing profile from config.toml.")]
    Delete(RoutingDeleteArgs),

    #[command(about = "Export a routing profile as a happ://routing/add/ deeplink.")]
    Export(RoutingExportArgs),
}

#[derive(Debug, Args)]
pub struct RoutingListArgs {
    #[arg(
        short = 'f',
        long = "format",
        default_value = "table",
        help = "Output format: table, tsv, or json [default: table]."
    )]
    pub format: ListFormat,
}

#[derive(Debug, Args)]
pub struct RoutingImportArgs {
    #[arg(help = "Routing source: a happ://routing/(add|onadd)/<base64> link or local file path.")]
    pub input: String,

    #[arg(
        short = 'n',
        long = "name",
        help = "Override the profile name from the payload."
    )]
    pub name: Option<String>,

    #[arg(
        long = "use",
        help = "Immediately activate this profile by setting [routing].active_profile in config.toml."
    )]
    pub r#use: bool,

    #[arg(
        long,
        help = "Replace a saved profile with the same name, including an active profile."
    )]
    pub replace: bool,

    #[arg(
        short = 'f',
        long = "format",
        default_value = "table",
        help = "Output format: table, tsv, or json [default: table]."
    )]
    pub format: ListFormat,
}

#[derive(Debug, Args)]
pub struct RoutingUseArgs {
    #[arg(help = "Name of the routing profile to activate.")]
    pub target: String,
}

#[derive(Debug, Args)]
pub struct RoutingShowArgs {
    #[arg(
        help = "Name of the routing profile to show. Defaults to the active profile if omitted."
    )]
    pub target: Option<String>,

    #[arg(
        short = 'f',
        long = "format",
        default_value = "table",
        help = "Output format: table, tsv, or json [default: table]."
    )]
    pub format: ListFormat,
}

#[derive(Debug, Args)]
pub struct RoutingDeleteArgs {
    #[arg(help = "Name of the routing profile to delete.")]
    pub target: String,

    #[arg(
        long = "force",
        help = "Allow deleting even if the profile is currently active."
    )]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct RoutingExportArgs {
    #[arg(
        help = "Name of the routing profile to export. Defaults to the active profile if omitted."
    )]
    pub target: Option<String>,

    #[arg(
        long = "on-add",
        alias = "onadd",
        help = "Generate a happ://routing/onadd/ link instead of happ://routing/add/."
    )]
    pub on_add: bool,
}
