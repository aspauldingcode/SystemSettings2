# System Settings

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](./rust-toolchain.toml)
[![Nix](https://img.shields.io/badge/built%20with-nix-5277C3.svg)](./flake.nix)
[![Slint](https://img.shields.io/badge/ui-slint-2373ad.svg)](https://slint.dev)

A minimal **macOS System Settings** design clone, written in [Rust](https://www.rust-lang.org/) with [Slint](https://slint.dev/) and built hermetically with [Nix](https://nixos.org/) + [crate2nix](https://github.com/nix-community/crate2nix).

> Visual shell only. Sidebar navigation and static pages are mocked. Nothing writes system preferences.

![System Settings preview](./preview.png)

**Author:** [Alex Spaulding](https://github.com/aspauldingcode) ([@aspauldingcode](https://github.com/aspauldingcode))

---

## Features

- Two-pane Settings chrome: search, Apple Account row, category sidebar
- Cupertino-styled grouped cards, chevrons, and visual toggles
- Static pages for Wi-Fi, Bluetooth, Appearance, Privacy, and the rest of the common list
- Extra layouts for Apple Account (sign-in card) and Appearance (Light / Dark / Auto)
- Reproducible Nix build (crate-by-crate via crate2nix) plus a fast `cargo` loop

## Status

| Area | State |
| --- | --- |
| Window chrome and navigation | Done |
| Static page catalog | Done |
| System APIs / real settings | Not started |

## Requirements

- [Nix](https://nixos.org/download/) with flakes (Determinate Nix or nixpkgs)
- macOS (primary target) — Linux is declared in the flake but untested
- Optional: rust-overlay toolchain from `nix develop` if you want `cargo` without a system Rust

## Build

Nix is the supported way to compile the whole project:

```bash
nix build --accept-flake-config
./result/bin/system-settings
```

`--accept-flake-config` enables crate2nix import-from-derivation and the eigenvalue cache.

Run the nix-built binary:

```bash
nix run --accept-flake-config
```

Fast local loop (same toolchain as the flake):

```bash
nix develop --command cargo run
```

`crate2nix` is on the `nix develop` PATH. After dependency changes you can optionally emit a checked-in `Cargo.nix`:

```bash
nix develop --command crate2nix generate
```

## Usage

Launch the app, pick a sidebar row, and browse static pages. Search is visual only. Toggles flip in the UI and do not persist or call into macOS.

## Layout

```
.
├── flake.nix              # rust-overlay + crate2nix
├── rust-toolchain.toml
├── Cargo.toml
├── build.rs               # Slint cupertino compile
├── src/
│   ├── main.rs            # window + selection wiring
│   └── catalog.rs         # static sidebar and page copy
└── ui/
    ├── app.slint
    ├── sidebar.slint
    ├── detail.slint
    ├── icons.slint
    ├── theme.slint
    └── types.slint
```

## Contributing

Issues and pull requests are welcome. Keep the UI a design clone unless a change is explicitly about real settings behavior.

## License

Licensed under the [MIT License](./LICENSE).

Copyright © 2026 [Alex Spaulding](https://github.com/aspauldingcode).

## Support

If this is useful, consider supporting ongoing work:

- Ko-fi: https://ko-fi.com/aspauldingcode
