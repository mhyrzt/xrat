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

Restart a running daemon to load changes. Reconnecting through the same
daemon keeps its original settings. Reconnect standalone sessions after saving.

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

## Settings in the terminal and browser

In the TUI press `,` and search for `routing.profiles` with `/`. In the Web UI
sign in as an administrator and open **Settings → Routing**. Machine-client
mode reserves runtime policy for the service owner.

- Paste a Happ link or JSON into **Import Happ link or JSON** and save.
  This field accepts data only. It never opens a path on the server.
  Use a unique name. An `onadd` link also selects the imported profile.
- Select a saved name under **Active profile** or choose **Inline rules**.
  In the terminal, cycle choices with `[` and `]` and save with Ctrl+S.
- Search for the profile name to inspect its direct, block and proxy lists,
  change their order, and choose the default using **Global proxy**.
  Inline changes stay saved while a profile overrides them.
- To duplicate a saved policy, enter a unique name under **Clone**. Use
  **Copy Happ link** (Enter on the export row in the TUI) to share saved rules.
  Save edits before cloning or copying.
- Switch away from a profile before deleting it. Type its exact name in
  **Delete by exact name** and save to confirm.

## Validation and running state

When you select a different profile, change the effective named policy or
return to inline rules, XRAT runs the configured engine's native check on
a temporary routing configuration with a local placeholder endpoint. Keep
the selected engine installed and its required data files available.
A failed check leaves the previous file and running session untouched.
This check does not connect to a proxy or test remote rule-set downloads.
The normal connection flow also checks the complete runtime configuration
before replacing a session.

`xrat routing list` (table), daemon `xrat status` and the settings screen
distinguish the saved policy from the one recorded at managed startup.
The saved rule summary shows the group order, counts and fallback. In
`xrat status --json`, `routing.saved` and `routing.running` have a `kind`
and a `name` for named profiles. `routing.restart_required` is null when
there is no comparable session snapshot.

Changes under the same name can also require a restart. A missing or
mismatched session record shows **unknown**. A complete raw Xray configuration
uses its own routes. Restart the daemon to apply saved changes.
To revert a selection, reselect the previous profile or clear it.

## Related

- [`parse`](parse.md) — inspect a `happ://` routing link without modifying `config.toml`
- [`import`](import.md) — auto-detects `happ://` links and delegates to routing import
- [Config File](../05-reference/config-file.md#routing) — `[routing]` and `[[routing.profiles]]` TOML schema
