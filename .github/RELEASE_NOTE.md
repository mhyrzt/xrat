## NapsternetV NPVT/NPVS decryption and import

XRAT can now decrypt NapsternetV `.npvt` and `.npvs` files directly in Rust
and import the extracted configurations. The decoder supports NPVT white-box
AES files, NPVS Open (`NPVO1` and `npvs1:` sentinel values), Gen-1 and Gen-2
envelopes with app-key or password unlocking, and base64/plain-text fallbacks.

Import encrypted files from the CLI, the TUI, or the Web UI:

```bash
xrat import ./provider.npvs
xrat import ./provider.npvt --name "Provider"
xrat import ./locked.npvs --password 'file-password'
xrat add ./single-config.npvs
```

When an import URL points to a downloadable `.npvs` or `.npvt` file, XRAT
downloads it first, then detects, decodes, and imports the configurations.
Imports are parsed and validated before persistence, so a wrong password or
damaged file does not partially change the catalog. Passwords are one-shot and
are not stored for future subscription refreshes.

The standard configuration Import dialog now accepts binary NPVT/NPVS files,
pasted links or encoded content, and an optional password field.

## Web UI NPVT/NPVS decrypter tool

The Web UI **Tools** section adds **NPVT/NPVS decrypter** at
`/ui/tools/napsternet`. Upload an `.npvt`/`.npvs` file, paste encoded content,
or provide a downloadable link. XRAT downloads when needed, decodes the input,
and imports the extracted configs immediately. Optional naming and password
fields are available, and the result shows the decoded links, creator messages,
and import counts. Raw decoded blocks are shown when no importable links were
extracted.

## SSH links and native OpenSSH runtime

`ssh://` share links are now parsed and imported, including links produced by
the NPVT/NPVS decrypter. SSH profiles run with the host's native OpenSSH `ssh`
client using dynamic SOCKS forwarding rather than Xray, V2Ray, or sing-box.

SSH profiles support the local SOCKS inbound and TCP forwarding. XRAT reports
clear errors when an SSH profile is combined with unsupported options such as
HTTP/Shadowsocks inbounds, TUN, kill switch, or route-policy preview. Unix hosts
can use OpenSSH askpass for password authentication; key or agent authentication
works without storing a password.

## Documentation

README and protocol/import/Web UI docs cover the new decrypter, password
behavior, and SSH limitations. The decoder is a Rust port of
[NPVT-NPVS-Decrypter](https://github.com/aminbaghaeidev/NPVT-NPVS-Decrypter)
with its bundled lookup tables.

[Import guide](https://github.com/mhyrzt/xrat/blob/v0.38.0/docs/src/02-cli/import.md)
· [Protocol details](https://github.com/mhyrzt/xrat/blob/v0.38.0/docs/src/05-reference/protocols.md)
· [Full changelog](https://github.com/mhyrzt/xrat/compare/v0.37.1...v0.38.0)
