#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SettingHelp {
    pub(crate) description: &'static str,
    pub(crate) value_hint: &'static str,
    pub(crate) example: &'static str,
}

const fn help(
    description: &'static str,
    value_hint: &'static str,
    example: &'static str,
) -> SettingHelp {
    SettingHelp {
        description,
        value_hint,
        example,
    }
}

pub(super) const FALLBACK: SettingHelp = help(
    "Configures this xrat setting.",
    "Enter a value accepted by config.toml.",
    "value = \"example\"",
);

pub(super) fn for_path(path: &str) -> Option<SettingHelp> {
    Some(match path {
        "routing.profiles.import" => help(
            "Import a new profile. An onadd link also activates it on save.",
            "Paste a Happ routing link or JSON. Files are not read.",
            "Name = Home",
        ),
        "routing.profiles.delete" => help(
            "Delete a saved profile by typing its exact name. Clear or switch first if active.",
            "Type the name to confirm deletion.",
            "delete = Home",
        ),
        "routing.effective" => help(
            "Saved rule group order, rule counts and fallback for unmatched traffic.",
            "Profile rules take precedence over inline settings.",
            "global_proxy = true",
        ),
        "routing.policy" => help(
            "Saved and running policies. Active profiles override inline rules.",
            "Restart a running daemon after changes.",
            "active_profile = Home",
        ),
        "routing.export" => help(
            "Copy this saved profile as a Happ link.",
            "Enter to copy the saved rules.",
            "export = Home",
        ),
        "routing.clone" => help(
            "Copy the saved profile under a new name.",
            "Enter a unique name.",
            "clone = Office",
        ),
        "gateway.interface" => help(
            "LAN interface for the Linux gateway.",
            "Leave empty for discovery.",
            "interface = \"eth0\"",
        ),
        "gateway.lan_subnet" => help(
            "IPv4 network served by the gateway.",
            "Use an IPv4 network CIDR or leave empty for discovery.",
            "lan_subnet = \"192.168.10.0/24\"",
        ),
        "gateway.local_subnets" => help(
            "Additional IPv4 networks that should remain directly reachable.",
            "Enter IPv4 network CIDRs. Clear the list to remove exceptions.",
            "local_subnets = [\"192.168.20.0/24\"]",
        ),
        "runtime.engine" => help(
            "Selects the proxy engine used to generate and run configurations.",
            "",
            "engine = \"xray\"",
        ),
        "runtime.xray_compatibility" => help(
            "Selects the Xray schema emitted by runtime configuration generation.",
            "auto, stable, or prerelease.",
            "xray_compatibility = \"auto\"",
        ),
        "runtime.replace_active_session" => help(
            "Allows a new connection to replace the currently active managed session.",
            "",
            "replace_active_session = true",
        ),
        "runtime.restore_connection_on_start" => help(
            "Reconnects the last managed profile after a graceful daemon shutdown and restart.",
            "",
            "restore_connection_on_start = true",
        ),
        "runtime.rotation.enabled" => help(
            "Enables automatic selection and replacement of the active proxy.",
            "",
            "enabled = true",
        ),
        "runtime.rotation.interval_secs" => help(
            "Sets how often scheduled rotation evaluates a replacement candidate.",
            "Positive whole seconds.",
            "interval_secs = 1800",
        ),
        "runtime.rotation.health_trigger_enabled" => help(
            "Allows failed health checks to trigger an early rotation.",
            "",
            "health_trigger_enabled = true",
        ),
        "runtime.rotation.health_failure_threshold" => help(
            "Sets how many consecutive proxied HTTP failures trigger recovery.",
            "Positive whole numbers. Process exit and inbound socket loss remain immediate.",
            "health_failure_threshold = 3",
        ),
        "runtime.rotation.cooldown_secs" => help(
            "Prevents repeated health-triggered switches during this cooldown window.",
            "Zero or more whole seconds.",
            "cooldown_secs = 300",
        ),
        "runtime.rotation.test_concurrency" => help(
            "Limits parallel candidate tests performed before rotation.",
            "0 selects an automatic worker count; positive values set an exact count.",
            "test_concurrency = 0",
        ),
        "runtime.rotation.test_stages" => help(
            "Chooses the test stages used to rank rotation candidates, in execution order.",
            "Comma-separated: icmp, tcp, real_delay, download.",
            "test_stages = [\"icmp\", \"real_delay\"]",
        ),
        "runtime.rotation.refresh_subscriptions" => help(
            "Refreshes URL subscriptions before choosing a rotation candidate.",
            "",
            "refresh_subscriptions = false",
        ),
        "runtime.log.enabled" => help(
            "Enables proxy-engine log files for managed runtime sessions.",
            "",
            "enabled = true",
        ),
        "runtime.log.mask" => help(
            "Controls how much of IP addresses is hidden in engine logs.",
            "quarter, half, full, or none.",
            "mask = \"none\"",
        ),
        "runtime.log.dir" => help(
            "Sets the directory where managed proxy logs are written.",
            "Absolute path or path relative to the xrat runtime directory.",
            "dir = \"logs\"",
        ),
        "runtime.log.dns_log" => help(
            "Includes proxy-engine DNS query activity in its logs.",
            "",
            "dns_log = false",
        ),
        "runtime.log.level" => help(
            "Sets the minimum severity written by the proxy engine.",
            "",
            "level = \"warning\"",
        ),
        "runtime.log.keep" => help(
            "Keeps generated engine log files after the runtime session stops.",
            "",
            "keep = true",
        ),
        "runtime.socks.enabled" => help(
            "Enables the local SOCKS5 inbound for applications using the proxy.",
            "",
            "enabled = true",
        ),
        "runtime.socks.host" => help(
            "Sets the address on which the SOCKS5 inbound listens.",
            "IP address or hostname; use 127.0.0.1 for local-only access.",
            "host = \"127.0.0.1\"",
        ),
        "runtime.socks.port" => help(
            "Sets the local listening port for the SOCKS5 inbound.",
            "Whole number from 1 to 65535; must not conflict with another enabled inbound.",
            "port = 18200",
        ),
        "runtime.socks.udp" => help(
            "Allows UDP traffic through the SOCKS5 inbound.",
            "",
            "udp = true",
        ),
        "runtime.socks.auth.enabled" => help(
            "Requires username and password authentication on the SOCKS5 inbound.",
            "",
            "enabled = true",
        ),
        "runtime.socks.auth.username" => help(
            "Sets the SOCKS5 authentication username when authentication is enabled.",
            "Literal text.",
            "username = \"xrat\"",
        ),
        "runtime.socks.auth.password" => help(
            "Sets the SOCKS5 authentication password when authentication is enabled.",
            "Literal text or env:VARIABLE_NAME; an environment variable is safer.",
            "password = { env = \"XRAT_SOCKS_PASSWORD\" }",
        ),
        "runtime.http.enabled" => help(
            "Enables the local HTTP proxy inbound.",
            "",
            "enabled = false",
        ),
        "runtime.http.host" => help(
            "Sets the address on which the HTTP proxy listens.",
            "IP address or hostname; use 127.0.0.1 for local-only access.",
            "host = \"127.0.0.1\"",
        ),
        "runtime.http.port" => help(
            "Sets the local listening port for the HTTP proxy.",
            "Whole number from 1 to 65535; must not conflict with another enabled inbound.",
            "port = 18201",
        ),
        "runtime.shadowsocks.enabled" => help(
            "Enables the local Shadowsocks inbound.",
            "",
            "enabled = false",
        ),
        "runtime.shadowsocks.host" => help(
            "Sets the address on which the Shadowsocks inbound listens.",
            "IP address or hostname; use 127.0.0.1 for local-only access.",
            "host = \"127.0.0.1\"",
        ),
        "runtime.shadowsocks.port" => help(
            "Sets the local listening port for the Shadowsocks inbound.",
            "Whole number from 1 to 65535; must not conflict with another enabled inbound.",
            "port = 18202",
        ),
        "runtime.shadowsocks.method" => help(
            "Selects the cipher used by clients connecting to the Shadowsocks inbound.",
            "",
            "method = \"aes-128-gcm\"",
        ),
        "runtime.shadowsocks.password" => help(
            "Sets the password required by the Shadowsocks inbound.",
            "Literal text or env:VARIABLE_NAME; an environment variable is safer.",
            "password = { env = \"XRAT_SHADOWSOCKS_PASSWORD\" }",
        ),
        "runtime.shadowsocks.network" => help(
            "Chooses which transport families the Shadowsocks inbound accepts.",
            "",
            "network = \"tcp,udp\"",
        ),
        "runtime.sniffing.enabled" => help(
            "Enables destination-protocol sniffing for inbound traffic.",
            "",
            "enabled = true",
        ),
        "runtime.sniffing.dest_override" => help(
            "Lists protocols whose detected destination may replace the original destination.",
            "sing-box payload sniffing requires one or more of http, tls, quic.",
            "dest_override = [\"http\", \"tls\", \"quic\"]",
        ),
        "runtime.sniffing.route_only" => help(
            "Use detected destinations only for routing. Required for sing-box payload sniffing.",
            "",
            "route_only = true",
        ),
        "runtime.sniffing.metadata_only" => help(
            "Restrict detection to metadata. This disables the sing-box sniff action.",
            "",
            "metadata_only = false",
        ),
        "runtime.sniffing.domains_excluded" => help(
            "Exclude matching domains. Leave empty for sing-box payload sniffing.",
            "Comma-separated domain patterns; an empty list disables exclusions.",
            "domains_excluded = [\"example.com\"]",
        ),
        "runtime.sniffing.ips_excluded" => help(
            "Excludes matching IP addresses or networks from destination sniffing.",
            "Comma-separated IP addresses or CIDRs; an empty list disables exclusions.",
            "ips_excluded = [\"192.168.0.0/16\"]",
        ),
        "runtime.stats.enabled" => help(
            "Enables the local engine statistics endpoint sampled by the TUI.",
            "",
            "enabled = true",
        ),
        "runtime.stats.host" => help(
            "Sets the listening address for the local statistics controller.",
            "Use a loopback address unless remote access is intentionally required.",
            "host = \"127.0.0.1\"",
        ),
        "runtime.stats.port" => help(
            "Sets the listening port for the statistics controller.",
            "Whole number from 1 to 65535; must not conflict with another local listener.",
            "port = 10085",
        ),
        "runtime.mux.enabled" => help(
            "Enables multiplexing multiple logical connections over fewer proxy connections.",
            "",
            "enabled = false",
        ),
        "runtime.mux.concurrency" => help(
            "Sets logical connections per Mux session; high values may hurt bulk throughput.",
            "-1 disables TCP Mux, 0 uses the engine default, and 1-128 sets an exact limit.",
            "concurrency = 8",
        ),
        "runtime.mux.xudp_concurrency" => help(
            "Sets XUDP aggregation concurrency for UDP traffic under Mux.",
            "-1 opts UDP out of Mux, 0 uses the legacy path, and 1-1024 sets a limit.",
            "xudp_concurrency = 0",
        ),
        "runtime.mux.xudp_proxy_udp443" => help(
            "Controls how XUDP handles QUIC traffic on UDP port 443.",
            "",
            "xudp_proxy_udp443 = \"reject\"",
        ),
        "runtime.fragment.enabled" => help(
            "Enables outbound TCP fragmentation, which may help on some filtered networks.",
            "",
            "enabled = false",
        ),
        "runtime.fragment.packets_mode" => help(
            "Chooses whether to fragment the TLS ClientHello automatically or use a packet range.",
            "",
            "packets_mode = \"tlshello\"",
        ),
        "runtime.fragment.packets" => help(
            "Sets the inclusive packet-index range used when packet mode is range.",
            "Two positive whole numbers: minimum, maximum.",
            "packets = [1, 3]",
        ),
        "runtime.fragment.length" => help(
            "Sets the minimum and maximum fragment length in bytes.",
            "Two positive whole numbers: minimum, maximum.",
            "length = [100, 200]",
        ),
        "runtime.fragment.interval" => help(
            "Sets the minimum and maximum delay between fragments in milliseconds.",
            "Two non-negative whole numbers: minimum, maximum.",
            "interval = [10, 20]",
        ),
        "runtime.network.interface" => help(
            "Binds outbound sockets to this operating-system network interface.",
            "Interface name, or an empty string for automatic routing.",
            "interface = \"eth0\"",
        ),
        "runtime.network.bind_address" => help(
            "Binds outbound sockets to this local source address.",
            "IP address, or an empty string for automatic selection.",
            "bind_address = \"192.168.1.10\"",
        ),
        "runtime.network.mark" => help(
            "Applies a Linux socket mark used by policy routing and firewall rules.",
            "Non-negative whole number; 0 disables marking.",
            "mark = 255",
        ),
        "runtime.network.listen_interface" => help(
            "Binds generated inbound listeners to this network interface where supported.",
            "Interface name, or an empty string for no interface binding.",
            "listen_interface = \"eth0\"",
        ),
        "runtime.tun.enabled" => help(
            "Captures system traffic through a TUN interface instead of per-app proxy settings. DNS is not intercepted; lookups use the system resolver.",
            "Requires the xray or sing-box engine and elevated network privileges (CAP_NET_ADMIN).",
            "enabled = true",
        ),
        "runtime.tun.interface_name" => help(
            "Sets the name of the TUN interface created for capture.",
            "Interface name such as xrat0.",
            "interface_name = \"xrat0\"",
        ),
        "runtime.tun.mtu" => help(
            "Sets the maximum transmission unit of the TUN interface.",
            "Whole number in 1280..=65535; 1500 is the usual Ethernet value.",
            "mtu = 1500",
        ),
        "runtime.tun.stack" => help(
            "Selects the sing-box network stack used to process TUN packets.",
            "system, gvisor, or mixed.",
            "stack = \"system\"",
        ),
        "runtime.tun.address" => help(
            "Sets the TUN interface addresses as CIDR prefixes.",
            "One or more IPv4/IPv6 CIDRs; 172.19.0.1/30 is a private default.",
            "address = [\"172.19.0.1/30\"]",
        ),
        "runtime.tun.auto_route" => help(
            "Lets sing-box install and remove the system routes that redirect traffic into the TUN.",
            "",
            "auto_route = true",
        ),
        "runtime.tun.strict_route" => help(
            "Enables stricter sing-box routing and firewall handling for captured traffic.",
            "",
            "strict_route = false",
        ),
        "runtime.tun.route_exclude_address" => help(
            "Excludes destinations from TUN capture so they stay direct.",
            "One or more IPv4/IPv6 CIDRs; empty means no exclusions.",
            "route_exclude_address = [\"192.168.0.0/16\"]",
        ),
        "runtime.tun.split_mode" => help(
            "Selects per-application split tunneling mode for TUN capture: all traffic via VPN, bypass blacklist apps, or route only whitelist apps via VPN.",
            "all, blacklist, or whitelist.",
            "split_mode = \"all\"",
        ),
        "runtime.tun.blacklist" => help(
            "Lists applications that bypass the VPN (routed direct) when split_mode is blacklist.",
            "Process names (firefox), executable paths (/usr/bin/curl), directories (/opt/discord/), or .desktop IDs.",
            "blacklist = [\"steam\", \"/opt/discord/\"]",
        ),
        "runtime.tun.whitelist" => help(
            "Lists applications routed through the VPN when split_mode is whitelist (all other TUN traffic goes direct).",
            "Process names (firefox), executable paths (/usr/bin/curl), directories (/usr/lib/firefox/), or .desktop IDs.",
            "whitelist = [\"firefox\", \"telegram-desktop\"]",
        ),
        "runtime.tun.auto_setup_on_upgrade" => help(
            "Controls automatic restoration of TUN file capabilities during `xrat upgrade`.",
            "auto (detects prior TUN setup), always, or never.",
            "auto_setup_on_upgrade = \"auto\"",
        ),
        "runtime.tun.restart_daemon_on_upgrade" => help(
            "Automatically restarts running xrat-daemon after `xrat upgrade` when TUN capabilities are restored.",
            "",
            "restart_daemon_on_upgrade = true",
        ),
        "runtime.tun.kill_switch" => help(
            "Enforces a kernel-level fail-closed kill switch in TUN all mode: drops non-TUN physical egress if the tunnel or core fails.",
            "off, auto (session kill switch), or strict (always-on).",
            "kill_switch = \"auto\"",
        ),
        "runtime.tun.allow_lan" => help(
            "Permits local network communication (RFC 1918 / IPv6 ULA) and DHCP while the kill switch is active.",
            "",
            "allow_lan = true",
        ),
        "subscriptions.auto_refresh" => help(
            "Enables periodic refresh of URL-backed subscriptions in the daemon.",
            "",
            "auto_refresh = true",
        ),
        "subscriptions.refresh_interval_hours" => help(
            "Sets the interval between automatic subscription refresh attempts.",
            "Whole hours; values below 1 are treated as 1 hour.",
            "refresh_interval_hours = 24",
        ),
        "routing.active_profile" => help(
            "Selects a named routing profile from [[routing.profiles]] to override inline [routing] rules at runtime.",
            "Name of a profile in [[routing.profiles]], or empty to use inline [routing] rules.",
            "active_profile = \"Direct Russia\"",
        ),
        "routing.domain_strategy" => help(
            "Controls when Xray/V2Ray routing resolves domain names to IP addresses. sing-box ignores this field.",
            "AsIs, IPIfNonMatch, or IPOnDemand.",
            "domain_strategy = \"IPIfNonMatch\"",
        ),
        "routing.route_order" => help(
            "Controls the evaluation order of routing rule groups in managed sessions.",
            "Hyphen-separated list of direct, block, and proxy (e.g., block-proxy-direct).",
            "route_order = \"block-proxy-direct\"",
        ),
        "routing.global_proxy" => help(
            "Routes unmatched traffic through the proxy outbound when true, or directly when false.",
            "true or false.",
            "global_proxy = true",
        ),
        "routing.direct.domain" => help(
            "Routes matching domains directly in managed sessions. Group order determines precedence.",
            "Xray/V2Ray domain rules. sing-box supports bare keywords plus full:, domain:, keyword:, and regexp: forms.",
            "domain = [\"domain:example.com\", \"full:api.example.com\"]",
        ),
        "routing.direct.ip" => help(
            "Routes matching IP addresses or networks directly in managed sessions.",
            "IP addresses or CIDRs. Xray-only forms such as geoip: and ext: must use Xray/V2Ray.",
            "ip = [\"192.168.0.0/16\"]",
        ),
        "routing.direct.geosite" => help(
            "Routes Xray/V2Ray geosite categories directly.",
            "Category names such as private. sing-box downloads and caches remote rule sets on first use.",
            "geosite = [\"private\"]",
        ),
        "routing.direct.geoip" => help(
            "Routes Xray/V2Ray GeoIP categories directly.",
            "Category names such as private. sing-box downloads and caches remote rule sets on first use.",
            "geoip = [\"private\"]",
        ),
        "routing.block.domain" => help(
            "Blocks matching domains in managed sessions unless an earlier group also matches.",
            "Xray/V2Ray domain rules. sing-box supports bare keywords plus full:, domain:, keyword:, and regexp: forms.",
            "domain = [\"domain:ads.example\"]",
        ),
        "routing.block.ip" => help(
            "Blocks matching IP addresses or networks in managed sessions unless an earlier group also matches.",
            "IP addresses or CIDRs. Xray-only forms such as geoip: and ext: must use Xray/V2Ray.",
            "ip = [\"203.0.113.0/24\"]",
        ),
        "routing.block.geosite" => help(
            "Blocks Xray/V2Ray geosite categories.",
            "Category names such as category-ads-all. sing-box downloads and caches remote rule sets on first use.",
            "geosite = [\"category-ads-all\"]",
        ),
        "routing.block.geoip" => help(
            "Blocks Xray/V2Ray GeoIP categories.",
            "Category names such as cn. sing-box downloads and caches remote rule sets on first use.",
            "geoip = [\"cn\"]",
        ),
        "routing.proxy.domain" => help(
            "Routes matching domains through the proxy outbound in managed sessions.",
            "Xray/V2Ray domain rules. sing-box supports bare keywords plus full:, domain:, keyword:, and regexp: forms.",
            "domain = [\"domain:example.com\"]",
        ),
        "routing.proxy.ip" => help(
            "Routes matching IP addresses or networks through the proxy outbound in managed sessions.",
            "IP addresses or CIDRs. Xray-only forms such as geoip: and ext: must use Xray/V2Ray.",
            "ip = [\"1.1.1.0/24\"]",
        ),
        "routing.proxy.geosite" => help(
            "Routes Xray/V2Ray geosite categories through the proxy outbound.",
            "Category names such as geolocation-!cn.",
            "geosite = [\"geolocation-!cn\"]",
        ),
        "routing.proxy.geoip" => help(
            "Routes Xray/V2Ray GeoIP categories through the proxy outbound.",
            "Category names such as us.",
            "geoip = [\"us\"]",
        ),
        "dns.final_resolver" => help(
            "Selects the fallback named DNS resolver.",
            "A configured resolver tag; advanced DNS requires Xray or sing-box.",
            "final_resolver = \"remote\"",
        ),
        "dns.bootstrap_resolver" => help(
            "Resolves proxy and encrypted resolver hostnames without recursive proxy DNS.",
            "A bootstrap resolver tag with a literal-IP UDP endpoint.",
            "bootstrap_resolver = \"bootstrap\"",
        ),
        "dns.listener.enabled" => help(
            "Enables the managed UDP/TCP DNS listener without changing system DNS.",
            "Disabled by default; configure applications explicitly.",
            "enabled = true",
        ),
        "dns.listener.host" => help(
            "Binds the managed DNS listener.",
            "Loopback IP only.",
            "host = \"127.0.0.1\"",
        ),
        "dns.listener.port" => help(
            "Sets the managed DNS listener port.",
            "1..65535; must not collide with proxy or statistics listeners.",
            "port = 1053",
        ),
        "dns.fakeip.enabled" => help(
            "Allocates fake DNS addresses and recovers domains through the managed proxy.",
            "Requires named resolvers, caching, and TUN or the DNS listener. Xray requires UseIP.",
            "enabled = false",
        ),
        "dns.fakeip.ipv4_range" => help(
            "Sets the reserved IPv4 FakeIP pool.",
            "A network CIDR within 198.18.0.0/15.",
            "ipv4_range = \"198.18.0.0/15\"",
        ),
        "dns.fakeip.ipv6_range" => help(
            "Enables an IPv6 FakeIP pool.",
            "An IPv6 ULA network CIDR, or empty to disable.",
            "ipv6_range = \"fc00::/64\"",
        ),
        "dns.fakeip.pool_size" => help(
            "Bounds Xray's FakeIP allocation count.",
            "Positive and within the IPv4 CIDR; sing-box requires the default 65535.",
            "pool_size = 65535",
        ),
        "dns.fakeip.exclude" => help(
            "Keeps these exact hostnames on real DNS.",
            "Xray snapshots exclusions using bootstrap before startup; sing-box resolves them using the final resolver.",
            "exclude = [\"excluded.example\"]",
        ),
        "dns.fakeip.persist" => help(
            "Persists sing-box FakeIP mappings in a policy-specific runtime cache.",
            "Sing-box only. Xray mappings reset on restart.",
            "persist = false",
        ),
        "dns.query_strategy" => help(
            "Controls which address families the generated DNS resolver requests. sing-box custom DNS requires UseIPv4 or UseIPv6.",
            "UseIP, UseIPv4, UseIPv6, or UseSystem; sing-box rejects UseIP/UseSystem when DNS is emitted.",
            "query_strategy = \"UseSystem\"",
        ),
        "dns.servers" => help(
            "Sets upstream DNS resolvers used by generated managed-runtime configurations.",
            "Comma-separated IP, hostname, HTTPS, or other engine-supported DNS endpoints; unsupported sing-box forms fail before launch.",
            "servers = [\"1.1.1.1\", \"https://dns.google/dns-query\"]",
        ),
        "dns.use_system_hosts" => help(
            "Allows generated DNS configuration to consult the operating-system hosts file.",
            "",
            "use_system_hosts = true",
        ),
        "dns.disable_cache" => help(
            "Disables the proxy engine's DNS response cache.",
            "",
            "disable_cache = false",
        ),
        "dns.disable_fallback" => help(
            "Disables fallback DNS resolution when the primary resolver path cannot answer.",
            "",
            "disable_fallback = false",
        ),
        "dns.enable_parallel_query" => help(
            "Allows parallel queries to eligible DNS resolvers for faster responses.",
            "",
            "enable_parallel_query = true",
        ),
        "testing.concurrency" => help(
            "Limits how many configurations the test pipeline evaluates in parallel.",
            "0 selects an automatic worker count; positive values set an exact count.",
            "concurrency = 0",
        ),
        "testing.order" => help(
            "Sets the connection-test stages and their execution order.",
            "Comma-separated: icmp, tcp, real_delay, download; each stage may appear once.",
            "order = [\"icmp\", \"real_delay\", \"download\"]",
        ),
        "testing.failure_policy" => help(
            "Controls whether later stages run after an earlier test fails.",
            "",
            "failure_policy = \"continue\"",
        ),
        "testing.real_delay.enabled" => help(
            "Enables an HTTP request through the proxy to measure real end-to-end delay.",
            "",
            "enabled = true",
        ),
        "testing.real_delay.url" => help(
            "Sets the HTTP endpoint used for real-delay measurements.",
            "HTTP or HTTPS URL.",
            "url = \"https://www.gstatic.com/generate_204\"",
        ),
        "testing.real_delay.timeout" => help(
            "Sets the maximum duration of a real-delay request.",
            "Positive whole milliseconds.",
            "timeout = 10000",
        ),
        "testing.real_delay.accepted_status_codes" => help(
            "Accepts these exact HTTP status codes as successful real-delay responses.",
            "Comma-separated whole numbers from 100 to 599; none uses range/default behavior.",
            "accepted_status_codes = [200, 204]",
        ),
        "testing.real_delay.accepted_status_ranges" => help(
            "Accepts HTTP response codes inside these inclusive ranges.",
            "Comma-separated START-END ranges within 100-599.",
            "accepted_status_ranges = [\"200-299\"]",
        ),
        "testing.real_delay.follow_redirects" => help(
            "Follows HTTP redirects before checking the final response status.",
            "",
            "follow_redirects = true",
        ),
        "testing.icmp.enabled" => help(
            "Enables ICMP latency and reachability checks.",
            "",
            "enabled = true",
        ),
        "testing.icmp.attempts" => help(
            "Sets how many ICMP echo requests are sent per configuration.",
            "Positive whole number.",
            "attempts = 3",
        ),
        "testing.icmp.timeout" => help(
            "Sets the timeout for each ICMP test attempt.",
            "Positive whole milliseconds.",
            "timeout = 3000",
        ),
        "testing.download.enabled" => help(
            "Enables download-throughput measurement through the proxy.",
            "",
            "enabled = false",
        ),
        "testing.download.url" => help(
            "Sets the file URL used for download-throughput tests.",
            "HTTP or HTTPS URL serving a sufficiently large file.",
            "url = \"https://cachefly.cachefly.net/50mb.test\"",
        ),
        "testing.download.timeout" => help(
            "Sets the maximum duration of a download-throughput test.",
            "Positive whole milliseconds.",
            "timeout = 30000",
        ),
        "testing.tcp.enabled" => help(
            "Enables TCP connection latency and reachability checks.",
            "",
            "enabled = true",
        ),
        "testing.tcp.timeout" => help(
            "Sets the maximum duration of a TCP connection attempt.",
            "Positive whole milliseconds.",
            "timeout = 5000",
        ),
        "testing.geoip.enabled" => help(
            "Enables GeoIP enrichment of tested endpoints.",
            "",
            "enabled = false",
        ),
        "testing.geoip.backend" => help(
            "Selects the primary source used for GeoIP lookup.",
            "",
            "backend = \"mmdb\"",
        ),
        "testing.geoip.fallback" => help(
            "Selects the lookup source used when the primary GeoIP backend fails.",
            "",
            "fallback = \"none\"",
        ),
        "testing.geoip.country_path" => help(
            "Sets the MaxMind country database used by the MMDB backend.",
            "Absolute path or path resolved through the configured MMDB directory.",
            "country_path = \"mmdb/GeoLite2-Country.mmdb\"",
        ),
        "testing.geoip.city_path" => help(
            "Sets the MaxMind city database used by the MMDB backend.",
            "Absolute path or path resolved through the configured MMDB directory.",
            "city_path = \"mmdb/GeoLite2-City.mmdb\"",
        ),
        "testing.geoip.asn_path" => help(
            "Sets the MaxMind ASN database used by the MMDB backend.",
            "Absolute path or path resolved through the configured MMDB directory.",
            "asn_path = \"mmdb/GeoLite2-ASN.mmdb\"",
        ),
        "testing.geoip.remote.provider" => help(
            "Selects the remote service used for GeoIP lookup.",
            "",
            "provider = \"ip-whois\"",
        ),
        "testing.geoip.remote.endpoint" => help(
            "Overrides the selected remote GeoIP provider endpoint.",
            "HTTP or HTTPS URL; empty uses the provider default.",
            "endpoint = \"https://ipwho.is/{ip}\"",
        ),
        "testing.geoip.remote.timeout_ms" => help(
            "Sets the timeout for each remote GeoIP request.",
            "Positive whole milliseconds.",
            "timeout_ms = 5000",
        ),
        "testing.geoip.remote.api_key" => help(
            "Sets the credential supplied to a remote GeoIP provider when required.",
            "Literal provider credential; the current value remains masked in the TUI.",
            "api_key = \"provider-key\"",
        ),
        "testing.geoip.remote.rate_limit_per_minute" => help(
            "Limits remote GeoIP requests to protect provider quotas.",
            "Positive whole requests per minute.",
            "rate_limit_per_minute = 30",
        ),
        "testing.geoip.cache.enabled" => help(
            "Caches GeoIP lookup results to reduce repeated local or remote work.",
            "",
            "enabled = true",
        ),
        "testing.geoip.cache.ttl_secs" => help(
            "Sets how long cached GeoIP results remain valid.",
            "Positive whole seconds.",
            "ttl_secs = 86400",
        ),
        "testing.geoip.cache.max_entries" => help(
            "Caps the number of GeoIP results retained in the cache.",
            "Positive whole number of entries.",
            "max_entries = 10000",
        ),
        "server.enabled" => help("Enables the xrat HTTP API server.", "", "enabled = false"),
        "server.host" => help(
            "Sets the address on which the HTTP API server listens.",
            "IP address or hostname; use 127.0.0.1 for local-only access.",
            "host = \"127.0.0.1\"",
        ),
        "server.port" => help(
            "Sets the listening port for the HTTP API server.",
            "Whole number from 1 to 65535.",
            "port = 8080",
        ),
        "server.key" => help(
            "Sets the API authentication key required by protected endpoints.",
            "Literal text or env:VARIABLE_NAME; an environment variable is safer.",
            "key = { env = \"XRAT_API_KEY\" }",
        ),
        "server.pac_enabled" => help(
            "Enables serving the generated proxy auto-configuration file.",
            "",
            "pac_enabled = true",
        ),
        "server.pac_allowed_hosts" => help(
            "Limits Host headers accepted by the PAC endpoint.",
            "Comma-separated hostnames or IP addresses.",
            "pac_allowed_hosts = [\"localhost\", \"127.0.0.1\"]",
        ),
        "parser.parse_mode" => help(
            "Controls how strictly imported Xray JSON is checked for unknown fields.",
            "",
            "parse_mode = \"strict\"",
        ),
        "tui.theme" => help(
            "Selects a built-in or named custom palette; define custom colors under [tui.themes.NAME] in TOML.",
            "",
            "theme = \"catppuccin\"",
        ),
        "tui.border_style" => help(
            "Border style for cards and modals: plain (classic square corners) or rounded (smooth corners).",
            "",
            "border_style = \"rounded\"",
        ),
        "tui.transparent" => help(
            "Enables transparent background mode, allowing terminal window opacity and blur to show through.",
            "Keep false to paint the theme's opaque background color.",
            "transparent = true",
        ),
        "tui.mouse" => help(
            "Enables mouse support in the TUI: click to focus cards, select configs, switch tabs, and smooth scrolling.",
            "Set to false if you prefer native terminal text selection without holding Shift.",
            "mouse = true",
        ),
        _ => return None,
    })
}
