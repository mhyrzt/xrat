use crate::app::commands::output;
use crate::app::services::ConfigService;
use std::net::IpAddr;
use xrat_db::SubscriptionRecord;
use xrat_model::{ConfigId, ConfigRef, SubscriptionId};
use xrat_support::net::{LocalIpResolver, SystemLocalIpResolver, format_host_port};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ConfigLabel {
    pub reference: String,
    name: String,
    subscription: String,
}

impl ConfigLabel {
    pub(super) fn reference_only(reference: impl Into<String>) -> Self {
        Self {
            reference: reference.into(),
            name: "-".into(),
            subscription: "-".into(),
        }
    }

    pub(super) fn rows(self, labels: [&str; 3]) -> [(&str, String); 3] {
        let [name, subscription, reference] = labels;
        [
            (name, self.name),
            (subscription, self.subscription),
            (reference, self.reference),
        ]
    }
}

pub(super) async fn config_label(
    configs: &ConfigService,
    id: Option<ConfigId>,
    json: bool,
) -> crate::app::Result<Option<ConfigLabel>> {
    let Some(id) = id else {
        return Ok(None);
    };
    if json {
        return Ok(configs
            .reference(id)
            .await?
            .map(ConfigLabel::reference_only));
    }

    Ok(Some(config_label_by_id(configs, id, None).await))
}

pub(super) async fn config_label_by_ref(configs: &ConfigService, reference: &str) -> ConfigLabel {
    match configs.resolve_id(&ConfigRef::from(reference)).await {
        Ok(Some(id)) => config_label_by_id(configs, id, Some(reference)).await,
        _ => ConfigLabel::reference_only(reference),
    }
}

