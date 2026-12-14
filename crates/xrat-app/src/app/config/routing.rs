use serde::{Deserialize, Serialize};
use xrat_config::happ::{HappRoutingPayload, SplitRules, split_rules};

use super::defaults;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoutingSettings {
    pub active_profile: Option<String>,
    pub domain_strategy: String,
    pub route_order: Option<String>,
    pub global_proxy: bool,
    pub direct: RouteList,
    pub block: RouteList,
    pub proxy: RouteList,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<RoutingProfile>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoutingProfile {
    pub name: String,
    pub domain_strategy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_order: Option<String>,
    pub global_proxy: bool,
    pub direct: RouteList,
    pub block: RouteList,
    pub proxy: RouteList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoutingRulesRef<'a> {
    pub profile_name: Option<&'a str>,
    pub domain_strategy: &'a str,
    pub route_order: Option<&'a str>,
    pub global_proxy: bool,
    pub direct: &'a RouteList,
    pub block: &'a RouteList,
    pub proxy: &'a RouteList,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct RouteList {
    pub domain: Vec<String>,
    pub ip: Vec<String>,
    pub geosite: Vec<String>,
    pub geoip: Vec<String>,
}

impl Default for RoutingSettings {
    fn default() -> Self {
        Self {
            active_profile: None,
            domain_strategy: defaults::DEFAULT_ROUTING_DOMAIN_STRATEGY.to_string(),
            route_order: None,
            global_proxy: true,
            direct: RouteList::default(),
            block: RouteList::default(),
            proxy: RouteList::default(),
            profiles: Vec::new(),
        }
    }
}

impl Default for RoutingProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            domain_strategy: defaults::DEFAULT_ROUTING_DOMAIN_STRATEGY.to_string(),
            route_order: None,
            global_proxy: true,
            direct: RouteList::default(),
            block: RouteList::default(),
            proxy: RouteList::default(),
        }
    }
}

impl RouteList {
    pub fn from_happ_lists(sites: &[String], ips: &[String]) -> Self {
        let SplitRules {
            domain,
            geosite,
            ip,
            geoip,
        } = split_rules(sites, ips);
        Self {
            domain,
            ip,
            geosite,
            geoip,
        }
    }

    pub fn to_happ_sites(&self) -> Vec<String> {
        join_prefixed_entries(&self.geosite, "geosite:", &self.domain)
    }

    pub fn to_happ_ips(&self) -> Vec<String> {
        join_prefixed_entries(&self.geoip, "geoip:", &self.ip)
    }
}

fn join_prefixed_entries(prefixed: &[String], prefix: &str, plain: &[String]) -> Vec<String> {
    let mut output = Vec::with_capacity(prefixed.len() + plain.len());
    for entry in prefixed {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with(prefix) {
            output.push(trimmed.to_string());
        } else {
            output.push(format!("{prefix}{trimmed}"));
        }
    }
    for entry in plain {
        let trimmed = entry.trim();
        if !trimmed.is_empty() {
            output.push(trimmed.to_string());
        }
    }
    output
}

impl RoutingSettings {
    pub fn effective(&self) -> Result<RoutingRulesRef<'_>, String> {
        match self.active_profile.as_deref() {
            Some(name) => {
                let profile = self
                    .profiles
                    .iter()
                    .find(|entry| entry.name == name)
                    .ok_or_else(|| {
                        format!(
                            "active routing profile '{name}' was not found in [[routing.profiles]]"
                        )
                    })?;
                Ok(RoutingRulesRef {
                    profile_name: Some(profile.name.as_str()),
                    domain_strategy: profile.domain_strategy.as_str(),
                    route_order: profile.route_order.as_deref(),
                    global_proxy: profile.global_proxy,
                    direct: &profile.direct,
                    block: &profile.block,
                    proxy: &profile.proxy,
                })
            }
            None => Ok(RoutingRulesRef {
                profile_name: None,
                domain_strategy: self.domain_strategy.as_str(),
                route_order: self.route_order.as_deref(),
                global_proxy: self.global_proxy,
                direct: &self.direct,
                block: &self.block,
                proxy: &self.proxy,
            }),
        }
    }
}

