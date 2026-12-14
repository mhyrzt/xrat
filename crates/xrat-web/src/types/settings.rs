use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    pub path: String,
    pub label: String,
    pub value: String,
    pub kind: String,
    pub options: Vec<String>,
    pub effect: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub revision: String,
    pub items: Vec<Setting>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SettingUpdate {
    pub revision: String,
    pub path: String,
    pub value: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SettingChange {
    pub path: String,
    pub value: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SettingsBatchUpdate {
    pub revision: String,
    pub changes: Vec<SettingChange>,
}

pub fn sniffing_constraint(path: &str, value: impl Fn(&str) -> String) -> Option<&'static str> {
    if !matches!(
        path,
        "runtime.sniffing.route_only" | "runtime.sniffing.domains_excluded"
    ) || value("runtime.engine") != "sing-box"
        || value("runtime.sniffing.enabled") != "true"
        || value("runtime.sniffing.metadata_only") == "true"
    {
        return None;
    }
    match path {
        "runtime.sniffing.route_only" if value(path) == "true" => {
            Some("sing-box payload sniffing requires route-only mode.")
        }
        "runtime.sniffing.domains_excluded" if value(path).is_empty() => {
            Some("sing-box payload sniffing does not support domain exclusions.")
        }
        _ => None,
    }
}
