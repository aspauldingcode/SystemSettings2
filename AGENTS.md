# Agents

How Cursor agents and MCP servers work on System Settings 2.

## Role

You are building a **Rust library** (`system-settings-core`) that replaces macOS System Settings backends, then wiring a **Slint proto UI** (`system-settings`) to slices that already exist. `nix run` / `nix run .#slint` launches Slint. You are not restyling Apple Settings.

Read `.cursor/rules/` and `docs/` before writing code. Section list: `docs/sections.json`. Waves: `docs/ROADMAP.md`. Live ledger: [`docs/AGENT-PROGRESS.md`](docs/AGENT-PROGRESS.md).

**Repo RAG (mandatory before guessing).** Query the **ss2-rag** MCP (`search` / `find_feature`) or `python3 tools/ss2-rag/search.py "<q>"` over docs, skills, and feature JSON. Reindex with `python3 tools/ss2-rag/index.py`. See [`docs/rag/README.md`](docs/rag/README.md). Ghidra binary RAG stays on `ghidra-vibe-rag`.

**Local admin password.** Repo-root `passwd.file` (gitignored) holds the host password for Settings/`sudo` automation. Pipe only — never echo, commit, or ask the user again. Skill: [`.agents/skills/local-host-auth/SKILL.md`](.agents/skills/local-host-auth/SKILL.md). Rule: `.cursor/rules/secrets-local.mdc`.

**RE skill (mandatory).** Before reverse-engineering a pane, control, sheet, store, inject, Frida attach, trap, or crate `get` / `apply_field`, read and follow [`.agents/skills/macos-settings-re/SKILL.md`](.agents/skills/macos-settings-re/SKILL.md) (Cursor copy: `.cursor/skills/macos-settings-re/SKILL.md`). Essay: [`docs/re/LEARNINGS.md`](docs/re/LEARNINGS.md). Open → snapshot → guess is not 100%. **Facts-first laws:** [`.cursor/rules/re-facts-first.mdc`](.cursor/rules/re-facts-first.mdc) — no heuristic parity (`du`, path templates, plist folklore); trap before verified ledger. Progress map: [`.agents/skills/ss2-progress-map/SKILL.md`](.agents/skills/ss2-progress-map/SKILL.md).

**RE skill is living.** If this session learns a new method, a faster path, or hits a wall and then finds a route around or through it, append or tighten that skill (and LEARNINGS if the story needs more than one table row) **before the slice is done**. Do not wait to be asked. Do not leave the workaround only in chat. Next agent must not hit the same wall. Canonical file: `.agents/skills/macos-settings-re/SKILL.md`.

Public get/set (crate, `ss2`, Slint) uses **`on`/`off`** and kebab-case option names. Store ints (`0`/`1`/`2`) stay inside the section module. Labels match live Settings English. Rule: `.cursor/rules/readability.mdc`.

**No host assumptions.** The crate, helpers, `ss2`, Slint, and flake must work on any Mac. Never hardcode this machine’s login (`8amps`), uid (`503`), `$HOME`, Finger / Apple Watch UUIDs, or display mode. Resolve `ADMUser` / `NSUserName()` / `getpwuid(getuid())` (and the live device list) at runtime. If the current user cannot be resolved, error — do not fall back to `8amps`. RE notes and host-only test fixtures may record this Mac; product apply may not. Rule: `.cursor/rules/no-host-assumptions.mdc`.

**Entitled Rust helpers.** When a write needs a signed process (Touch ID, users, Screen Time, Apple Account), implement `native/<name>.rs` + the existing `.entitlements` — same CLI the crate `exec`s, `rustc` in `build.rs` / flake, then `codesign` / `ldid`. Do not add a new Settings `.m` / `.swift` helper. `appkit_abi.m` is only CGRect HFA and clang blocks. Prefer a crate store (`wifi.rs`) when AMFI does not check the caller. Rule: `.cursor/rules/entitled-rust-helpers.mdc`.

Current wave is **1**: General hub, Appearance, Wallpaper. Catalog later waves; do not implement them until the crate has the first three.

## MCP + RE tooling

| Tool | Use for |
| --- | --- |
| **ss2-rag** (required before guess) | Repo evidence FTS: docs/re, features, skills, rules. Project `.cursor/mcp.json`. |
| **RE `.dylib` inject** (required) | arm64e hook into live System Settings: recursive SwiftUI/NSView dump, preference-write listen, nested option trees. `crates/system-settings-hook/native/`. SIP off. Discovery only. |
| **Frida / dynamic hooks** (required when dumps miss stores) | Attach to Settings and/or `.appex`; hook setters, `CFPreferences*`, XPC, notify. Trace what the UI actually calls. |
| **Computer Use / agent-device** | Drive/verify UI when AX scripts fail. Serial mutate. **Not** sufficient alone for 100%. |
| **GhidraVibe** (`user-ghidra-vibe`) | Decompile appexes + private frameworks; name XPC/stores. Start with `vibe_health`. Partner to inject — not a substitute. |
| **ghidra-vibe-rag** | Binary/playbook RAG — not the repo ledger. |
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

## Publish every progress checkpoint

After every progress checkpoint, update the README completion dashboard and the
relevant feature/evidence records, then commit and push **all repository changes**.
The upstream repository is the continuously available status page. Verify the
working tree is clean and local HEAD matches upstream after pushing. If a push
fails, report the unsynced checkpoint explicitly and resolve it without discarding
remote work. Historical inventory percentages are not replacement-readiness scores.

### Progress treemap (GitHub Pages)

The public treemap at <https://aspauldingcode.github.io/SystemSettings2/> is
generated, never hand-edited. GitHub Pages deploys this repository's `docs/`
folder from `main`, so a normal push publishes the site; there is no separate
mirror and no deploy token.

```sh
python3 scripts/treemap_data.py     # rebuild docs/progress.json from the ledgers
scripts/publish_treemap.sh          # verify the data, rebuild Pages, check HTTP 200
scripts/install-git-hooks.sh        # once per clone: pre-push refuses stale data
```

The site root is `docs/index.html` (squarified treemap + PS acceptance grid) and
`docs/atlas.html` (evidence-aware card atlas). The atlas fetches `sections.json`
and `re/*.features.json` live from Pages, so a new section or feature needs no
page edit. `python3 scripts/treemap_data.py --check` fails when
`docs/progress.json` no longer matches `docs/sections.json`,
`docs/re/*.features.json` or the README PS ledger; `.github/workflows/treemap.yml`
runs that check on every push and pull request. The payload is a pure function of
those ledgers — no clock and no HEAD sha — so the check never fails just because
time moved. Never add host-specific values to the generated payload: the site is
public.

GhidraVibe (the custom macOS fork with dyld inspection/decompilation) is required
for native framework analysis; follow the ghidra-vibe skill and check `vibe_health`.
