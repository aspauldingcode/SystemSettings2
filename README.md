# System Settings 2

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](./rust-toolchain.toml)
[![Nix](https://img.shields.io/badge/built%20with-nix-5277C3.svg)](./flake.nix)
[![Slint](https://img.shields.io/badge/ui-slint-2373ad.svg)](https://slint.dev)

A **Rust settings engine** for macOS, plus a tiny Slint lab UI.

The product is `system-settings-core`: the same stores System Settings writes (plist, sqlite, XPC, agents). The Slint window is a prototype that only maps sections the crate already implements. Other languages and UIs consume the C ABI.

Not an Apple chrome clone. Every System Settings pane is in the [section map](./docs/SECTIONS.md) and will be reversed to 100%.

**Author:** [Alex Spaulding](https://github.com/aspauldingcode) ([@aspauldingcode](https://github.com/aspauldingcode))

---

## Read first

| Doc | What |
| --- | --- |
| [docs/ROLE.md](./docs/ROLE.md) | What this project is |
| [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) | Crate vs proto vs C ABI |
| [AGENTS.md](./AGENTS.md) | How agents + MCP work |
| [docs/RE-WORKFLOW.md](./docs/RE-WORKFLOW.md) | GhidraVibe + agent-device + traps |
| [docs/ROADMAP.md](./docs/ROADMAP.md) | Waves to 100% |
| [docs/sections.json](./docs/sections.json) | Machine catalog (GitHub issues track this) |

Wave 1: **General** (hub), **Appearance**, **Wallpaper**. Wallpaper ports [macos-wallpaper-daemon-rse](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse).

## Iterate

```bash
nix develop --command cargo run
nix run
```

After `Cargo.lock` changes:

```bash
nix develop --command crate2nix generate
```

Keep `Cargo.nix` tracked.

## Proto controls

- Wide: two panes. Narrow: sidebar is the whole view; open a row to drill in, **BACK** / Esc to return
- `j`/`k` or ↑↓ — list or field
- `h`/`l` or ←→ / space — change value (crate write once the field is reversed)
- `1`–`3` — jump to a wave-1 page
- wheel on nav — page; wheel on fields — row; wheel on a value — change it

## License

Licensed under the [MIT License](./LICENSE).

Copyright © 2026 [Alex Spaulding](https://github.com/aspauldingcode).

## Support

Ko-fi: https://ko-fi.com/aspauldingcode
