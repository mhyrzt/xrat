# Linux IPv4 gateway

This guide describes the development implementation of XRAT gateway mode.
Managed Xray and sing-box passed TCP, UDP and DNS tests through an isolated
x86-64 Linux guest. The fixture also passed in disposable namespaces on an
x86-64 Linux host at commit `9fd9e37a` with Xray 26.9.30 and sing-box 1.13.19.
After the gateway modules were split, the managed-engine fixture passed again
in disposable x86-64 Linux namespaces with Xray 26.7.11 and sing-box 1.13.21.
Raspberry Pi deployment still needs native ARM64 packet
and reboot acceptance with the selected engine. See the
[acceptance matrix](../06-architecture/gateway.md#verification-and-traceability-matrix).

## Linux host setup

Use a Linux host connected to the client network and give it a stable IPv4
address. The gateway and upstream router can share one network interface.
Keep the existing router in charge of DHCP. If clients connect over Wi-Fi,
the access point must allow them to reach the gateway. Keep console access
while preparing the network and validate the path with one client first.

A Raspberry Pi Zero 2 W running 64-bit Raspberry Pi OS is one possible host.
Its Wi-Fi interface may be named `wlan0`; use the actual LAN interface name
on your system.

Install XRAT and the selected native Xray or sing-box core. Confirm that Linux
provides `/dev/net/tun`, `ip` from iproute2 and `nft` from nftables. Run
installation and the managed runtime owner with access to the same XRAT
configuration and runtime directory. Both need permission to inspect and
manage the Linux network. Engine file capabilities alone do not grant these
permissions to the runtime owner.

Keep IPv4 forwarding disabled globally, for new interfaces, and on the LAN at
boot. XRAT enables forwarding on the LAN and capture interfaces only after
installing the guard. Disable IPv4 redirects both globally and on the LAN.
Check per-interface forwarding and redirect settings after boot, including any
settings applied by a network manager. Keep nftables flowtable offload disabled.
An external firewall manager that flushes the XRAT table can interrupt
protection. Check the diagnostic output after any such changes.

For a gateway host at `192.168.1.2` on a `192.168.1.0/24` LAN, use
settings like these. Replace `eth0` with the host’s LAN interface:

```toml
[gateway]
interface = "eth0"
lan_subnet = "192.168.1.0/24"

[runtime]
engine = "sing-box"

[runtime.tun]
enabled = true
auto_route = false
```

Use `engine = "xray"` with a generated Xray node. Keep an enabled local
readiness listener, such as SOCKS, with its existing loopback bind. Gateway
mode needs all-traffic TUN mode, the host kill switch disabled, and FakeIP
disabled. Complete raw Xray profiles are rejected in gateway mode because XRAT
cannot guarantee their routing policy. Test the engine version on the
deployment host. The architecture matrix lists the acceptance pins.

```bash
xrat gateway doctor
xrat gateway install --dry-run
xrat gateway install
xrat gateway status --json
xrat connect <config-id>
xrat gateway status
```

Installation creates the closed forwarding guard. A successful connection adds
capture routing and opens the path to the owned TUN. Configure the test client's
**IPv4** default gateway to point to the gateway host. Leave other clients on
their usual gateway until the test client passes the checks below.

Clients reach other devices within their own subnet directly. Additional
`local_subnets` exceptions require an exact IPv4 subnet directly attached to the
selected gateway LAN interface. XRAT scopes the exception to that interface
and subnet. A broad private address range does not qualify merely because its
addresses are private.

## DNS and IPv6

UDP and TCP traffic to an off-LAN IPv4 DNS resolver follows the proxy route.
Choose an IPv4 resolver reachable through the selected proxy. Verify both
transports from the client. The XRAT DNS listener serves the gateway host over loopback. The runtime resolves the proxy endpoint using the host's
bootstrap path. If the proxy or resolver is unavailable, off-LAN queries can
fail or time out. The gateway does not fall back to a direct upstream resolver
for those forwarded packets. Check the DNS and IPv6 boundary entries in
`xrat gateway status` before relying on the client setup.

A resolver on the client's own LAN can receive queries directly. A configured
local-subnet exception can also send queries to that subnet without the proxy.
A client can use another network interface, DNS path, or independent IPv6
default route. Gateway mode controls IPv4 forwarding that reaches the gateway
host. It does not configure client IPv6 or enforce DNS for traffic that never
arrives.

## Verify, disconnect, and remove

Check that the client can reach the gateway host and router. Test TCP and UDP
to a known off-LAN endpoint and check the observed source at that endpoint. Run DNS
lookups over UDP and TCP. While testing, capture traffic at the physical
upstream and distinguish the proxy connection from any direct client traffic.
After `xrat disconnect`, off-LAN client traffic should stop while access to the
gateway host remains available. Repeat during a proxy crash, replacement and reboot
before relying on the setup.

On a development Linux host with network namespaces and an accessible
`/dev/net/tun`, run the managed-engine acceptance test from the source checkout:

```bash
just runtime-gateway /path/to/xrat /path/to/xray /path/to/sing-box /path/to/receipts
```

The test records controlled SOCKS and origin observations for TCP, UDP, and DNS.
For native acceptance, run it on the Raspberry Pi with ARM64 builds of XRAT
and both engines. Save the XRAT commit, kernel version, engine versions, and
receipt directory with the results.

For each engine, run a separate reboot check on a dedicated gateway with
console access and one test client:

1. Install and connect the gateway, then confirm proxied TCP, UDP, and DNS from
   the client. Start an upstream capture on a separate machine so it can
   continue through the gateway host's reboot.
2. Keep client probes running and reboot the gateway host. Record
   `/proc/sys/kernel/random/boot_id` before and after to establish that the
   kernel restarted. Check the upstream capture for any direct client traffic
   during shutdown, startup, and recovery.
3. Check gateway status and daemon logs. Confirm the closed guard is present
   before enabling capture. If daemon startup restores the connection
   automatically, use the daemon logs and upstream capture to check that
   ordering. Verify proxied client traffic after recovery.
4. Disconnect and verify that off-LAN client traffic stops. Return the test
   client to its original gateway, then remove the XRAT installation and
   record the final status.

A status such as `closed_guard_observed` or `active_guard_observed` reports
kernel rule read-back. Use client packet tests to verify forwarding separately. If the status is degraded or unknown,
inspect `xrat gateway doctor` and the daemon logs.

Move clients back to the router before removing XRAT gateway mode. Disconnect
the managed session and preview removal before applying it:

```bash
xrat disconnect
xrat gateway remove --dry-run
xrat gateway remove
```

Removal requires the session to be inactive and forwarding disabled. If a rule
or route has changed externally, keep the ownership files and use the
diagnostics to identify the conflict. Avoid flushing unrelated firewall tables
or deleting ownership files during recovery.
