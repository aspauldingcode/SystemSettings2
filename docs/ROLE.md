# Role of System Settings 2

System Settings 2 is a **macOS settings engine** plus a disposable proto UI.

Apple’s System Settings (`com.apple.systempreferences`) is a host. Each sidebar row is an ExtensionKit pane (`com.apple.Settings.extension.ui`) that writes user defaults, private-framework XPC, sqlite, and agent stores. This project reverse-engineers those writes and re-implements them in Rust so any frontend can drive the same machine state.

Every pane in `docs/sections.json` is in scope. A pane is finished only at **100%**: every control trapped, every backend implemented, live Settings automation agrees 1:1.

## What it is

| Layer | Job |
| --- | --- |
| `system-settings-core` | The product. Rust crate. SIP check, preference I/O, XPC/agent kickstart, optional listener dylib. C ABI for other languages. |
| Slint proto | The lab. Maps crate fields for sections that are reversed. Acid/yellow proto chrome, not Cupertino. |
| Future clients | dendritic, CLI, another language via `dlopen`. |

## What it is not

- A pixel clone of System Settings.
- A Swift/SwiftUI/AppKit rewrite of Apple’s panes.
- A mock catalog of settings that do not hit disk.

## Why SIP off

Injection and some private-framework / AMFI paths require SIP disabled. The crate must **detect** SIP (`csr_get_active_config`) and refuse inject when SIP is on. The **supported** apply path is the same persistence Settings already commits (plist + notify + WallpaperAgent, etc.), which works without a hook.

## How agents are used

1. **Catalog** a pane from `Sidebar.plist` / `Info.plist` / loctable (disk).
2. **GhidraVibe** names the store, XPC, and notifications.
3. **agent-device** opens the real pane and flips one control at a time while traps record disk/sqlite/log/XPC.
4. Agent implements the write in **Rust**.
5. Agent verifies both directions against live Settings.
6. Slint grows only after the crate exposes the field.

## Success

A section is done when a user can change every control in System Settings 2 and observe the same store mutation, notification, and on-screen result as flipping that control in Apple Settings — verified by agent-device automation.
