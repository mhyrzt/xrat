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
xrat routing import <input> [--name <name>] [--use] [--format table|tsv|json]
```

Accepts `happ://routing/add/<base64>`, `happ://routing/onadd/<base64>`, a file
containing a deeplink or JSON payload, raw JSON, or raw base64 JSON.

- Profiles are stored as `[[routing.profiles]]` entries in `config.toml` and
  upserted by `name` without overwriting inline `[routing.{direct,block,proxy}]`.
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

## Related

- [`parse`](parse.md) — inspect a `happ://` routing link without modifying `config.toml`
- [`import`](import.md) — auto-detects `happ://` links and delegates to routing import
- [Config File](../05-reference/config-file.md#routing) — `[routing]` and `[[routing.profiles]]` TOML schema
