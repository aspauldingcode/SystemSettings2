# Reverse-engineering workflow

Target: macOS Tahoe **26.5.1 (25F80)**. SIP is disabled on the development host.

**100% is not** “opened the pane in agent-device and skimmed Ghidra.”  
**100% is** inject + observe everything (views, prefs, XPC, Frida hooks as needed) + trap + implement + verify both ways.

What this loop taught (ranking, failure modes, ceiling): [`docs/re/LEARNINGS.md`](re/LEARNINGS.md).

Agents: read [`.agents/skills/macos-settings-re/SKILL.md`](../.agents/skills/macos-settings-re/SKILL.md) first (Cursor: `.cursor/skills/macos-settings-re/SKILL.md`). New wall/workaround: append that skill before done.

## 1. Catalog (disk)

For each sidebar bundle id in `docs/sections.json`:

- `/System/Library/ExtensionKit/Extensions/<Name>.appex` (or System Settings `PlugIns`)
- `Info.plist` → `EXExtensionPointIdentifier`, `hosted_bundles`, `legacyBundleIdentifier`
- `Resources/Localizable.loctable` + `*.searchTerms` → every control label
- `strings` on the Mach-O → `Apple*` keys, XPC names, Swift model types

Host catalog: `/System/Applications/System Settings.app/Contents/Resources/Sidebar.plist`.

## 2. GhidraVibe

- `vibe_health` first. Analysis MCP at `127.0.0.1:8089` must be up for decompile.
- Import the appex binary. For DSC frameworks (`Wallpaper.framework`, `SkyLight`, `SettingsHost`) use dyld-cache import.
- Path: UI string → `*Model` / `*Row` → setter → `CFPreferences` / XPC / agent.
- Write facts to `docs/re/<id>.md`.

This host's HotSpot 21 SIGBUS on Ghidra start. Use IBM Semeru/OpenJ9 21
(`scripts/ghidra-vibe-headless.sh`). Headless `import_file` / `open_program`
remap to `POST /load_program` and `POST /load_program_from_project`; fat
Mach-O is thinned to arm64e before import. If analysis HTTP is still down,
continue with `.tbd` / strings / Malimite and retry.

Ghidra alone does not replace live inject.

## 3. Inject + recursive dump (required)

System Settings is **arm64e**. Build and insert:

```bash
bash crates/system-settings-hook/native/build-swiftui-dump.sh
# and/or: bash crates/system-settings-hook/native/build.sh

env DYLD_INSERT_LIBRARIES=$PWD/target/debug/libss2_swiftui_dump.dylib \
  SS2_VIEW_DUMP_DIR=$PWD/artifacts/view-dumps \
  SS2_HOOK_LOG=/tmp/ss2-hook.log \
  SS2_VIEW_DUMP_REQUEST=/tmp/ss2-dump.request \
  "/System/Applications/System Settings.app/Contents/MacOS/System Settings" &
```

From inside the process:

1. Recursive SwiftUI / NSView / hosting dump (window → columns → cells → sheets).
2. Preference-write listener (`CFPreferences*` interpose and friends).
3. Note `NSRemoteView` / ExtensionKit — follow into the **appex** process when the host tree stops.
4. File artifacts under `artifacts/view-dumps/`; summarize in `docs/re/views/`.

See `docs/re/views/INJECT-SWIFTUI.md`.

## 3b. Frida / dynamic inspection (required when static+dump leave gaps)

Attach to System Settings and/or the active `.appex`:

- Hook ObjC/Swift setters backing each control.
- Trace `CFPreferencesSetValue` / synchronize / ByHost.
- Trace XPC send/recv and `notify_post`.
- Dump args/returns until the committed store is named.

Frida is RE discovery, same rule as the dylib: **not** the product apply path.

## 4. Live trap (agent-device) — verify / drive

```
open → snapshot → one control → trap → snapshot → restore if the flip was only a probe
```

Traps:

| Watch | Typical |
| --- | --- |
| `~/Library/Preferences/.GlobalPreferences.plist` | Appearance, scroll bars, accent |
| ByHost / `defaults -currentHost` | Screen saver idle, etc. |
| `~/Library/Application Support/com.apple.wallpaper/Store/Index.plist` | Wallpaper |
| `~/Library/Containers/com.apple.wallpaper.extension.image/…` | Your Photos catalog |
| `log stream --predicate 'subsystem CONTAINS "wallpaper"'` | WallpaperAgent |
| `fs_usage -w -f filesys` (narrow, short) | unknown writers |
| injected dylib / Frida | live writes + call stacks |

One control per trap. Restore the user’s prior value after a probe.

agent-device AX is for drive/verify. Nested chrome (sheets, popovers, disclosures) must already be in the **inject dump** catalog before you claim the pane is complete.

## 5. Re-implement

Implement the **committed store**, not the SwiftUI view. Example: Wallpaper “Show on all Spaces” is `WallpaperUserSettings.allDisplays` persisted as compact `Index.plist`, not an AppleScript desktop picture.

## 6. Automate the test

Agent-device flips the real pane; crate read must match. Crate write; Settings snapshot/dump must match. That pair is the section test, not a mocked unit.

## First-wave findings

| Pane | Notes |
| --- | --- |
| Appearance | Keys trapped on this host — `docs/re/appearance.md` |
| Wallpaper | Ported from macos-wallpaper-daemon-rse — `docs/re/wallpaper.md` |
| General | Hub + About fields + `hosted_bundles` — `docs/re/general.md` |
