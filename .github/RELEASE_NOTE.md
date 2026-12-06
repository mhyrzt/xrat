## Runtime output

Runtime commands now show the config name, subscription, and config identifier
on separate lines. This applies to connection results, runtime and daemon
status, rotation results and candidates, and TUN output.

```text
active config  FeyVPN🇩🇪 (IPv6)
subscription   feyvpn
config ref     2d20470f7e21
```

JSON output keeps the same fields and values. Scripts that parse the
human-readable output may need to account for the new rows.

## Maintenance

- Updated the transitive `cookie` dependency to 0.18.3 ([#321](https://github.com/mhyrzt/xrat/pull/321)).
- Cleaned up duplicate and unused Cargo manifest entries.

This release requires no database migration.

[Full changelog](https://github.com/mhyrzt/xrat/compare/v0.36.0...v0.36.1)
