use super::{Check, check};

pub(super) fn inspect_ipv6_boundary(interface: Option<&str>) -> Check {
    let observations = [Some("all"), interface]
        .into_iter()
        .flatten()
        .map(|device| {
            let path = format!("/proc/sys/net/ipv6/conf/{device}/forwarding");
            match std::fs::read_to_string(path) {
                Ok(value) => format!("{device}={}", value.trim()),
                Err(_) => format!("{device}=unknown"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    check(
        "ipv6_boundary",
        "incomplete",
        format!(
            "IPv6 forwarding ({observations}) is outside gateway protection. Independent client IPv6 routes cannot be verified on the gateway."
        ),
    )
}
