<p align="center">
  <img src="docs/src/media/icons/xrat-icon-1024x1024.png" alt="xrat" width="256">
</p>

<h1 align="center">XRAT - Xray-core and sing-box Proxy Manager</h1>

<p align="center">
  <em>A Rust CLI and TUI proxy configuration manager for <a href="https://github.com/xtls/xray-core">XTLS/Xray-core</a>, <a href="https://github.com/v2fly/v2ray-core">V2Ray-core</a>, and <a href="https://github.com/sagernet/sing-box">SagerNet/sing-box</a></em>
</p>

<p align="center">
  <img alt="Status" src="https://img.shields.io/badge/status-under%20development-orange">
  <img alt="Rust" src="https://img.shields.io/badge/rust-stable-blue">
  <img alt="License" src="https://img.shields.io/badge/license-MIT-green">
  <a href="https://mhyrzt.github.io/xrat"><img src="https://img.shields.io/badge/docs-mhyrzt.github.io%2Fxrat-blue" alt="Documentation"></a>
  <a href="https://crates.io/crates/xrat"><img src="https://img.shields.io/crates/v/xrat" alt="crates.io"></a>
</p>

Import your subscriptions, find a working proxy, and keep it running from the
terminal. XRAT brings testing, connection management, and troubleshooting into
one Rust CLI, TUI, and Web UI, with saved results you can return to later.

- **Choose with measurements.** Test a whole subscription concurrently, sort by
  real HTTP latency through each proxy, and see which configs failed and why.
- **Keep a local proxy running.** Connect once, let the daemon supervise the
  process, and optionally rotate on a schedule or after health failures.
- **Use it where you work.** Browse the TUI, proxy a shell session, configure
  desktop proxy settings, or export results for scripts.
- **Decode NapsternetV files.** Import `.npvt` / `.npvs` files or download
  them from links, including password-protected files, from the CLI and the
  Web UI Tools page.

<p align="center">
  <img src="docs/src/media/gif/tui.gif" alt="XRAT terminal UI showing proxy testing progress, config details, logs, and runtime status">
</p>

The TUI keeps configs, test progress, runtime status, and logs on one dashboard.
Search and filter nodes, connect with `Enter`, share a config as a QR code with
`y`, or edit settings with `,`. Run `xrat tui` (or `xratui` after setup).

