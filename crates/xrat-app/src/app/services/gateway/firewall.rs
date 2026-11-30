#[cfg(target_os = "linux")]
mod active;
mod closed;
mod ownership;
mod readback;
#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
pub(super) use active::{close_capture, inspect_active};
pub(super) use closed::inspect_closed;
#[cfg(target_os = "linux")]
pub(super) use closed::{install_closed, verify_no_flow_offload};
#[cfg(target_os = "linux")]
pub(super) use ownership::{guard_exists, inspect_removable_guard, remove_closed};
pub(super) use ownership::{matches_lan, read_objects};

use readback::matches_closed;
use std::io;
#[cfg(target_os = "linux")]
use std::{fmt::Write, num::NonZeroU32};

use serde_json::{Value, json};
use xrat_support::net::{SystemTunInterfaceOps, TunInterfaceOps};

use super::journal::InstallIntent;

#[cfg(target_os = "linux")]
use xrat_support::net::firewall::gateway::TABLE;
#[cfg(not(target_os = "linux"))]
const TABLE: &str = "xrat_gateway";
