use crate::app::config::RoutingSettings;

/// Local proxy endpoints used to render a PAC file. Hosts/ports are non-secret
/// and safe to expose; Shadowsocks credentials are intentionally excluded.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PacEndpoints {
    pub http: Option<(String, u16)>,
    pub socks: Option<(String, u16)>,
}

/// Routing rules translated into PAC decision lists.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PacRules {
    pub order: xrat_engines::routing::RouteOrder,
    pub default_direct: bool,
    pub delegate_to_engine: bool,
    pub proxy_domains: Vec<String>,
    pub proxy_cidrs: Vec<String>,
    pub direct_domains: Vec<String>,
    pub direct_cidrs: Vec<String>,
    pub block_domains: Vec<String>,
    pub block_cidrs: Vec<String>,
}

impl PacRules {
    pub fn try_from_routing(routing: &RoutingSettings) -> Result<Self, String> {
        let effective = routing.effective()?;
        let delegate_to_engine = [effective.direct, effective.block, effective.proxy]
            .iter()
            .any(|routes| {
                !routes.geosite.is_empty()
                    || !routes.geoip.is_empty()
                    || routes
                        .domain
                        .iter()
                        .any(|rule| super::render::domain_condition(rule).is_none())
                    || routes
                        .ip
                        .iter()
                        .any(|rule| super::render::cidr_condition(rule).is_none())
            });
        Ok(Self {
            order: xrat_engines::routing::RouteOrder::parse(effective.route_order)?,
            default_direct: !effective.global_proxy,
            delegate_to_engine,
            proxy_domains: effective.proxy.domain.clone(),
            proxy_cidrs: effective.proxy.ip.clone(),
            direct_domains: effective.direct.domain.clone(),
            direct_cidrs: effective.direct.ip.clone(),
            block_domains: effective.block.domain.clone(),
            block_cidrs: effective.block.ip.clone(),
        })
    }

    #[cfg(test)]
    pub fn from_routing(routing: &RoutingSettings) -> Self {
        Self::try_from_routing(routing).expect("test routing settings should be valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::config::{RouteList, RoutingProfile};

    #[test]
    fn try_from_routing_uses_active_profile_and_rejects_missing() {
        let mut settings = RoutingSettings {
            active_profile: Some("DirectRu".to_string()),
            direct: RouteList {
                domain: vec!["domain:inline.example".to_string()],
                ..Default::default()
            },
            profiles: vec![RoutingProfile {
                name: "DirectRu".to_string(),
                direct: RouteList {
                    domain: vec!["domain:ru".to_string()],
                    ip: vec!["10.0.0.0/8".to_string()],
                    ..Default::default()
                },
                block: RouteList {
                    domain: vec!["domain:ads.example".to_string()],
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };

        let pac = PacRules::try_from_routing(&settings).expect("active profile should build PAC");
        assert_eq!(pac.direct_domains, vec!["domain:ru"]);
        assert_eq!(pac.direct_cidrs, vec!["10.0.0.0/8"]);
        assert_eq!(pac.block_domains, vec!["domain:ads.example"]);

        settings.active_profile = None;
        let inline_pac =
            PacRules::try_from_routing(&settings).expect("inline rules should build PAC");
        assert_eq!(inline_pac.direct_domains, vec!["domain:inline.example"]);

        settings.active_profile = Some("Missing".to_string());
        assert!(PacRules::try_from_routing(&settings).is_err());
    }
}
