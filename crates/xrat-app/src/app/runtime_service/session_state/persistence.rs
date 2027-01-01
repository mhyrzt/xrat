use super::*;

pub(in super::super) struct ResolvedLaunch {
    pub(in super::super) gateway_installation: Option<uuid::Uuid>,
    pub(in super::super) binary_path: PathBuf,
    pub(in super::super) config: RuntimeLaunchConfig,
    pub(in super::super) ready_host: String,
    pub(in super::super) ready_port: u16,
    pub(in super::super) endpoints: RuntimeEndpoints,
    pub(in super::super) validator: RuntimeValidator,
    pub(in super::super) allowed_endpoints: Vec<std::net::SocketAddr>,
}

pub(in super::super) enum RuntimeLaunchConfig {
    RawXray(xrat_config::XrayDocument),
    Xray(xrat_engines::xray::XrayConfig),
    Singbox(SingboxConfig),
    OpenSsh(xrat_engines::openssh::OpenSshConfig),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum RuntimeValidator {
    Xray,
    V2ray,
    Singbox,
    OpenSsh,
}
