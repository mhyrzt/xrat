use super::*;

#[cfg(target_os = "linux")]
pub(in crate::app::services::gateway) fn inspect_removable_guard(
    intent: &InstallIntent,
) -> io::Result<Option<u64>> {
    if !matches_lan(intent)? {
        return Err(io::Error::other("gateway LAN interface identity changed"));
    }
    if !guard_exists()? {
        return Ok(None);
    }
    let objects = read_objects(
        xrat_support::process::Command::new("nft")
            .args(["-j", "-n", "-a", "list", "table", "ip", TABLE])
            .output()?,
    )?;
    if !matches_closed(&objects, intent) {
        return Err(io::Error::other(
            "gateway guard differs from the expected owned shape",
        ));
    }
    let handle = objects[0]["table"]["handle"]
        .as_u64()
        .ok_or_else(|| io::Error::other("gateway table handle is missing"))?;
    Ok(Some(handle))
}

#[cfg(target_os = "linux")]
pub(in crate::app::services::gateway) fn guard_exists() -> io::Result<bool> {
    let tables = read_objects(
        xrat_support::process::Command::new("nft")
            .args(["-j", "-n", "list", "tables", "ip"])
            .output()?,
    )?;
    Ok(tables.iter().any(|object| object["table"]["name"] == TABLE))
}

#[cfg(target_os = "linux")]
pub(in crate::app::services::gateway) fn remove_closed(intent: &InstallIntent) -> io::Result<()> {
    let Some(handle) = inspect_removable_guard(intent)? else {
        return Ok(());
    };
    xrat_support::net::firewall::nftables::apply_transaction(&format!(
        "delete table ip handle {handle}\n"
    ))
}

pub(in crate::app::services::gateway) fn matches_lan(intent: &InstallIntent) -> io::Result<bool> {
    let matching_index = SystemTunInterfaceOps
        .inspect_interface(&intent.lan_interface)?
        .is_some_and(|interface| interface.ifindex == intent.lan_ifindex && !interface.is_tun);
    if !matching_index {
        return Ok(false);
    }
    let addresses = if_addrs::get_if_addrs()?;
    let addresses = addresses
        .iter()
        .filter(|interface| interface.name == intent.lan_interface)
        .filter_map(|interface| match &interface.addr {
            if_addrs::IfAddr::V4(address) => Some(address),
            _ => None,
        })
        .collect::<Vec<_>>();
    Ok(addresses.iter().any(|address| {
        let network = std::net::Ipv4Addr::from(u32::from(address.ip) & u32::from(address.netmask));
        address.ip == intent.lan_address
            && intent.lan_subnet == format!("{network}/{}", address.prefixlen)
    }) && intent.local_subnets.iter().all(|subnet| {
        addresses.iter().any(|address| {
            let network =
                std::net::Ipv4Addr::from(u32::from(address.ip) & u32::from(address.netmask));
            *subnet == format!("{network}/{}", address.prefixlen)
        })
    }))
}

pub(in crate::app::services::gateway) fn read_objects(
    output: std::process::Output,
) -> io::Result<Vec<Value>> {
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "nftables inspection failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    #[derive(serde::Deserialize)]
    struct Ruleset {
        nftables: Vec<Value>,
    }

    let ruleset: Ruleset = serde_json::from_slice(&output.stdout)?;
    Ok(ruleset
        .nftables
        .into_iter()
        .filter(|object| object.get("metainfo").is_none())
        .collect())
}
