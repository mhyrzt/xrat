use super::*;

/// Install and verify the baseline that blocks forwarded LAN traffic.
#[cfg(target_os = "linux")]
pub(in crate::app::services::gateway) fn install_closed(
    intent: &InstallIntent,
) -> std::io::Result<()> {
    let index = NonZeroU32::new(intent.lan_ifindex).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid LAN index")
    })?;
    for subnet in std::iter::once(&intent.lan_subnet).chain(&intent.local_subnets) {
        super::super::validate_subnet(subnet).map_err(io::Error::other)?;
    }
    xrat_support::net::firewall::nftables::apply_transaction(&closed_rules(intent, index))
}

pub(in crate::app::services::gateway) fn inspect_closed(
    intent: &InstallIntent,
) -> io::Result<bool> {
    if !matches_lan(intent)? {
        return Ok(false);
    }
    let output = xrat_support::process::Command::new("nft")
        .args(["-j", "-n", "list", "tables", "ip"])
        .output()?;
    let tables = read_objects(output)?;
    if !tables.iter().any(|object| object["table"]["name"] == TABLE) {
        return Ok(false);
    }
    let output = xrat_support::process::Command::new("nft")
        .args(["-j", "-n", "list", "table", "ip", TABLE])
        .output()?;
    Ok(matches_closed(&read_objects(output)?, intent))
}

#[cfg(target_os = "linux")]
pub(in crate::app::services::gateway) fn verify_no_flow_offload() -> io::Result<()> {
    let output = xrat_support::process::Command::new("nft")
        .args(["-j", "list", "ruleset"])
        .output()?;
    if read_objects(output)?
        .iter()
        .any(|object| object.get("flowtable").is_some())
    {
        return Err(io::Error::other(
            "nftables flowtable offload can bypass the gateway forwarding chain",
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn closed_rules(intent: &InstallIntent, lan_ifindex: NonZeroU32) -> String {
    let mut rules = String::new();
    writeln!(
        rules,
        "create table ip {TABLE} {{ comment \"xrat gateway {}\"; }}",
        intent.installation_id
    )
    .unwrap();
    writeln!(
        rules,
        "add chain ip {TABLE} forward {{ type filter hook forward priority -10; policy accept; }}"
    )
    .unwrap();
    for subnet in &intent.local_subnets {
        writeln!(
            rules,
            "add rule ip {TABLE} forward meta iif {lan_ifindex} meta oif {lan_ifindex} ip saddr {} ip daddr {subnet} counter accept",
            intent.lan_subnet
        )
        .unwrap();
        writeln!(
            rules,
            "add rule ip {TABLE} forward meta iif {lan_ifindex} meta oif {lan_ifindex} ip saddr {subnet} ip daddr {} ct state established,related counter accept",
            intent.lan_subnet
        )
        .unwrap();
    }
    writeln!(
        rules,
        "add rule ip {TABLE} forward meta iif {lan_ifindex} counter drop"
    )
    .unwrap();
    rules
}
