# routing

Manage named routing profiles in `config.toml`, import Happ-compatible
`happ://routing/` deeplinks, and switch `[routing].active_profile`.

```bash
xrat routing <subcommand>
```

## Subcommands

| Subcommand | Description                                                       |
| ---------- | ----------------------------------------------------------------- |
| `list`     | List routing profiles configured in `config.toml`                 |
| `import`   | Import a profile from a `happ://` link, JSON file, or raw JSON    |
| `use`      | Set `[routing].active_profile` in `config.toml`                   |
| `clear`    | Unset `[routing].active_profile` and restore inline `[routing]`   |
| `show`     | Show full rules for a profile (defaults to `[routing].active_profile`) |
| `delete`   | Delete a profile from `[[routing.profiles]]` (`--force` if active) |
| `export`   | Encode a profile as a `happ://routing/(add\|onadd)/` deeplink     |

## `routing import`

```bash
xrat routing import <input> [--name <name>] [--use] [--replace] [--format table|tsv|json]
```

Accepts `happ://routing/add/<base64>`, `happ://routing/onadd/<base64>`, a file
containing a deeplink or JSON payload, raw JSON, or raw base64 JSON. Imports are limited to 4 MiB.

- Profiles are stored as `[[routing.profiles]]` entries in `config.toml` and
  leave inline routing unchanged. If a name already exists, choose another
  `--name` or pass `--replace`. Replacing the active profile changes the saved
  policy even without `--use`. Generic `xrat import` never replaces a profile.
- XRAT accepts Name, GlobalProxy, RouteOrder, DomainStrategy and the Direct,
  Block and Proxy Sites/Ip fields. Unknown fields fail import. Numeric
  GlobalProxy values must be 0 or 1.
- Links using `happ://routing/onadd/` or `--use` set `[routing].active_profile`
  to the imported profile's name immediately.

## `routing use` & `routing clear`

```bash
xrat routing use <name>
xrat routing clear
```

- `use` validates `config.toml` and sets `[routing].active_profile = "<name>"`.
- `clear` removes `[routing].active_profile` so managed runtimes and PAC return
  to inline `[routing]` rules without deleting saved profiles.

Reconnect or restart the daemon if a session is already running to apply the
updated rules.

## `routing export`

```bash
xrat routing export [name] [--on-add]
```

Exports the specified profile (or the active profile if omitted) as a
`happ://routing/add/<base64>` link (`happ://routing/onadd/<base64>` with
`--on-add`).

## Routing behavior

`route_order` orders groups. Omitted groups follow in direct, block, proxy
order. `global_proxy = false` sends unmatched traffic directly. Use
`xrat parse --json` to preview a link before importing it.

PAC keeps its local and private network bypass. For other destinations it
uses the configured group order and default. When rules require engine features
such as GeoIP, Geosite, regular expressions or IPv6 networks, PAC sends
non-local traffic to the running proxy for the full routing decision. Without
a running proxy, PAC falls back to direct access.

Use the CLI to manage profiles. The settings editor can change the active name.
There is no dedicated Web profile manager.

## Related

- [`parse`](parse.md) — inspect a `happ://` routing link without modifying `config.toml`
- [`import`](import.md) — auto-detects `happ://` links and delegates to routing import
- [Config File](../05-reference/config-file.md#routing) — `[routing]` and `[[routing.profiles]]` TOML schema
