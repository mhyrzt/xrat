use serde::Serialize;
use std::net::Ipv4Addr;
use xrat_support::net::KernelPolicyRule;

#[derive(Debug, Serialize)]
pub struct InterfaceAddress {
    pub(crate) name: String,
    pub(crate) address: Ipv4Addr,
    pub(crate) subnet: String,
    pub(crate) up: bool,
    pub(crate) point_to_point: bool,
    pub(crate) candidate: bool,
}

#[derive(Debug, Serialize)]
pub struct DefaultRoute {
    pub(crate) interface: String,
    pub(crate) gateway: Ipv4Addr,
    pub(crate) metric: u32,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub(crate) name: &'static str,
    pub(crate) state: &'static str,
    pub(crate) detail: String,
}

#[derive(Debug, Serialize, serde::Deserialize)]
pub(super) struct RouteObservation {
    #[serde(default)]
    pub(super) dst: Option<String>,
    #[serde(default)]
    pub(super) gateway: Option<String>,
    #[serde(default)]
    pub(super) dev: Option<String>,
    #[serde(default)]
    pub(super) table: Option<serde_json::Value>,
    #[serde(default)]
    pub(super) metric: Option<u32>,
    #[serde(default, rename = "type")]
    pub(super) route_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub(crate) interfaces: Vec<InterfaceAddress>,
    pub(crate) default_routes: Vec<DefaultRoute>,
    pub(crate) policy_rules: Vec<KernelPolicyRule>,
    pub(super) routes: Vec<RouteObservation>,
    pub(crate) checks: Vec<Check>,
    pub(super) ready: bool,
}

pub(super) fn check(name: &'static str, state: &'static str, detail: impl Into<String>) -> Check {
    Check {
        name,
        state,
        detail: detail.into(),
    }
}
