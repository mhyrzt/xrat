use super::*;
use crate::app::config::{AppConfig, RoutingSettings};
use sha2::{Digest, Sha256};

fn generate(routing: &RoutingSettings, singbox: bool) -> crate::app::Result<RuntimeLaunchConfig> {
    let dummy_node = xrat_model::Node {
        protocol: xrat_model::Protocol::Vless,
        address: "127.0.0.1".to_string(),
        port: 443,
        username: None,
        uuid: Some("00000000-0000-0000-0000-000000000000".to_string()),
        password: None,
        method: None,
        network: "tcp".to_string(),
        tls: None,
        sni: None,
        host: None,
        path: None,
        name: Some("test".to_string()),
        extensions: None,
        raw_config: String::new(),
    };

    if singbox {
        let options = build_singbox_routing_options(routing)?;
        let config = xrat_engines::singbox::generate_singbox_runtime_config(
            &dummy_node,
            Vec::new(),
            None,
            Some(&options),
        )
        .map_err(AppError::InvalidArgument)?;
        Ok(RuntimeLaunchConfig::Singbox(config))
    } else {
        let mut options = xrat_engines::xray::XrayGenOptions::default();
        apply_xray_routing_options(&mut options, routing)?;
        let mut config = xrat_engines::xray::generate_runtime_config_for_inbounds_with_options(
            &dummy_node,
            Some(("127.0.0.1", 1080, false)),
            None,
            &options,
        )
        .map_err(AppError::InvalidArgument)?;
        // The placeholder needs no transport. Xray's explicit "raw" spelling is invalid in V2Ray.
        for outbound in &mut config.outbounds {
            outbound.stream_settings = None;
        }
        Ok(RuntimeLaunchConfig::Xray(config))
    }
}

pub(crate) fn preview(
    routing: &RoutingSettings,
    singbox: bool,
) -> crate::app::Result<serde_json::Value> {
    Ok(match generate(routing, singbox)? {
        RuntimeLaunchConfig::Singbox(config) => serde_json::to_value(config.route)?,
        RuntimeLaunchConfig::Xray(config) => serde_json::to_value(config.routing)?,
        RuntimeLaunchConfig::OpenSsh(_) => {
            return Err(AppError::InvalidArgument(
                "SSH profiles use native OpenSSH and do not support routing policy preview".into(),
            ));
        }
        RuntimeLaunchConfig::RawXray(_) => unreachable!(),
    })
}