For detailed setup, command references, and SDK documentation, visit
[mhyrzt.github.io/xrat](https://mhyrzt.github.io/xrat).

## Table of contents

- [Installation](#installation)
- [Quickstart](#quickstart)
- [Web UI](#web-ui)
- [CLI workflows](#cli-workflows)
- [System traffic with TUN](#system-traffic-with-tun)
- [Linux IPv4 gateway](#linux-ipv4-gateway)
- [A few more useful commands](#-a-few-more-useful-commands)
- [More to explore](#more-to-explore)
- [Rust SDK](#rust-sdk)
- [Acknowledgments](#acknowledgments)

## Installation

Install script (Linux/macOS):

```bash
curl -fsSL https://raw.githubusercontent.com/mhyrzt/xrat/master/install.sh | bash
```

Launch the TUI with `xratui` (or `xrat tui`).

The installer downloads `xrat`, then runs guided `xrat setup` to initialize
storage, install proxy cores, and configure the daemon, shell completions, man
pages, and the `xratui` shortcut. Desktop launcher integration is available on
Linux.

Or install with Cargo:

```bash
cargo binstall xrat   # prebuilt binary; requires cargo-binstall
# Or build from source:
cargo install xrat

xrat setup
```

Arch Linux (AUR):

```bash
yay -S xrat-bin       # prebuilt binary (recommended)
# Or build from source:
yay -S xrat

xrat setup
```

Launch the TUI with `xratui` (or `xrat tui`).

### Windows (experimental)

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/mhyrzt/xrat/master/install.ps1 -OutFile install.ps1
.\install.ps1
```

> [!WARNING]
>
> Windows support is experimental, targets x64 and ARM64, and requires a release
> with Windows assets. Native automated checks cover installation,
> daemon/service control, proxy engines, desktop proxy restoration, and
> upgrades. End-to-end TUN traffic, DNS, bypass and crash recovery, plus
> interactive UAC, desktop and reboot checks, remain unverified. Feel free to
> [open an issue](https://github.com/mhyrzt/xrat/issues) or
> [submit a pull request](https://github.com/mhyrzt/xrat/pulls) to report
> problems or help improve Windows support.

XRAT manages external proxy engines: Xray is the default, V2Ray is an
alternative, and sing-box supports all imported protocols. Setup can install
managed copies of the cores; they do not need to be installed beforehand.
Managed sing-box use requires a sing-box `>=1.13.0` binary; newer versions are
accepted, with a warning outside the planned conformance range
`>=1.13.0, <1.15.0`.

See the [installation guide](docs/src/01-getting-started/installation.md) for
manual downloads, Docker, and building from a checkout.

### Upgrade XRAT

Already installed? Update XRAT with:

```bash
xrat upgrade
```

### Install proxy cores

Setup can install these for you, or you can install managed copies individually:

```bash
xrat install xray
xrat install sing-box
xrat install v2ray
```

Choose the cores you need. Each command downloads the latest stable release from
its official repository and configures XRAT to use it. See
[core installation](docs/src/02-cli/install.md) for details.

## Quickstart

Import your subscription, test its configs, and pick one to connect:

```bash
xrat import 'https://your-provider.example/subscription'
xrat test
xrat connect a1b2
```

Replace the URL with yours and `a1b2` with a config ref from the test results.
You can also import a local file with `xrat import ./links.txt`. If the daemon
is not already running after setup, run `xrat daemon start` first.

Your local SOCKS proxy is now available on port `18200`. Use it from your
terminal with the [shell helper below](#use-your-proxy-in-the-terminal), or open
`xratui` to manage connections interactively.

```bash
xrat status       # check the connection
xrat disconnect   # stop it when finished
```

## Web UI

Manage the same XRAT instance from your browser. The dashboard brings together
runtime status, configuration health, live traffic, and latency history. Built
with **Dioxus** and adapted **Rust/UI** components; see the
[UI attribution](crates/xrat-web/THIRD_PARTY.md).

The HTTP server and Web UI are **disabled by default**. To enable them, generate
an administrator password hash with `xrat hash-password` (it reads the password
from standard input; use at least 12 characters). Add or update these sections
in `~/.config/xrat/config.toml`, replacing the placeholder with the generated
Argon2id hash, not the plain password:

```toml
[server]
enabled = true
host = "127.0.0.1"
port = 18203

[server.web]
enabled = true
admin_username = "admin"
admin_password_hash = 'PASTE_ARGON2ID_HASH_HERE'
transport = "local_http"
```

Start the daemon with `xrat daemon start`, or apply the configuration to an
already running daemon with `xrat daemon restart`. Open <http://127.0.0.1:18203>
and sign in with your configured username and password.

Alternatively, run `xrat webui` to start a foreground server and open the
browser when the daemon is not hosting it. Use `xrat webui --no-open` on a
headless host. See the [Web UI guide](docs/src/03-features/web-ui.md) for HTTPS,
environment-backed password hashes, and additional user accounts.

The Web UI **Tools** section includes an **NPVT/NPVS decrypter**. Upload a
`.npvt` / `.npvs` file, paste encoded content, or provide a downloadable HTTP(S)
link; XRAT downloads it when needed and decodes it without importing anything.
Decoded links and blocks are shown with a copy button. Password-protected files
can be opened with the optional password field, which is used only for that
request and is not stored. Use the normal **Import configurations** dialog when
you want to add NPVT/NPVS files, links, pasted content, or passwords to
Configs.

The Web UI can also be installed from your browser's **Install app** or **Add to
Home Screen** menu. Use HTTPS when accessing another host; HTTP works for
installation on localhost. The installed app still requires a running XRAT
server. Configurations, credentials, and API responses are never cached for
offline use.

![XRAT Web UI Overview in light mode, showing a connected runtime, configuration health, latency measurements, live throughput, and probe history](docs/src/media/screenshots/web-overview.webp)

<details>
<summary>Browse, filter, test, and share configurations</summary>

Filter across subscriptions, compare saved measurements, and connect or share
configs directly from the table. The active connection has a highlighted row.

![XRAT configuration table in dark mode, filtered to passing tests and sorted by real delay, with TCP and ICMP measurements and direct action buttons](docs/src/media/screenshots/web-configs.webp)

</details>

<details>
<summary>Configure XRAT from the browser</summary>

Search settings or browse by category, review changes, and save them together.
The toolbar and categories stay visible while the settings editor scrolls.

![XRAT Settings in dark mode, with searchable categories, runtime options, and compact reload and save controls](docs/src/media/screenshots/web-settings.webp)

</details>

Screenshots were captured from a local instance. Account and configuration
identifiers and addresses are anonymized; measurements are from the running
instance.

## CLI workflows

A few everyday workflows below. Sample output uses fictional names, refs, and
measurements; the columns shown depend on your settings and results.

### Bring your existing configs

Import a subscription from your provider:

```bash
xrat import 'https://your-provider.example/subscription'
```

```text
OK Imported 12 parsed nodes.
database         /home/user/.config/xrat/db.sqlite
config           /home/user/.config/xrat/config.toml
subscription     f00d1234abcd
removed configs  0
total configs    12
```

Have a file instead? Plain link lists, base64 subscriptions, NapsternetV
`.npvt` / `.npvs` files, and complete Xray JSON profiles are detected
automatically:

```bash
# Plain link lists and base64 subscriptions
xrat import ./links.txt
xrat import ./subscription.b64

# NapsternetV files (HTTP links are downloaded before decoding)
xrat import ./provider.npvs
xrat import ./provider.npvt --name "Provider"

# Password-protected NapsternetV file or downloadable link
xrat import https://provider.example/provider.npvs --password 'file-password'

# Complete Xray JSON profile
xrat import ./xray.json --name london-vpn
```

NPVT/NPVS inputs are decoded into standard links and then parsed into configs.
When the input is an HTTP(S) URL, XRAT downloads it first using the same safe
HTTP path as subscription imports, then detects and decodes the response.
Passwords are one-shot: they are not saved for future subscription refreshes,
and a password-protected URL must be re-imported with `--password` to decode it
again. Imported SSH links (`ssh://`) run through the host's native OpenSSH
client (`ssh`) rather than Xray, V2Ray, or sing-box; see the protocol notes
below.

Complete Xray profiles preserve the original JSON, including DNS, routing and
custom transport fields. They require Xray and a local SOCKS/HTTP inbound;
XRAT-managed TUN, kill switch, automatic rotation and node probes are
unsupported. SIP008 JSON subscriptions remain unsupported by import.

Subscription responses and local node files are parsed as proxy configs. HTTP(S)
proxy links inside them are not fetched as additional subscriptions.

For a local file containing subscription URLs, one per line, opt in explicitly:

```bash
xrat import ./subscriptions.txt --url-list --name 'Combined subscriptions'
```

Each listed URL is fetched once, and its response is parsed without following
embedded URLs. Blank lines and `#` comments are ignored. This mode requires a
local file and cannot be combined with `--header`. The combined file source is
not automatically refreshed; re-run the command to refresh it. If you previously
relied on automatic URL-list expansion, use `--url-list` for those files.

Add individual configs with `xrat add`, followed by a supported share link.
Examples for each type (replace the sample addresses and credentials with
yours):

```bash
# VLESS
xrat add 'vless://00000000-0000-0000-0000-000000000001@proxy.example:443?security=tls#VLESS'

# VMess
xrat add 'vmess://00000000-0000-0000-0000-000000000001@proxy.example:443?security=tls&encryption=auto#VMess'

# Trojan
xrat add 'trojan://password@proxy.example:443#Trojan'

# Shadowsocks
xrat add 'ss://YWVzLTI1Ni1nY206c2VjcmV0@proxy.example:8388#Shadowsocks'

# HTTP / HTTPS
xrat add 'http://user:password@proxy.example:8080#HTTP'
xrat add 'https://user:password@proxy.example:443#HTTPS'

# SOCKS5
xrat add 'socks5://user:password@proxy.example:1080#SOCKS5'

# Hysteria2
xrat add 'hy2://password@proxy.example:443#Hysteria2'

# SSH (uses the host's native OpenSSH client; SOCKS inbound only)
xrat add 'ssh://alice:p%40ssword@ssh.example:2222?remarks=SSH%20Node#payload'
```

Example output after adding one config:

```text
OK Added 1 config.
database       /home/user/.config/xrat/db.sqlite
config         /home/user/.config/xrat/config.toml
source         raw_text
total configs  13
```

Each command saves a config without creating a subscription.

The engine you choose for testing and connections determines which of these
configs can run:

| Protocol    | Xray-core | V2Ray-core | sing-box |
| ----------- | :-------: | :--------: | :------: |
| VLESS       |    ✅     |     ✅     |    ✅    |
| VMess       |    ✅     |     ✅     |    ✅    |
| Trojan      |    ✅     |     ✅     |    ✅    |
| Shadowsocks |    ✅     |     ✅     |    ✅    |
| HTTP/HTTPS  |    ✅     |     ✅     |    ✅    |
| SOCKS5      |    ✅     |     ✅     |    ✅    |
| Hysteria2   |    ✅     |     ❌     |    ✅    |
| SSH         |    ❌     |     ❌     |    ❌    |

✅ Managed runtime and test probe supported · ❌ Not supported. Individual links
may contain options an engine cannot represent; XRAT reports those before
launch. SSH configs are handled outside the proxy engines by the host's native
OpenSSH client (`ssh`) and expose only the local SOCKS inbound; TUN, kill switch,
HTTP/Shadowsocks inbounds, and route-policy preview are unavailable for SSH
profiles. See [protocol details](docs/src/05-reference/protocols.md) for limits.

XRAT deduplicates configs as it imports them. Once imported, they are available
in both `xrat list configs` and the TUI. See the
[import guide](docs/src/02-cli/import.md) for more formats and details.

### Browse what you imported

List your subscriptions and their last update time:

```bash
xrat list subscriptions
```

```text
REF       KIND  CONFIGS  NAME      SOURCE                                     UPDATED AT
f00d1234  url        12  My nodes  https://provider.example/subscription      2026-09-12 10:30:00
```

List individual configs, including saved test results and the active connection:

```bash
xrat list configs
```

Example rows with GeoIP data available:

```text
REF       SUB       STATUS          PROTO  ADDRESS         PORT  ICMP   TCP   REAL  COUNTRY  CITY         ASN              NAME
a1b2c3d4  f00d1234  enabled         vless  edge-a.example   443  32ms  38ms  182ms  DE       DE/Frankfurt AS64500 Example  Frankfurt
b2c3d4e5  f00d1234  enabled,active  vless  edge-b.example   443  24ms  29ms  146ms  NL       NL/Amsterdam AS64501 Example  Amsterdam
c3d4e5f6  f00d1234  enabled         vless  edge-c.example   443     -     -      -  FR       FR/Paris     AS64502 Example  Paris
```

Use the `REF` to test or connect to a node, and the `SUB` ref to update its
subscription. GeoIP describes the dial endpoint; it is not a verified exit
location.

### Find a working proxy

Test your stored configs in one go:

```bash
xrat test
```

```text
REF       STATUS  ICMP   REAL  PROTO   ADDRESS         PORT  NAME
a1b2c3d4  ✓ ok    24ms  142ms  vless   edge-a.example   443  Primary
b2c3d4e5  ✓ ok    48ms  218ms  trojan  edge-b.example   443  Backup
c3d4e5f6  ✗ fail     -      -  vmess   edge-c.example  8443  Old node

Failures:
  • tcp: connection refused
    c3d4e5f6
```

`REAL` is HTTP latency through the proxy. Results are saved, so you can come
back to them with `xrat list configs`. To check just one node, use
`xrat test a1b2`.

There is more when you need it: concurrent testing, sorting, continuous ping,
throughput measurements, and CSV/JSON exports. See the
[testing guide](docs/src/02-cli/test.md).

### 🔄 Refresh your subscriptions

Fetch changes from the subscriptions you have already imported:

```bash
xrat update
```

```text
INFO All subscriptions updated!
Subscription update
attempted         2
succeeded         2
failed            0
imported configs  36
removed configs   4
```

To update just one subscription, find its ref with `xrat list subscriptions`,
then run `xrat update f00d`. Run `xrat test` again to check the refreshed nodes.

### Switch to another proxy

Let XRAT test candidates and switch the running connection:

```bash
xrat rotate now
```

```text
  rotation candidate tests 12/12 [================================] 12/12
INFO Rotation candidate testing finished: 12/12.
INFO [test:test_run] Tested 12 config(s): 4 passed, 8 failed
OK Proxy rotation completed.
replaced     yes
old session  1042
new config   b2c3d4e5f607
new session  1043
new pid      28416
```

Want it to happen automatically? `xrat rotate enable` turns on scheduled
rotation using your settings. `xrat rotate disable` turns it off while keeping
the current connection running. See the
[rotation guide](docs/src/02-cli/rotate.md) for scheduling and health-based
switching.

### Use your proxy in the terminal

With a config connected, run:

```sh
xrat proxy shell enable
```

XRAT detects your shell, chooses an available local proxy, and prints how to
apply it. In **fish**:

```fish
xrat proxy shell enable | source
curl https://example.com
xrat proxy shell disable | source
```

In **Bash/Zsh**:

```bash
eval "$(xrat proxy shell enable)"
curl https://example.com
eval "$(xrat proxy shell disable)"
```

This works with proxy-aware tools launched from that terminal. For desktop apps,
`xrat proxy desktop enable` supports GNOME on Linux and network services on
macOS. See [proxy integration](docs/src/02-cli/proxy.md) for details.

### See what happened

Connection dropped or rotation picked another node? Check the combined app,
daemon, and proxy-engine logs:

```bash
xrat logs
```

The same logs are visible in the TUI alongside your runtime status. The
[logs guide](docs/src/02-cli/logs.md) covers live following and filtering.

## 🧰 A few more useful commands

| Command                   | What it does                                |
| ------------------------- | ------------------------------------------- |
| `xrat list configs`       | Browse saved nodes and their latest results |
| `xrat list subscriptions` | Find your imported subscriptions            |
| `xrat show config a1b2`   | Inspect a node's details                    |
| `xrat disable a1b2`       | Keep a node but leave it out of rotation    |
| `xrat enable a1b2`        | Make it eligible again                      |
| `xrat daemon status`      | Check the background daemon                 |
| `xrat upgrade`            | Update XRAT itself                          |

Use refs from your own lists in place of the examples. For the full command set,
see the [CLI reference](docs/src/02-cli/README.md).

## System traffic with TUN

`xrat tun enable` applies TUN to the current connected config.
`xrat tun disable` keeps that config connected in local proxy mode. In the TUI,
`U` does the same live toggle; `,` opens the TUN settings. Both paths check the
engine and privileges before replacing the session and restore the previous mode
if startup fails. When disconnected, the choice is saved for the next
connection.

TUN is opt-in: it captures system traffic for applications that do not use a
local SOCKS or HTTP proxy. The following Linux workflow uses sing-box; keep the
default local SOCKS listener enabled for readiness checks.

Install the managed engine:

```bash
xrat install sing-box
```

Edit the existing sections in `~/.config/xrat/config.toml` (or your custom
configuration file):

```toml
[runtime]
engine = "sing-box"

[runtime.tun]
enabled = false
interface_name = "xrat0"
address = ["172.19.0.1/30"]
auto_route = true
```

This example captures IPv4 traffic. Add an IPv6 interface CIDR to `address` if
you also want IPv6 capture. TUN does not intercept DNS; system resolver queries
can bypass the tunnel. sing-box routes private/LAN destinations directly.

Install your distribution's `libcap` tools (`setcap` and `getcap`), then grant
the required capabilities and restart the daemon:

```bash
xrat tun setup --dry-run  # Preview privileged commands and service changes
xrat tun setup
systemctl --user restart xrat-daemon.service
xrat tun status
xrat connect a1b2
xrat tun enable
xrat tun status
```

Replace `a1b2` with a saved config ref. For a standalone daemon, use
`xrat daemon restart` in place of the `systemctl` command. `xrat tun setup`
grants capabilities to xrat and the selected engine, and configures an installed
systemd user service for TUN. Re-run it after reinstalling or upgrading either
binary, then restart the daemon. With a custom config, pass `--config <path>` to
the xrat commands above.

To return to per-app proxying, run `xrat tun disable`. Routine enable/disable
toggles do not need setup or a daemon restart. A running daemon needs one
restart after an XRAT upgrade to load the live toggle support. TUN supports
sing-box and Xray; Xray requires Linux TUN support in version `26.7.11` or newer
(install a suitable prerelease with `xrat install xray --prerelease` when
needed). V2Ray TUN is unsupported.

See [TUN commands](docs/src/02-cli/tun.md) and
[TUN capture](docs/src/03-features/runtime-management.md#tun-capture) for
privilege diagnostics, routing settings, and interface cleanup behavior.

## Linux IPv4 gateway

Share a managed Xray or sing-box connection with selected devices on your LAN.
XRAT installs a forwarding guard, then routes client IPv4 traffic through the
connected proxy. The gateway host and upstream router can share one interface.

On a Linux host with `/dev/net/tun`, `ip`, `nft`, and the required network
privileges, configure the LAN interface and subnet in your existing config:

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

Replace the interface and subnet with your network values and use a saved proxy
config ref in place of `a1b2`. Keep the local SOCKS readiness listener enabled.

```bash
xrat gateway doctor
xrat gateway install --dry-run
xrat gateway install
xrat connect a1b2
xrat gateway status
```

Point one test client's IPv4 default gateway at the XRAT host and verify TCP,
UDP, and DNS before moving other clients. Gateway settings are also available in
the TUI and Web settings editors. Changes to those settings require a gateway
reinstall to apply to an existing installation.

Gateway forwarding is IPv4 only. Client IPv6 routes and DNS on the local LAN can
bypass it. Xray and sing-box have passed isolated x86 Linux packet tests; native
ARM64 and reboot acceptance remain pending. See the
[Linux gateway guide](docs/src/03-features/linux-gateway.md) for prerequisites,
DNS and IPv6 limits, verification, recovery, and removal.

## More to explore

- **CDN scanning:** compare candidate edge IPs for TCP reachability and latency,
  then revisit saved results. See [scanning](docs/src/02-cli/scan.md).
- **Sharing and automation:** QR codes in the TUI, structured CLI exports, and
  an [HTTP API](docs/src/02-cli/serve.md) for configs, results, and
  subscriptions.
- **Routing and storage:** direct/proxy/block rules, configurable DNS and local
  inbounds, SQLite by default, and optional PostgreSQL. See
  [configuration](docs/src/05-reference/config-file.md).

## Rust SDK

Embed parsing, normalized nodes, Xray/sing-box JSON generation and probing in
your Rust project with `cargo add xrat-sdk`. The default SDK does not require
CLI arguments, a database, or application initialization. See the
[SDK guide](docs/src/06-architecture/sdk.md) and
[API documentation](https://docs.rs/xrat-sdk). Stateful services are
experimental and require the optional `services` feature.

For example, parse a VLESS link and generate an Xray config as JSON:

```bash
cargo add xrat-sdk serde_json
```

```rust
use xrat_sdk::{config::parse_link, engines::xray::generate_runtime_config};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let node = parse_link(
        "vless://11111111-1111-1111-1111-111111111111@example.com:443?security=tls#edge",
    )?
    .ok_or("link contains no node")?;

    // Local SOCKS on port 1080 and HTTP on port 8080.
    let config = generate_runtime_config(&node, 1080, Some(8080))?;
    println!("{}", serde_json::to_string_pretty(&config)?);
    Ok(())
}
```

Replace the sample link with your own. This generates the configuration; running
it requires an Xray binary. To serialize the normalized node instead, use
`serde_json::to_string_pretty(&node)`.

## Project planning

Follow tasks in [GitHub issues](https://github.com/mhyrzt/xrat/issues) and
delivery groups in [milestones](https://github.com/mhyrzt/xrat/milestones).
Completed and archived work remains available in closed issues. Historical
`TASK-*` identifiers are searchable in issue titles.

## Acknowledgments

- Some functionalities in XRAT have been inspired by
  [lilendian0x00/xray-knife](https://github.com/lilendian0x00/xray-knife).
- The NPVT/NPVS decoder is a Rust port of
  [aminbaghaeidev/NPVT-NPVS-Decrypter](https://github.com/aminbaghaeidev/NPVT-NPVS-Decrypter)
  with its bundled lookup tables.
