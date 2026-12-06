use crate::app::commands::tun;
use crate::app::services::{
    ConfigService,
    machine_service::{GatewayPayload, GatewayRequestKind, MachineClient},
};
use crate::app::{AppError, Result};
use crate::cli::{TunAction, TunArgs};
pub(super) async fn run(client: &MachineClient, args: &TunArgs) -> Result<()> {
    let enabled = matches!(args.action, TunAction::Enable(_));
    let (state, json) = match &args.action {
        TunAction::Status(args) => (client.overview().await?.tun, args.json),
        TunAction::Enable(args) | TunAction::Disable(args) => {
            if args.mode.is_some() {
                return Err(AppError::InvalidArgument("Machine split-tunnel policy requires administrator maintenance; configure its mode before enabling".into()));
            }
            let GatewayPayload::Tun(state) = client
                .call(GatewayRequestKind::Tun {
                    enabled: Some(enabled),
                })
                .await?
            else {
                return Err(super::entry::unexpected());
            };
            (state, args.json)
        }
        _ => return Err(AppError::InvalidArgument(
            "Machine TUN setup and split-tunnel policy require explicit administrator maintenance"
                .into(),
        )),
    };
    tun::print_tun_outcome(&ConfigService::for_machine(client.clone()), state, json).await
}
