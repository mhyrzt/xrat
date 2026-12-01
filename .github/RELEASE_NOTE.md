## xrat v0.36.0

This release introduces Linux IPv4 gateway mode, allowing selected LAN clients
to use a managed Xray or sing-box connection.

### Linux IPv4 gateway

- Inspect prerequisites with `xrat gateway doctor` and preview installation with
  `xrat gateway install --dry-run`.
- Install a forwarding guard, connect a managed proxy, inspect observed gateway
  protection, and remove XRAT-owned resources with the gateway commands.
- Configure the LAN interface, subnet, and local exceptions in the config file,
  TUI settings, or Web settings. Reinstall an existing gateway to apply changes.
- Read the [gateway setup guide](https://mhyrzt.github.io/xrat/03-features/linux-gateway.html)
  for client setup, DNS, diagnostics, recovery, and removal.

### Fixes and maintenance

- Update ZIP, Hickory DNS, rustls, and QUIC dependencies.
- Harden Windows security descriptor and route table handling.
- Improve Gateway DNS and IPv6 boundary diagnostics.

### Upgrade notes

- No database migrations are required.
- Gateway mode is Linux IPv4 only. Client IPv6 routes and local DNS paths can
  bypass the gateway. Xray and sing-box packet tests passed in isolated x86-64
  Linux namespaces. Native ARM64 and reboot acceptance remain pending.
- Windows support remains experimental.

**Full Changelog**: https://github.com/mhyrzt/xrat/compare/v0.35.1...v0.36.0
