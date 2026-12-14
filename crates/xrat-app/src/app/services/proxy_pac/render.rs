use super::model::{PacEndpoints, PacRules};

use xrat_engines::routing::RouteGroup;

pub fn render_pac(endpoints: &PacEndpoints, rules: &PacRules) -> String {
    let mut chain: Vec<String> = Vec::new();
    if let Some((host, port)) = &endpoints.socks {
        chain.push(format!(
            "SOCKS5 {}",
            xrat_support::net::format_host_port(pac_proxy_host(host), *port)
        ));
    }
    if let Some((host, port)) = &endpoints.http {
        chain.push(format!(
            "PROXY {}",
            xrat_support::net::format_host_port(pac_proxy_host(host), *port)
        ));
    }
    if chain.is_empty() {
        chain.push("DIRECT".to_string());
    }
    let proxy_chain = chain.join("; ");

    let mut pac = String::from(
        "function FindProxyForURL(url, host) {\n\
  host = host.toLowerCase();\n\
  var ip = dnsResolve(host);\n\
  if (\n\
    isPlainHostName(host) ||\n\
    shExpMatch(host, \"*.local\") ||\n\
    host == \"localhost\" ||\n\
    host == \"127.0.0.1\" ||\n\
    host == \"::1\" ||\n\
    (ip && (\n\
      isInNet(ip, \"10.0.0.0\", \"255.0.0.0\") ||\n\
      isInNet(ip, \"172.16.0.0\", \"255.240.0.0\") ||\n\
      isInNet(ip, \"192.168.0.0\", \"255.255.0.0\")\n\
    ))\n\
  ) {\n\
    return \"DIRECT\";\n\
  }\n",
    );

    // A partial PAC translation could bypass a higher-priority engine rule.
    if !rules.delegate_to_engine {
        for group in rules.order.groups() {
            let (domains, cidrs, action) = match group {
                RouteGroup::Direct => (&rules.direct_domains, &rules.direct_cidrs, "DIRECT"),
                RouteGroup::Block => (
                    &rules.block_domains,
                    &rules.block_cidrs,
                    "PROXY 127.0.0.1:9",
                ),
                RouteGroup::Proxy => (
                    &rules.proxy_domains,
                    &rules.proxy_cidrs,
                    proxy_chain.as_str(),
                ),
            };
            append_rule_block(&mut pac, domains, cidrs, action);
        }
    }
    let fallback = if rules.default_direct && !rules.delegate_to_engine {
        "DIRECT"
    } else {
        &proxy_chain
    };
    pac.push_str(&format!("  return \"{}\";\n}}\n", escape_js(fallback)));
    pac
}

fn append_rule_block(pac: &mut String, domains: &[String], cidrs: &[String], action: &str) {
    let mut conditions = Vec::new();
    for domain in domains {
        if let Some(condition) = domain_condition(domain) {
            conditions.push(condition);
        }
    }
    for cidr in cidrs {
        if let Some(condition) = cidr_condition(cidr) {
            conditions.push(condition);
        }
    }
    if conditions.is_empty() {
        return;
    }

    pac.push_str("  if (\n");
    for (index, condition) in conditions.iter().enumerate() {
        let suffix = if index + 1 == conditions.len() {
            "\n"
        } else {
            " ||\n"
        };
        pac.push_str(&format!("    {condition}{suffix}"));
    }
    pac.push_str("  ) {\n");
    pac.push_str(&format!("    return \"{}\";\n", escape_js(action)));
    pac.push_str("  }\n");
}

pub(super) fn domain_condition(domain: &str) -> Option<String> {
    let domain = domain.trim();
    if domain.is_empty() || domain.starts_with("geosite:") || domain.starts_with("regexp:") {
        return None;
    }
    if let Some(keyword) = domain.strip_prefix("keyword:") {
        return Some(format!("host.indexOf(\"{}\") >= 0", escape_js(keyword)));
    }
    if domain.contains(':') && !domain.starts_with("full:") && !domain.starts_with("domain:") {
        return None;
    }
    if let Some(domain) = domain.strip_prefix("full:") {
        let domain = domain.trim_start_matches('.');
        if domain.is_empty() {
            return None;
        }
        return Some(format!("host == \"{}\"", escape_js(domain)));
    }
    let domain = domain.strip_prefix("domain:").unwrap_or(domain);
    let domain = domain.trim_start_matches('.');
    if domain.is_empty() {
        return None;
    }

    if domain.contains('*') || domain.contains('?') {
        return Some(format!("shExpMatch(host, \"{}\")", escape_js(domain)));
    }
    Some(format!(
        "(host == \"{}\" || shExpMatch(host, \"*.{}\"))",
        escape_js(domain),
        escape_js(domain)
    ))
}

pub(super) fn cidr_condition(cidr: &str) -> Option<String> {
    let (ip, prefix) = cidr.trim().split_once('/').unwrap_or((cidr.trim(), "32"));
    let ip: std::net::Ipv4Addr = ip.parse().ok()?;
    let prefix: u32 = prefix.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    let network = u32::from(ip) & mask;
    Some(format!(
        "ip && isInNet(ip, \"{}\", \"{}\")",
        std::net::Ipv4Addr::from(network),
        std::net::Ipv4Addr::from(mask)
    ))
}

fn pac_proxy_host(host: &str) -> &str {
    match host {
        "" | "0.0.0.0" => "127.0.0.1",
        "::" => "::1",
        _ => host,
    }
}

fn escape_js(value: &str) -> String {
    let quoted = serde_json::to_string(value).expect("strings serialize to JSON");
    quoted[1..quoted.len() - 1].to_owned()
}

#[cfg(test)]
mod tests;
