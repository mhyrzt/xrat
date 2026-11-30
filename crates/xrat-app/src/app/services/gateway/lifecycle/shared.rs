use std::{io, path::Path};

use serde::{Deserialize, Serialize};
use xrat_support::net::gateway_forwarding::InterfaceForwarding;

pub(super) const CAPTURE_FILE: &str = "gateway-capture-v1.json";

#[derive(Deserialize, Serialize)]
pub(super) struct CaptureIntent {
    pub(super) boot_id: uuid::Uuid,
    pub(super) installation_id: uuid::Uuid,
    pub(super) session_id: i64,
    pub(super) tun_name: String,
    pub(super) tun_index: std::num::NonZeroU32,
    pub(super) lan_forwarding: InterfaceForwarding,
    pub(super) capture_forwarding: InterfaceForwarding,
}

pub(super) fn lock(directory: &Path) -> io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("gateway.lock"))?;
    file.lock()?;
    Ok(file)
}

pub(super) fn verify_forwarding_disabled(lan: &str) -> io::Result<()> {
    super::super::validate_interface(lan).map_err(io::Error::other)?;
    for device in ["all", "default", lan] {
        let value =
            std::fs::read_to_string(format!("/proc/sys/net/ipv4/conf/{device}/forwarding"))?;
        if value.trim() != "0" {
            return Err(io::Error::other(format!(
                "IPv4 forwarding must be disabled for {device} before changing the gateway installation"
            )));
        }
    }
    Ok(())
}

pub(super) fn boot_id() -> io::Result<uuid::Uuid> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?
        .trim()
        .parse()
        .map_err(io::Error::other)
}
