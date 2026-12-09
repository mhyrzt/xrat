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
    pub direct_domains: Vec<String>,
    pub direct_cidrs: Vec<String>,
    pub block_domains: Vec<String>,
    pub block_cidrs: Vec<String>,
}

impl PacRules {
    pub fn try_from_routing(routing: &RoutingSettings) -> Result<Self, String> {
        let effective = routing.effective()?;
        Ok(Self {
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

    pub(crate) fn is_empty(&self) -> bool {
        self.direct_domains.is_empty()
            && self.direct_cidrs.is_empty()
            && self.block_domains.is_empty()
            && self.block_cidrs.is_empty()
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
