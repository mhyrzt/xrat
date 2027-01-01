## Xray 26.9.30+ compatibility

XRAT now parses the installed Xray version and uses the modern configuration
schema for versions at or above 26.7.28 instead of matching a single version
banner. Hysteria2-compatible Xray releases and older 26.3.x cores continue to
use their respective schemas.

Modern Xray removed `allowInsecure` from TLS settings. XRAT now accepts and
ignores legacy `allowInsecure`, `insecure`, and `skip-cert-verify` flags when
targeting modern Xray, while stable 26.3.27 still receives the field. This
removes the `allowInsecure has been removed` startup failures from configs
generated for Xray 26.9.30 and newer.

## Escaped and mislabeled share links

Subscriptions frequently contain HTML-escaped `&amp;`, JSON-escaped `\u0026`, or
double-encoded query separators. XRAT normalizes these before parsing so
previously collapsed extension values such as `encryption=none\u0026flow=...`
now parse and generate complete REALITY and VLESS configs.

Existing SQLite and PostgreSQL rows with escaped links are repaired
automatically during schema backfill, including their normalized columns,
extensions, raw links, and dedup keys. Mislabeled `ss://` links that contain a
UUID userinfo and VLESS query parameters are recovered as VLESS configs.

No manual database migration is required.

## Broader share-link compatibility

- VLESS links without TLS or VLESS encryption are rejected before launching Xray
  for public server addresses, with a clear configuration error instead of an
  unexpected process exit. Xray 26.9.30+ prohibits them.
- Legacy VLESS flows such as `xtls-rprx-direct-udp443` are rejected explicitly.
- Known vendor and metadata parameters (`packetEncoding`, `eh`, `dialMode`,
  `quicSecurity`, `fragment`, and similar fields) no longer block config
  generation.
- Empty, `none`, and legacy `tcp` header types are accepted as neutral for raw
  TCP, WebSocket, and XHTTP transports.
- WebSocket header maps, percent-encoded REALITY `spx`, XHTTP mode conflicts,
  integral XHTTP numeric values, and malformed optional JSON extensions are
  handled without discarding usable configs.
- Hysteria2 links using `obfs` remain unsupported by the Xray generator; use the
  sing-box engine for those configs.

[Config generation guide](https://github.com/mhyrzt/xrat/blob/v0.37.1/docs/src/06-architecture/config-generation.md)
· [Full changelog](https://github.com/mhyrzt/xrat/compare/v0.37.0...v0.37.1)