pub(crate) fn validate_change(
    context: &AppContext,
    before: &AppConfig,
    after: &AppConfig,
) -> crate::app::Result<()> {
    if before.routing.active_profile.is_none() && after.routing.active_profile.is_none() {
        return Ok(());
    }
    if before.runtime.engine == after.runtime.engine
        && before.routing.effective().ok() == after.routing.effective().ok()
    {
        return Ok(());
    }
    let paths = &context.runtime_paths;
    let (binary_path, validator) = match after.runtime.engine.as_str() {
        "sing-box" => (&paths.sing_box_path, RuntimeValidator::Singbox),
        "v2ray" => (&paths.v2ray_path, RuntimeValidator::V2ray),
        _ => (&paths.xray_path, RuntimeValidator::Xray),
    };
    let config = generate(&after.routing, validator == RuntimeValidator::Singbox)?;
    validate_native_config(
        &config,
        binary_path,
        validator,
        &paths.runtime_dir,
        std::sync::Arc::new(xrat_support::process::SystemProcessSpawner),
    )
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AppliedPolicy {
    session_id: i64,
    pid: u32,
    policy: PolicySource,
    digest: Option<String>,
}

fn fingerprint(routing: &RoutingSettings) -> Option<String> {
    let rules = routing.effective().ok()?;
    let data = serde_json::to_vec(&(
        rules.profile_name,
        rules.domain_strategy,
        rules.route_order,
        rules.global_proxy,
        rules.direct,
        rules.block,
        rules.proxy,
    ))
    .ok()?;
    Some(format!("{:x}", Sha256::digest(data)))
}

pub(super) fn record(context: &AppContext, session_id: i64, pid: u32, raw: bool) {
    let routing = &context.app_config.routing;
    let policy = AppliedPolicy {
        session_id,
        pid,
        policy: if raw {
            PolicySource::RawXray
        } else {
            PolicySource::from_settings(routing)
        },
        digest: if raw { None } else { fingerprint(routing) },
    };
    if let Ok(bytes) = serde_json::to_vec(&policy)
        && let Err(error) = crate::app::config::atomic_write(
            &context
                .runtime_paths
                .runtime_dir
                .join("routing-session.json"),
            &bytes,
        )
    {
        tracing::warn!(%error, "could not record running routing policy");
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PolicySource {
    Inline,
    Profile { name: String },
    RawXray,
    Unknown,
    Stopped,
}

impl PolicySource {
    fn from_settings(routing: &RoutingSettings) -> Self {
        match &routing.active_profile {
            Some(name) => Self::Profile { name: name.clone() },
            None => Self::Inline,
        }
    }

    fn label(&self) -> &str {
        match self {
            Self::Inline => "inline",
            Self::Profile { name } => name,
            Self::RawXray => "raw Xray config",
            Self::Unknown => "unknown",
            Self::Stopped => "none",
        }
    }
}

#[derive(serde::Serialize)]
pub(crate) struct RoutingStatus {
    saved: PolicySource,
    running: PolicySource,
    restart_required: Option<bool>,
}

impl std::fmt::Display for RoutingStatus {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Saved: {} · Running: {}",
            self.saved.label(),
            self.running.label()
        )?;
        if self.restart_required == Some(true) {
            formatter.write_str(" · restart required")?;
        }
        Ok(())
    }
}

pub(crate) async fn status(context: &AppContext, routing: &RoutingSettings) -> RoutingStatus {
    let saved = PolicySource::from_settings(routing);
    let mut restart_required = None;
    let running = match context.db.get_running_runtime_session().await {
        Ok(Some(session))
            if runtime_session_is_alive(
                &session,
                RuntimeService::new(context).process_ports.signals.as_ref(),
            ) =>
        {
            let policy = std::fs::read(
                context
                    .runtime_paths
                    .runtime_dir
                    .join("routing-session.json"),
            )
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AppliedPolicy>(&bytes).ok())
            .filter(|policy| {
                policy.session_id == session.id && Some(i64::from(policy.pid)) == session.process_id
            });
            match policy {
                Some(policy) => {
                    restart_required = policy
                        .digest
                        .zip(fingerprint(routing))
                        .map(|(old, new)| old != new);
                    policy.policy
                }
                None => PolicySource::Unknown,
            }
        }
        Ok(_) => PolicySource::Stopped,
        Err(_) => PolicySource::Unknown,
    };
    RoutingStatus {
        saved,
        running,
        restart_required,
    }
}

pub(crate) async fn summary(context: &AppContext, routing: &RoutingSettings) -> String {
    status(context, routing).await.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::config::RoutingProfile;
    use crate::app::tests::TestAppBuilder;

    #[tokio::test]
    async fn policy_snapshot_tracks_session_identity_and_same_name_edits() {
        let mut context = TestAppBuilder::new("policy-snapshot").build().await;
        context.app_config.routing.active_profile = Some("Office".into());
        context.app_config.routing.profiles.push(RoutingProfile {
            name: "Office".into(),
            ..Default::default()
        });
        let mut saved = context.app_config.routing.clone();
        let pid = std::process::id();
        let id = context
            .db
            .insert_runtime_session(&RuntimeSessionInsert {
                config_id: None,
                status: RuntimeSessionStatus::Running,
                process_id: Some(i64::from(pid)),
                socks_host: None,
                socks_port: None,
                http_host: None,
                http_port: None,
                shadowsocks_host: None,
                shadowsocks_port: None,
                started_at: None,
                stopped_at: None,
                failure_reason: None,
            })
            .await
            .unwrap();
        std::fs::create_dir_all(&context.runtime_paths.runtime_dir).unwrap();
        record(&context, id + 1, pid, false);
        assert!(summary(&context, &saved).await.ends_with("unknown"));
        record(&context, id, pid, false);
        assert!(summary(&context, &saved).await.ends_with("Running: Office"));
        saved.global_proxy = false;
        assert!(!summary(&context, &saved).await.contains("restart required"));
        saved.profiles[0].global_proxy = false;
        assert!(summary(&context, &saved).await.contains("restart required"));
        record(&context, id, pid, true);
        assert!(summary(&context, &saved).await.ends_with("raw Xray config"));
    }
}
