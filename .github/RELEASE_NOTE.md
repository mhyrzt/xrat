## Decode-only NPVT/NPVS Web UI tool

The Web UI **Tools → NPVT/NPVS decrypter** now only decrypts and displays
decoded links, raw blocks, and creator messages. It no longer imports configs
automatically. A **Copy decoded** button copies the combined decoded links and
raw blocks. Use the normal **Import configurations** dialog or CLI import when
you want to add decoded configs to Configs.

Pasted base64 `NPVO1` content is now detected correctly alongside uploaded
files, links, and other supported NPVT/NPVS formats.

## Faster Web UI loading

Static browser assets are now compressed with gzip when supported by the
browser and cached with ETag revalidation, so repeat page loads use lightweight
`304 Not Modified` responses instead of re-downloading the WebAssembly bundle.

- `xrat_web_bg.wasm` drops from about 5 MB to about 1.3 MB with gzip
- The inlined Web UI HTML/CSS drops from about 182 KB to about 29 KB with gzip
- API responses keep `Cache-Control: no-store`
- Static asset requests no longer create database API events

[Web UI guide](https://github.com/mhyrzt/xrat/blob/v0.38.1/docs/src/03-features/web-ui.md)
· [Full changelog](https://github.com/mhyrzt/xrat/compare/v0.38.0...v0.38.1)
