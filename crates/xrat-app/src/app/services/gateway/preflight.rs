mod boundary;
mod conflicts;
mod engine;
mod inspect;
mod intent;
mod kernel;
mod models;
mod privileges;
mod routing;
#[cfg(test)]
mod tests;
mod topology;

use engine::{inspect_engine, inspect_tun_metadata};
pub use inspect::inspect;
pub use models::Report;
use models::{Check, DefaultRoute, InterfaceAddress, RouteObservation, check};
use privileges::{caller_privileges, inspect_runtime_owner};
use routing::{inspect_upstream, read_routes};
use topology::{parse_default_routes, select_lan};

use super::EffectiveSettings;
use std::net::Ipv4Addr;
