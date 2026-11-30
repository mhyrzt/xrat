mod capture;
mod install;
mod recovery;
mod remove;
mod shared;
#[cfg(test)]
mod tests;

pub(crate) use capture::{activate, deactivate};
pub(super) use capture::{inspect_active, preflight_launch_routes};
pub(super) use install::establish_closed_guard;
pub(crate) use install::install;
#[cfg(test)]
use install::verify_install_guard;
pub(crate) use recovery::recover_boot;
pub(crate) use remove::remove;

use shared::{CAPTURE_FILE, CaptureIntent, boot_id, lock, verify_forwarding_disabled};
use std::{io, num::NonZeroU32, path::Path};

use super::{firewall, journal};
use xrat_support::net::{
    SystemTunInterfaceOps, TunInterfaceOps,
    firewall::{gateway, nftables},
    gateway_forwarding::InterfaceForwarding,
    gateway_routing,
};
