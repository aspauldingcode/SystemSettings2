# Agents

How Cursor agents and MCP servers work on System Settings 2.

## Role

You are building a **Rust library** (`system-settings-core`) that replaces macOS System Settings backends, then wiring a **Slint proto** to slices that already exist. You are not restyling Apple Settings.

Read `.cursor/rules/` and `docs/` before writing code. Section list: `docs/sections.json`. Waves: `docs/ROADMAP.md`.

Public get/set (crate, `ss2`, Slint) uses **`on`/`off`** and kebab-case option names. Store ints (`0`/`1`/`2`) stay inside the section module. Labels match live Settings English. Rule: `.cursor/rules/readability.mdc`.

**No host assumptions.** The crate, helpers, `ss2`, Slint, and flake must work on any Mac. Never hardcode this machine’s login (`8amps`), uid (`503`), `$HOME`, Finger / Apple Watch UUIDs, or display mode. Resolve `ADMUser` / `NSUserName()` / `getpwuid(getuid())` (and the live device list) at runtime. If the current user cannot be resolved, error — do not fall back to `8amps`. RE notes and host-only test fixtures may record this Mac; product apply may not. Rule: `.cursor/rules/no-host-assumptions.mdc`.

**Entitled Rust helpers.** When a write needs a signed process (Touch ID, users, Screen Time, Apple Account), implement `native/<name>.rs` + the existing `.entitlements` — same CLI the crate `exec`s, `rustc` in `build.rs` / flake, then `codesign` / `ldid`. Do not add a new Settings `.m` / `.swift` helper. `appkit_abi.m` is only CGRect HFA and clang blocks. Prefer a crate store (`wifi.rs`) when AMFI does not check the caller. Rule: `.cursor/rules/entitled-rust-helpers.mdc`.

Current wave is **1**: General hub, Appearance, Wallpaper. Catalog later waves; do not implement them until the crate has the first three.

## MCP + RE tooling

| Tool | Use for |
| --- | --- |
| **RE `.dylib` inject** (required) | arm64e hook into live System Settings: recursive SwiftUI/NSView dump, preference-write listen, nested option trees. `crates/system-settings-hook/native/`. SIP off. Discovery only. |
| **Frida / dynamic hooks** (required when dumps miss stores) | Attach to Settings and/or `.appex`; hook setters, `CFPreferences*`, XPC, notify. Trace what the UI actually calls. |
| **agent-device** (`user-agent-device`) | Drive/verify UI: `open` → `snapshot -i` → act → re-snapshot. **Not** sufficient alone for 100%. Serial mutating commands. |
| **GhidraVibe** (`user-ghidra-vibe`) | Decompile appexes + private frameworks; name XPC/stores. Start with `vibe_health`. Partner to inject — not a substitute. |
| **Ghidra** (`user-ghidra`) | Connect a running Ghidra if Vibe analysis HTTP is down. |
| **XcodeBuildMCP** | Only if a native helper must be built. Prefer `nix develop --command cargo` or rustup. |
| **user-wwn-mcp** | Sibling / Wawona search if cited. Wallpaper RSE: `/Users/8amps/src/macos-wallpaper-daemon-rse`. |

Do not use a browser to drive System Settings. Do not ship a general-purpose public injector. Hooks/Frida are **RE observers** on this machine (SIP off). Behavior still lives in `system-settings-core` writing the same stores Settings commits. Product Rust never calls `osascript`; AppleScript is only for driving official System Settings during RE.

**Anti-pattern:** only `agent-device open` + Ghidra skim + edit the crate. That is not 100%. Inject, dump nested views, trap stores, Frida when needed, implement, then **sync `ss2` and Slint** to the same public keys/tokens. A crate-only apply is not done.

## Device + inject loop

```
build arm64e RE dylib
launch System Settings with DYLD_INSERT_LIBRARIES
recursive SwiftUI/NSView dump (every pane + nested sheet)
Frida hook setters / CFPreferences / XPC if store still unknown
agent-device: open → snapshot → one control → trap → snapshot → restore
implement Rust store
crate write ↔ Settings AX/dump match
sync ss2 + Slint to that crate surface (last step — clients-sync.mdc)
```

URLs for wave 1:

- Appearance: `x-apple.systempreferences:com.apple.appearance-Settings.extension`
- Wallpaper: `x-apple.systempreferences:com.apple.Wallpaper-Settings.extension`
- General: `x-apple.systempreferences:com.apple.systempreferences.GeneralSettings`

Restore the user’s prior value after a probe flip. See `docs/re/views/INJECT-SWIFTUI.md`.

## Ghidra loop

1. `vibe_health` — if analysis is refused, say so and fall back to strings / `.tbd` / Malimite.
2. Import `*.appex/Contents/MacOS/*` and the matching `/System/Library/PrivateFrameworks/*`.
3. Search UI string → model → setter → notification / XPC / `CFPreferences` key.
4. File facts under `docs/re/<section-id>.md` (symbol, key, before/after only).

## Wallpaper (already reversed)

[macos-wallpaper-daemon-rse](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse) already decoded Tahoe 26.5 WallpaperAgent / `Index.plist` / Show on all Spaces. Port that store contract into Rust. C ABI must match `include/wallpaperkit.h`. See `docs/re/wallpaper.md`.

## GitHub

Section work tracks milestones and issues created from `docs/sections.json`. When a section hits 100%, close its issue and update `docs/ROADMAP.md`. Do not open drive-by issues for style nits.

## Out of scope until the crate says so

Swift, SwiftUI, AppKit UI, Apple chrome, and sections not on the current wave — except catalog/docs.