pub(super) async fn config_label_by_id(
    configs: &ConfigService,
    id: ConfigId,
    display_ref: Option<&str>,
) -> ConfigLabel {
    let Ok(Some(detail)) = configs.detail(id).await else {
        return ConfigLabel::reference_only(
            display_ref.map_or_else(|| id.to_string(), str::to_owned),
        );
    };
    let summary = detail.summary;
    let subscription = match summary.subscription_id {
        Some(id) => configs.subscription_by_id(id).await.ok().flatten(),
        None => None,
    };
    format_config_label(
        display_ref.unwrap_or(&summary.r#ref),
        summary.name.as_deref(),
        summary.subscription_id,
        subscription.as_ref(),
    )
}

fn format_config_label(
    reference: &str,
    name: Option<&str>,
    subscription_id: Option<SubscriptionId>,
    subscription: Option<&SubscriptionRecord>,
) -> ConfigLabel {
    let subscription_label = match subscription {
        Some(record) => record
            .name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&record.r#ref)
            .to_owned(),
        None => subscription_id.map_or_else(|| "-".to_string(), |id| id.to_string()),
    };
    let name = output::dash(name);
    let name = name.replace(char::is_control, " ");
    let subscription_label = subscription_label.replace(char::is_control, " ");
    ConfigLabel {
        reference: reference.into(),
        name,
        subscription: subscription_label,
    }
}

pub fn format_inbound_endpoint(host: &str, port: u16) -> String {
    format_inbound_endpoint_with_resolver(host, port, &SystemLocalIpResolver)
}

fn format_inbound_endpoint_with_ip<F>(host: &str, port: u16, ip_lookup: F) -> String
where
    F: FnOnce() -> Option<IpAddr>,
{
    if host == "::" {
        return format_host_port("::1", port);
    }
    if host != "0.0.0.0" {
        return format_host_port(host, port);
    }

    // A wildcard bind is not a useful copy/paste address, so substitute the
    // reachable host IP directly into the endpoint when it can be resolved.
    ip_lookup()
        .map(|ip| format_host_port(&ip.to_string(), port))
        .unwrap_or_else(|| format!("{host}:{port}"))
}

pub fn format_inbound_endpoint_with_resolver(
    host: &str,
    port: u16,
    resolver: &dyn LocalIpResolver,
) -> String {
    format_inbound_endpoint_with_ip(host, port, || resolver.primary_ip())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::TestAppBuilder;

    #[tokio::test]
    async fn runtime_config_output_uses_catalog_names_and_keeps_json_ref() {
        let (context, _root) = TestAppBuilder::new("runtime-config-output")
            .build_with_root()
            .await;
        let node = xrat_config::parse_link(
            "vless://11111111-1111-1111-1111-111111111111@192.0.2.1:443?security=none&type=tcp#Paris",
        )
        .unwrap()
        .unwrap();
        context
            .db
            .import_nodes(
                &xrat_db::ImportSource {
                    kind: xrat_db::SourceKind::Url,
                    value: "https://example.com/nodes".into(),
                    name: Some("Work VPN".into()),
                },
                &[node],
            )
            .await
            .unwrap();
        let configs = context.services().configs;
        let record = context
            .db
            .list_configs(&Default::default())
            .await
            .unwrap()
            .remove(0);
        let label = config_label(&configs, Some(record.id), false)
            .await
            .unwrap()
            .unwrap();
        let by_ref = config_label_by_ref(&configs, &record.r#ref).await;
        assert_eq!(by_ref, label);
        assert_eq!(
            output::format_kv(
                None,
                &label.rows(["active config", "subscription", "config ref"]),
                false
            ),
            format!(
                "active config  Paris\nsubscription   Work VPN\nconfig ref     {}",
                record.r#ref
            )
        );
        assert_eq!(
            config_label(&configs, Some(record.id), true).await.unwrap(),
            Some(ConfigLabel::reference_only(record.r#ref))
        );
        assert_eq!(config_label(&configs, None, false).await.unwrap(), None);
        assert_eq!(
            config_label_by_id(&configs, ConfigId(999), None).await,
            ConfigLabel::reference_only("999")
        );
    }

    #[test]
    fn config_label_handles_missing_names_and_subscription() {
        assert_eq!(
            format_config_label("abc123", None, None, None),
            ConfigLabel::reference_only("abc123")
        );
        let subscription = SubscriptionRecord {
            id: SubscriptionId(4),
            r#ref: "feed123".into(),
            source_kind: "url".into(),
            source_url: Some("https://example.com/private-feed".into()),
            name: None,
            headers: Default::default(),
            created_at: String::new(),
            updated_at: String::new(),
            config_count: 1,
        };
        assert_eq!(
            format_config_label(
                "abc123",
                Some("Paris"),
                Some(subscription.id),
                Some(&subscription)
            ),
            ConfigLabel {
                reference: "abc123".into(),
                name: "Paris".into(),
                subscription: "feed123".into()
            }
        );
    }

    #[test]
    fn formats_ipv6_literal_and_wildcard_without_ipv4_resolver_substitution() {
        assert_eq!(
            format_inbound_endpoint_with_ip("::", 1080, || panic!(
                "must not substitute an IPv4 resolver address"
            )),
            "[::1]:1080"
        );
        assert_eq!(
            format_inbound_endpoint_with_ip("2001:db8::1", 1080, || None),
            "[2001:db8::1]:1080"
        );
    }

    #[test]
    fn substitutes_host_ip_for_wildcard_bind() {
        let endpoint = format_inbound_endpoint_with_ip("0.0.0.0", 1080, || {
            Some("192.0.2.10".parse().expect("test ip should parse"))
        });

        assert_eq!(endpoint, "192.0.2.10:1080");
    }

    #[test]
    fn leaves_specific_bind_unchanged() {
        let endpoint = format_inbound_endpoint_with_ip("127.0.0.1", 1080, || {
            Some("192.0.2.10".parse().expect("test ip should parse"))
        });

        assert_eq!(endpoint, "127.0.0.1:1080");
    }

    #[test]
    fn leaves_wildcard_unchanged_when_host_ip_is_unknown() {
        let endpoint = format_inbound_endpoint_with_ip("0.0.0.0", 1080, || None);

        assert_eq!(endpoint, "0.0.0.0:1080");
    }
}
