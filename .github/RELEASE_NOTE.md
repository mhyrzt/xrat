Thank you @f02xygen for contributing Happ-compatible routing profiles and
deeplink support in [#323](https://github.com/mhyrzt/xrat/pull/323) and for
fixing how managed Xray inbounds apply sniffing settings in
[#322](https://github.com/mhyrzt/xrat/pull/322).

## Named routing profiles

Save different routing rules for home, work, or travel and switch between them
without rewriting your inline rules. Import a Happ routing link or JSON profile,
edit the rules in the terminal or Web UI, and export a profile as a Happ link.
In the TUI, press `,` and search for `routing.profiles`. Web administrators
can open **Settings → Routing**.

```bash
xrat routing import ./work.json --name Work
xrat routing use Work
xrat routing list
xrat routing clear
```

The last command restores inline routing and keeps your saved profiles.
Imports require `--replace` to overwrite an existing name. A Happ `onadd` link
selects the imported profile immediately.

Xray, V2Ray, sing-box, and PAC now follow the configured rule group order and
fallback. PAC keeps its local and private network bypass. For rules that require
engine support, PAC delegates to the running proxy and falls back to direct
access if no proxy is running.

## Applying changes

XRAT checks changes to the active routing policy with the selected engine
before saving. If validation fails, the previous file and running session stay
intact. Settings and `xrat routing list` show the saved and running policies.
Scripts can read `routing.saved`, `routing.running`, and `routing.restart_required`
from daemon `xrat status --json` output.

**Restart a running daemon after changing routing or sniffing settings.**
Reconnecting through the same daemon keeps its previous settings. For a
standalone session, reconnect to apply changes.

## Traffic sniffing

Managed Xray inbounds now honor `[runtime.sniffing]`. Managed sing-box sessions
inspect traffic after DNS interception and before routing, with or without TUN.
For sing-box payload inspection, use `route_only = true`, leave
`domains_excluded` empty, and select at least one of HTTP, TLS, or QUIC.
The terminal and Web settings explain these constraints before you save.

No database migration is required.

[Routing guide](https://github.com/mhyrzt/xrat/blob/v0.37.0/docs/src/02-cli/routing.md) ·
[Full changelog](https://github.com/mhyrzt/xrat/compare/v0.36.1...v0.37.0)