impl RoutingProfile {
    pub fn from_happ_payload(payload: &HappRoutingPayload) -> Self {
        Self {
            name: payload.name.trim().to_string(),
            domain_strategy: payload
                .domain_strategy
                .clone()
                .unwrap_or_else(|| defaults::DEFAULT_ROUTING_DOMAIN_STRATEGY.to_string()),
            route_order: payload.route_order.clone(),
            global_proxy: payload.global_proxy,
            direct: RouteList::from_happ_lists(&payload.direct_sites, &payload.direct_ip),
            block: RouteList::from_happ_lists(&payload.block_sites, &payload.block_ip),
            proxy: RouteList::from_happ_lists(&payload.proxy_sites, &payload.proxy_ip),
        }
    }

    pub fn to_happ_payload(&self) -> HappRoutingPayload {
        HappRoutingPayload {
            name: self.name.clone(),
            global_proxy: self.global_proxy,
            route_order: self.route_order.clone(),
            domain_strategy: Some(self.domain_strategy.clone()),
            direct_sites: self.direct.to_happ_sites(),
            direct_ip: self.direct.to_happ_ips(),
            proxy_sites: self.proxy.to_happ_sites(),
            proxy_ip: self.proxy.to_happ_ips(),
            block_sites: self.block.to_happ_sites(),
            block_ip: self.block.to_happ_ips(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile(name: &str) -> RoutingProfile {
        RoutingProfile {
            name: name.to_string(),
            domain_strategy: "IPIfNonMatch".to_string(),
            route_order: Some("block-proxy-direct".to_string()),
            global_proxy: false,
            direct: RouteList {
                domain: vec!["domain:ru".to_string()],
                ip: vec!["10.0.0.0/8".to_string()],
                geosite: vec!["category-ru".to_string()],
                geoip: vec!["ru".to_string()],
            },
            block: RouteList {
                geosite: vec!["category-ads-all".to_string()],
                ..Default::default()
            },
            proxy: RouteList {
                domain: vec!["domain:youtube.com".to_string()],
                ..Default::default()
            },
        }
    }

    #[test]
    fn effective_uses_inline_rules_when_no_active_profile() {
        let settings = RoutingSettings {
            direct: RouteList {
                domain: vec!["domain:example.org".to_string()],
                ..Default::default()
            },
            profiles: vec![sample_profile("Bypass")],
            ..Default::default()
        };

        let effective = settings.effective().expect("inline rules should resolve");
        assert_eq!(effective.profile_name, None);
        assert_eq!(effective.direct.domain, vec!["domain:example.org"]);
        assert!(effective.global_proxy);
    }

    #[test]
    fn effective_uses_matching_active_profile() {
        let settings = RoutingSettings {
            active_profile: Some("Bypass".to_string()),
            direct: RouteList {
                domain: vec!["domain:inline.test".to_string()],
                ..Default::default()
            },
            profiles: vec![sample_profile("Bypass")],
            ..Default::default()
        };

        let effective = settings.effective().expect("active profile should resolve");
        assert_eq!(effective.profile_name, Some("Bypass"));
        assert_eq!(effective.domain_strategy, "IPIfNonMatch");
        assert_eq!(effective.route_order, Some("block-proxy-direct"));
        assert!(!effective.global_proxy);
        assert_eq!(effective.direct.domain, vec!["domain:ru"]);
    }

    #[test]
    fn effective_errors_when_active_profile_missing() {
        let settings = RoutingSettings {
            active_profile: Some("Missing".to_string()),
            ..Default::default()
        };

        let err = settings
            .effective()
            .expect_err("missing active profile must error");
        assert!(err.contains("Missing"));
    }

    #[test]
    fn profile_round_trips_happ_payload() {
        let original = sample_profile("RoundTrip");
        let payload = original.to_happ_payload();
        let decoded = RoutingProfile::from_happ_payload(&payload);
        assert_eq!(decoded, original);
    }
}
