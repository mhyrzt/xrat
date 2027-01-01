use clap::Args;

#[derive(Debug, Args)]
#[command(about = "Add a single config URI directly to SQLite.")]
pub struct AddArgs {
    #[arg(
        help = "Config URI to add, e.g. vless://..., vmess://..., ss://..., trojan://..., or hysteria2://..."
    )]
    pub input: String,

    #[arg(
        long = "password",
        value_name = "PASSWORD",
        help = "Password for password-protected NPVT/NPVS input."
    )]
    pub password: Option<String>,
}
