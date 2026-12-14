use clap::Subcommand;

use crate::cli::{
    AddArgs, CompletionsArgs, ConnectArgs, DaemonArgs, DbArgs, DeleteArgs, DisableArgs,
    DisconnectArgs, EnableArgs, GatewayArgs, GeoIpArgs, ImportArgs, InitArgs, InstallArgs,
    ListArgs, LogsArgs, ManpageArgs, ParseArgs, ProxyArgs, PurgeArgs, RestoreArgs, RotateArgs,
    RoutingArgs, ScanArgs, ServeArgs, SetupArgs, ShowArgs, StatusArgs, TestArgs, TuiArgs, TunArgs,
    UpdateArgs, UpgradeArgs, ValidateArgs, VersionArgs,
};

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(about = "Initialize config directory, config file, and database.")]
    Init(InitArgs),
    #[command(
        about = "Run post-install setup: proxy cores, init, daemon, completions, man pages, and desktop integration."
    )]
    Setup(SetupArgs),
    #[command(about = "Install Xray, V2Ray, or sing-box from its upstream release repository.")]
    Install(InstallArgs),
    #[command(about = "Import a subscription URL, file, or raw text into SQLite.")]
    Import(ImportArgs),
    #[command(about = "Add a single config URI directly to SQLite.")]
    Add(AddArgs),
    #[command(about = "List stored configs or subscriptions.")]
    List(ListArgs),
    #[command(about = "Show details for a config or subscription.")]
    Show(ShowArgs),
    #[command(about = "Enable a config.")]
    Enable(EnableArgs),
    #[command(about = "Disable a config.")]
    Disable(DisableArgs),
    #[command(about = "Delete a config (soft/hard) or a subscription with its configs.")]
    Delete(DeleteArgs),
    #[command(about = "Restore a soft-deleted config.")]
    Restore(RestoreArgs),
    #[command(about = "Permanently delete all soft-deleted configs.")]
    Purge(PurgeArgs),
    #[command(about = "Test connectivity and latency for stored configs.")]
    Test(Box<TestArgs>),
    #[command(about = "Scan candidate IPs for TCP reachability and persist results.")]
    Scan(ScanArgs),
    #[command(about = "Start a managed proxy runtime for a stored config.")]
    Connect(ConnectArgs),
    #[command(about = "Stop the active managed proxy runtime.")]
    Disconnect(DisconnectArgs),
    #[command(about = "Show the managed proxy runtime status.")]
    Status(StatusArgs),
    #[command(about = "Show app events plus xray-core / sing-box engine logs.")]
    Logs(LogsArgs),
    #[command(about = "Run or control the XRAT daemon supervisor process.")]
    Daemon(DaemonArgs),
    #[command(about = "Inspect and maintain the XRAT database.")]
    Db(DbArgs),
    #[command(about = "Control automatic proxy rotation scheduling via the daemon.")]
    Rotate(RotateArgs),
    #[command(
        about = "Manage named routing profiles, import happ:// deeplinks, and switch active routing rules."
    )]
    Routing(RoutingArgs),
    #[command(about = "Local proxy endpoints and host/session integration helpers.")]
    Proxy(ProxyArgs),
    #[command(about = "Start the local Axum HTTP API server.")]
    Serve(ServeArgs),
    #[command(about = "Start the interactive terminal UI.")]
    Tui(TuiArgs),
    #[command(about = "Start the browser management UI.")]
    Webui(crate::cli::WebUiArgs),
    #[command(about = "Read a password from stdin and print its Argon2id hash.")]
    HashPassword(crate::cli::HashPasswordArgs),
    #[command(about = "Prepare and inspect system privileges for managed TUN capture.")]
    Tun(TunArgs),
    #[command(about = "Inspect and manage the Linux IPv4 network gateway.")]
    Gateway(GatewayArgs),
    #[command(about = "Refresh stored subscriptions.")]
    Update(UpdateArgs),
    #[command(about = "Parse and validate config links without persisting.")]
    Parse(ParseArgs),
    #[command(about = "Validate an XRAT config.toml file.")]
    Validate(ValidateArgs),
    #[command(about = "Self-upgrade xrat from the latest release or by building from source.")]
    Upgrade(UpgradeArgs),
    #[command(about = "Print the xrat version.")]
    Version(VersionArgs),
    #[command(name = "mmdb", about = "Inspect and manage GeoLite2 MMDB assets.")]
    Mmdb(GeoIpArgs),
    #[command(hide = true)]
    Manpage(ManpageArgs),
    #[command(hide = true)]
    Completions(CompletionsArgs),
}
