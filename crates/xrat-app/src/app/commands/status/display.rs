use crate::app::commands::{output, runtime_output};
use crate::app::context::AppContext;
use crate::app::daemon::ipc::{DaemonResponse, RuntimeStatusPayload};

pub(super) async fn print_daemon_status(
    context: &AppContext,
    response: DaemonResponse<RuntimeStatusPayload>,
    as_json: bool,
) -> crate::app::Result<()> {
    if !response.ok {
        return Err(crate::app::AppError::InvalidArgument(response.message));
    }
    let payload = response.payload.ok_or_else(|| {
        crate::app::AppError::InvalidArgument("daemon status response missing payload".to_string())
    })?;
    let active_config_ref = runtime_output::config_label(
        &context.services().configs,
        payload.active_config_id,
        as_json,
    )
    .await?;
    let routing =
        crate::app::runtime_service::routing::status(context, &context.app_config.routing).await;
    print_payload(payload, active_config_ref, as_json, "daemon", Some(routing))
}

pub(crate) fn print_payload(
    payload: RuntimeStatusPayload,
    active_config_ref: Option<runtime_output::ConfigLabel>,
    as_json: bool,
    mode: &str,
    routing: Option<crate::app::runtime_service::routing::RoutingStatus>,
) -> crate::app::Result<()> {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "daemon": true,
                "routing": routing,
                "runtime": payload.runtime_status,
                "runtime_owned": payload.runtime_owned,
                "session_id": payload.session_id,
                "active_config_ref": active_config_ref.map(|config| config.reference),
                "pid_running": payload.pid_running,
                "http_api_enabled": payload.http_api_enabled,
                "http_api_addr": payload.http_api_addr,
                "tun": payload.tun,
            }))?
        );
        return Ok(());
    }

    let [config, subscription, reference] = active_config_ref
        .unwrap_or_else(|| runtime_output::ConfigLabel::reference_only("-"))
        .rows(["active config", "subscription", "config ref"]);
    println!(
        "{}",
        output::format_kv(
            Some("Runtime"),
            &[
                ("mode", mode.to_string()),
                (
                    "routing",
                    routing
                        .map(|policy| policy.to_string())
                        .unwrap_or_else(|| "unknown".into())
                ),
                ("status", payload.runtime_status),
                (
                    "owned",
                    output::bool_label(payload.runtime_owned).to_string()
                ),
                (
                    "session",
                    payload
                        .session_id
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                config,
                subscription,
                reference,
                (
                    "TUN capture",
                    payload
                        .tun
                        .as_ref()
                        .map(|tun| {
                            if tun.active {
                                format!(
                                    "active ({})",
                                    tun.interface.as_deref().unwrap_or("unknown")
                                )
                            } else if tun.enabled {
                                "enabled, inactive".into()
                            } else {
                                "disabled".into()
                            }
                        })
                        .unwrap_or_else(|| "unknown (restart daemon after upgrade)".into()),
                ),
                (
                    "pid running",
                    output::bool_label(payload.pid_running).to_string(),
                ),
                (
                    "http api",
                    if payload.http_api_enabled {
                        format!(
                            "enabled ({})",
                            payload.http_api_addr.as_deref().unwrap_or("unknown")
                        )
                    } else {
                        "disabled".to_string()
                    },
                ),
            ],
            output::color_enabled(),
        )
    );
    Ok(())
}
