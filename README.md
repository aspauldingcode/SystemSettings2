# System Settings 2

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](./rust-toolchain.toml)
[![Nix](https://img.shields.io/badge/built%20with-nix-5277C3.svg)](./flake.nix)
[![Slint](https://img.shields.io/badge/ui-slint-2373ad.svg)](https://slint.dev)

A **Rust settings library** plus **System Settings 2**, a Slint frontend intended to demonstrate every public settings API. Other developers can build their own clients using `system-settings-core` and its C ABI.

The target is complete functional parity with Apple’s System Settings: every pane, nested sheet, permission, device-specific option and action. Settings behavior belongs in Rust; Slint and `ss2` call the same API. Apple’s SwiftUI/ExtensionKit hosting architecture is a reverse-engineering target, not a frontend dependency.

**Live progress map:** <https://aspauldingcode.github.io/SystemSettings2/> — a treemap of every catalog section and every Privacy & Security acceptance item, generated from `docs/sections.json`, `docs/re/<section>.features.json` and the PS ledger in this README. The [feature atlas](https://aspauldingcode.github.io/SystemSettings2/atlas.html) drills into every tracked feature tile. Neither page is hand-edited: `python3 scripts/treemap_data.py` rebuilds `docs/progress.json`, and Pages deploys `docs/` from `main` on every push.

## Completion dashboard

**Audit: 2026-12-05. Target: Golden Gate (user-provided name). This host reports macOS 27.2.1, build 26B131 via `sw_vers`.** Previous catalog baseline: Tahoe 26.5.1 (25F80). Current-build proof remains incremental; this checkpoint does not certify whole-pane runtime behavior.

**Replacement readiness: incomplete; percentage unknown until the current-OS control inventory is complete.** Store-proven / partial GG marks landed 2026-12-06 for menu-bar, date-time, language-region, desktop-dock, login-items, keyboard, airdrop-handoff, appearance tint, wallpaper all-spaces, passwords autofill, and selected Privacy rows — see `docs/re/golden-gate-prove-2026-12-06.md` and `sections.json` `golden_gate_tracking.acceptance`. Whole-pane certification remains incomplete. Existing working Touch ID, password, wallpaper and other paths remain real progress; they need version-specific regression proof, not a rewrite from zero.

`docs/sections.json` and the old wave roadmap say `done`/`100%` for inventory milestones. [Remaining-work notes](docs/re/REMAINING.md) explicitly distinguish those flags from replacement readiness. Some feature manifests label identify-only or GET-only rows `verified`. These historical flags must never become a whole-product completion percentage.

GG-00 source follow-up added caller-owned C ABI error copying and stable error categories, mock concurrency checks, and a versioned typed C catalog enumerator. A linked independent C client now enumerates all 525 current registry rows and matches `ss2 catalog` byte-for-byte; its General and Appearance reads match the CLI, with serial masking confirmed. A shared versioned Appearance enum reader covers theme and nine-option accent through stable field/value IDs; the field-specific C functions delegate to it. Typed values for the rest of the registry, defaults, bounds, runtime capabilities, and runtime Slint parity remain open in the [Foundation evidence](docs/re/foundation.md#shared-appearance-enum-c-contract--2027-01-02).

The versioned C enum metadata call now returns the available Theme and Accent tokens and stable value IDs from the same Rust enum definitions used by the typed reads. The linked C fixture enumerates all 12 options and still matches the current CLI values without a duplicated C token mapping. This does not yet expose choices for other registry fields.

The live treemap labels feature-state totals as historical investigation and separately shows `verified`; its PS accepted count requires an explicit `✓`/`✔` in the R/S/G ledger (a `P` remains partial). The atlas denominator counts only issues assigned to a GitHub milestone; issue [#155](https://github.com/aspauldingcode/SystemSettings2/issues/155) remains visible as unassigned until its remote tracking is reconciled. See the [treemap validation record](docs/treemap-validation.md).

The compact-map fallback now changes both its layout mode and tile geometry before rendering, so small tiles become scrollable tap targets instead of throwing while reassigning a constant. Deterministic data/source checks cover this fallback and the existing inventory, search, readiness, and atlas invariants; an actual browser runtime is unavailable locally, so rendered interaction remains unclaimed. Latest check: 9/9 treemap checks and generated-data validation pass.

| Measure | Current status | Completion requirement |
| --- | --- | --- |
| Section coverage | All existing catalog entries tracked below | Current OS sidebar, hosted panes and conditional panes reconciled |
| Existing controls | Per-feature historical states retained below | Full inventory includes missing controls, not only implemented ones |
| Rust library | Substantial implementation; partial and withheld paths remain | Every observable operation, state and error has a supported API |
| Slint demo + ss2 | Existing clients; full parity audit pending | Every public settings API reachable with the same keys, tokens and semantics |
| Golden Gate | Host version identified; behavioral revalidation pending | Evidence bound to OS build, hardware, account and authorization context |
| Privacy & Security | Generic permission management exists; complete parity pending | Every category, scope, authorization and actual target-app behavior proven |
| GhidraVibe | `vibe_health` passed; analysis engine 5.14.2-headless | Use the custom fork’s dyld import/inspection/decompilation for framework RE |
| Build (Golden Gate) | Last full package record: rustc 1.100.1 + SDK 27.2, five helpers and `nix build .#system-settings` pass. Current source check: rustc 1.98.0 from this repo's Nix dev shell; `cargo check --locked --workspace` passes at `d48a557` (2027-01-01). | GUI launch smoke + clean-machine build |
| Published status | README is the human-facing progress dashboard; the [live treemap](https://aspauldingcode.github.io/SystemSettings2/) is generated from the same ledgers | Update, commit and push all changes after each progress checkpoint |

<!-- github-roadmap:start -->
## GitHub milestones: 0% → 100%

**Current acceptance: 0/100 work items (0%).** This measures accepted work items, not code volume or effort. Historical implementation is preserved. The inventory remains expandable; full replacement requires the final release acceptance gate.

GitHub milestone bars count any closed issue; this dashboard only credits issues closed as **completed**. Never close blocked or unimplemented scope as completed. The Privacy rollup is excluded to avoid double counting.

| Milestone | Scope | Accepted / total | Acceptance |
| --- | --- | --- | --- |
| [Golden Gate 00 — Baseline & build](https://github.com/aspauldingcode/SystemSettings2/milestone/11) | Current-build inventory, build repair, evidence identity and complete library contracts. | 0/4 | 0% |
| [Golden Gate 01 — First panes](https://github.com/aspauldingcode/SystemSettings2/milestone/12) | General hub, Appearance and Wallpaper accepted before later-wave implementation. | partial \| tint+all-spaces |
| [Golden Gate 02 — Network & power](https://github.com/aspauldingcode/SystemSettings2/milestone/13) | Wi-Fi, Bluetooth, Network, VPN and Battery. | 0/5 | 0% |
| [Golden Gate 03 — Attention & Screen Time](https://github.com/aspauldingcode/SystemSettings2/milestone/14) | Notifications, Sound, Focus and all Screen Time controls. | 0/4 | 0% |
| [Golden Gate 04 — Workspace & accessibility](https://github.com/aspauldingcode/SystemSettings2/milestone/15) | Desktop & Dock, Displays, Menu Bar, Spotlight, Accessibility and Siri. | partial \| dock+menu-bar store; displays/siri/spotlight get-smoke |
| [Golden Gate 05 — Privacy & Security](https://github.com/aspauldingcode/SystemSettings2/milestone/16) | 43 discovered categories and cross-cutting requirements; one new category still needs an acceptance issue. | partial \| ads/analytics/gatekeeper/filevault/location G marks |
| [Golden Gate 06 — Lock, password & users](https://github.com/aspauldingcode/SystemSettings2/milestone/17) | Lock Screen, Touch ID, passwords, Watch and Users & Groups. | partial \| lock-screen+touch-id get-smoke; passwords autofill store |
| [Golden Gate 07 — Accounts & cloud](https://github.com/aspauldingcode/SystemSettings2/milestone/18) | Apple Account, iCloud, Family, Internet Accounts, Game Center and Wallet. | 0/6 | 0% |
| [Golden Gate 08 — Input & output](https://github.com/aspauldingcode/SystemSettings2/milestone/19) | Headphones, Keyboard, Mouse, Trackpad, controllers, optical media and printers. | 0/7 | 0% |
| [Golden Gate 09 — General hosted panes](https://github.com/aspauldingcode/SystemSettings2/milestone/20) | Every General child including AutoFill & Passwords. | partial \| passwords autofill; date-time; language; login-items; airdrop-handoff |
| [Golden Gate 10 — Conditional & managed panes](https://github.com/aspauldingcode/SystemSettings2/milestone/21) | Follow-up, Classroom, Class Progress and Home; conditional/managed contexts. | 0/4 | 0% |
| [Golden Gate 11 — Release acceptance](https://github.com/aspauldingcode/SystemSettings2/milestone/22) | Whole-product API/client coverage, supported-host matrix and reproducible release. | 0/4 | 0% |

[All milestones](https://github.com/aspauldingcode/SystemSettings2/milestones) · [Machine-readable tracking](docs/github-roadmap.json). Existing Tahoe milestones remain historical. Later-wave implementation waits for General, Appearance and Wallpaper acceptance.

Refresh after every checkpoint: `python3 scripts/sync-github-roadmap.py --refresh`, then review, commit and push all changes. Add newly discovered work to the plan and publish with `--apply`; no due dates or effort percentages are invented.
<!-- github-roadmap:end -->

## Zero → complete

Stages are gates per control, not estimates of percentage complete. Existing work can enter at the stage its evidence supports. Keep the existing wave ordering; this README catalogs later waves without authorizing premature implementation.

| Gate | Trackable deliverable | Exit evidence | Status |
| --- | --- | --- | --- |
| 0 — Foundation | Rust crate, C ABI, Slint, ss2, observers and build tooling | Existing source and foundation manifest | Historical implementation exists; portability audit open |
| 1 — Version baseline | Record OS/build, app/appex/framework identities, dyld cache, hardware and account conditions | Versioned inventory; Tahoe → Golden Gate added/renamed/moved/removed diff | Host identified; full diff open |
| 2 — Exhaustive inventory | Sidebar + General children + every nested sheet, picker, action and hidden/conditional branch | Stable feature IDs, labels, option lists and visibility predicates | Historical seed exists; current inventory open |
| 3 — Reverse behavior | GhidraVibe dyld import/decompile; inject host and remote appex; trace stores/XPC and notifications | Symbol → call → state transition, captured arguments and restoration | Partial historical evidence |
| 4 — Rust implementation | Reads, writes, actions, progress/cancel, capability errors and required Rust helpers | Working API and persistence/daemon effects; no UI-owned behavior | Partial |
| 5 — Clients | Catalog, ss2, C ABI and Slint expose the same supported surface | API-to-UI/CLI mapping, nested editors, validation and auth flows | Partial |
| 6 — Bidirectional proof | Apple Settings change → crate read; crate change → Settings and actual system behavior | Current-build traces, snapshots, negative/cancel tests and restored baseline | Golden Gate pending |
| 7 — Portability | Hardware/account/region/management variants and supported security configurations | Capability matrix; no host constants; unavailable is distinguished from failure | Pending |
| 8 — Release | Reproducible package, ABI/API docs, integration checks and full Slint workflow | Clean-machine validation and every required feature accepted | Pending |

A feature is **complete** only after gates 2–7 pass for its declared support matrix. Legitimately read-only status needs read/display proof; a writable setting exposed as GET is incomplete. Launching Apple Settings, a successful database write, an empty device list or an untested private entitlement does not establish parity. Record genuine platform restrictions as blockers; do not silently remove them from scope.

For each feature record: stable ID, parent navigation path, options, applicability, OS/build, binary/cache identity, GhidraVibe symbol/address, runtime trace, Rust API, CLI/C ABI mapping, Slint route, authorization requirements, both-direction proof, remaining blocker and restoration result. Split grouped rows as new controls are discovered.

## What already exists (historical evidence)

These 438 records in 54 ledgers are pre-Golden-Gate implementation evidence from the prior audits plus the four Golden Gate privacy stores added on 2026-11-30. They are preserved to show real work already landed — Touch ID, password, wallpaper, Wi-Fi, keyboard, trackpad, privacy SQL and more — but none of them is current-build acceptance. Replacement readiness is therefore not "zero code"; it is the separate 0/100 acceptance dashboard above.

| Historical state | Records | Meaning |
| --- | --- | --- |
| `verified` | 388 | Claimed two-way/observed proof on the prior build; must be re-proven on Golden Gate |
| `slint` | 16 | UI path recorded, backend proof incomplete |
| `read` | 8 | GET-only display path; write/action not established |
| `identified` | 7 | Control/mechanism named, implementation not established |
| `crate` | 6 | Rust API recorded, client/bidirectional proof missing |
| `partial` | 5 | Some states or actions recorded, remainder unknown |
| `implemented` | 4 | Code landed for the old baseline without a current-build proof |
| `catalogued` | 3 | Inventory entry only |
| `observed` | 1 | Seen at runtime, not implemented |
| **Total** | **438** | Every ledger is linked from the section map below |

## Section-by-section work map

Every row is **open for Golden Gate acceptance**. “Historical” reports manifest evidence, not whole-pane completion. “Remaining” is the minimum investigation/implementation backlog; candidates must be confirmed against live Golden Gate before assigning exact labels or tokens. Section links open the existing feature ledger; issue links preserve existing tracking without asserting current GitHub issue state.

<!-- gg-inventory:start -->
### Golden Gate inventory (navigation evidence)

Captured 2026-11-30T16:53:12+00:00 on macOS 27.2.1 (26B131), arm64, by launching each catalog URL and snapshotting the merged host + remote AX tree. **43/52 catalog panes routed to the expected pane; 9 did not.** This is inventory evidence only: no setting was changed, and a routed pane is not acceptance.

| Section | Catalog title | URL | Landed on | Controls seen |
| --- | --- | --- | --- | --- |
| `follow-up` | Follow-up | `x-apple.systempreferences:com.apple.FollowUpSettings.FollowUpSettingsExtension` | Family | element 43, button 39, cell 22, text 7, scroll-area 3, search 2, application 1, window 1 |
| `class-progress` | Class Progress | `x-apple.systempreferences:com.apple.ClassKit-Settings.extension` | Battery | element 43, other 38, button 31, cell 22, text 10, scroll-area 2, search 2, application 1, window 1 |
| `classroom` | Classroom | `x-apple.systempreferences:com.apple.Classroom-Settings.extension` | General | element 42, button 40, cell 22, scroll-area 2, search 2, application 1, window 1, text 1 |
| `icloud` | iCloud | `x-apple.systempreferences:com.apple.systempreferences.AppleIDSettings:icloud` | — | element 35, button 27, cell 22, text 3, scroll-area 2, search 2, application 1, window 1, link 1, checkbox 1 |
| `headphones` | Headphones | `x-apple.systempreferences:com.apple.HeadphoneSettings` | General | element 40, button 29, cell 22, text 13, switch 3, scroll-area 2, search 2, application 1, window 1 |
| `mouse` | Mouse | `x-apple.systempreferences:com.apple.Mouse-Settings.extension` | — | element 44, button 34, cell 22, text 17, slider 3, switch 3, scroll-area 2, search 2, application 1, window 1, image 1 |
| `game-controllers` | Game Controllers | `x-apple.systempreferences:com.apple.Game-Controller-Settings.extension` | — | element 38, button 29, cell 22, text 10, checkbox 3, switch 3, scroll-area 2, search 2, slider 2, application 1, window 1 |
| `cds-dvds` | CDs & DVDs | `x-apple.systempreferences:com.apple.CD-DVD-Settings.extension` | General | element 42, button 40, cell 22, scroll-area 2, search 2, application 1, window 1, text 1 |
| `home` | Home | `x-apple.systempreferences:com.apple.Home.PrivacySettingsExtension` | — | element 38, button 29, cell 22, text 4, scroll-area 2, search 2, application 1, window 1 |

Raw snapshots: `artifacts/goldengate-inventory/` · manifest: [goldengate-inventory.json](docs/re/goldengate-inventory.json). A miss means this host/account/OS does not expose the pane through the catalog URL; it can be a missing feature, a moved/renamed pane, or a conditional row. Treat it as an open inventory item, not as removal from scope.
<!-- gg-inventory:end -->

| ID / section | Wave / issue | Historical feature states | Remaining to reach full Rust + Slint parity | GG route |
| --- | --- | --- | --- | --- |
| `foundation` — [Foundation](docs/re/foundation.features.json) | 0 / [#1](https://github.com/aspauldingcode/SystemSettings2/issues/1) · [GG #54](https://github.com/aspauldingcode/SystemSettings2/issues/54) | 7 verified | Versioned capability discovery; complete Rust/C ABI contracts; authorization errors; packaging on a clean Mac; API-to-client coverage checks. | — |
| `apple-account` — [Apple Account](docs/re/apple-account.features.json) | 6 / [#24](https://github.com/aspauldingcode/SystemSettings2/issues/24) · [GG #55](https://github.com/aspauldingcode/SystemSettings2/issues/55) | 2 partial, 12 verified | Personal Information, Sign-In & Security, Payment & Shipping, device detail/removal, sign-out and account lifecycle; nested actions exceed current inventory. | pane |
| `family` — [Family](docs/re/family.features.json) | 6 / [#25](https://github.com/aspauldingcode/SystemSettings2/issues/25) · [GG #56](https://github.com/aspauldingcode/SystemSettings2/issues/56) | 3 catalogued, 4 verified | Invites/removal, roles, recommendations, subscriptions, purchase sharing, location sharing and child controls. | pane |
| `follow-up` — [Follow-up](docs/re/follow-up.features.json) | 9 / [#50](https://github.com/aspauldingcode/SystemSettings2/issues/50) · [GG #57](https://github.com/aspauldingcode/SystemSettings2/issues/57) | 1 verified | Every follow-up type, action/dismissal and account/device-dependent visibility. | → Family |
| `wifi` — [Wi-Fi](docs/re/wifi.features.json) | 2 / [#5](https://github.com/aspauldingcode/SystemSettings2/issues/5) · [GG #58](https://github.com/aspauldingcode/SystemSettings2/issues/58) | 101 verified | Recheck all Details tabs, enterprise credentials, hardware-dependent 6E, managed profiles, hotspots, join/forget/cancel paths and new controls. | get-smoke |
| `bluetooth` — [Bluetooth](docs/re/bluetooth.features.json) | 2 / [#6](https://github.com/aspauldingcode/SystemSettings2/issues/6) · [GG #59](https://github.com/aspauldingcode/SystemSettings2/issues/59) | 13 verified | Resolve unentitled power/discoverability no-ops; prove pairing, forgetting, device-specific options and disconnected states. | get-smoke |
| `network` — [Network](docs/re/network.features.json) | 2 / [#7](https://github.com/aspauldingcode/SystemSettings2/issues/7) · [GG #60](https://github.com/aspauldingcode/SystemSettings2/issues/60) | 10 verified | All service types; add/delete/order/locations; full TCP/IP, DNS, proxies, hardware and firewall options. | pane |
| `vpn` — [VPN](docs/re/vpn.features.json) | 2 / [#8](https://github.com/aspauldingcode/SystemSettings2/issues/8) · [GG #61](https://github.com/aspauldingcode/SystemSettings2/issues/61) | 6 verified | Protocol-specific creation/editing, credentials, provider configuration, on-demand rules and connection errors. | pane |
| `battery` — [Battery](docs/re/battery.features.json) | 2 / [#9](https://github.com/aspauldingcode/SystemSettings2/issues/9) · [GG #62](https://github.com/aspauldingcode/SystemSettings2/issues/62) | 1 observed, 13 verified | Usage graphs, battery-health sheets, charging controls, power-source variants and UPS/hardware conditions. | pane |
| `class-progress` — [Class Progress](docs/re/class-progress.features.json) | 9 / [#52](https://github.com/aspauldingcode/SystemSettings2/issues/52) · [GG #63](https://github.com/aspauldingcode/SystemSettings2/issues/63) | 1 verified | Data-sharing controls and education-account/managed-device variants. | → Battery |
| `classroom` — [Classroom](docs/re/classroom.features.json) | 9 / [#51](https://github.com/aspauldingcode/SystemSettings2/issues/51) · [GG #64](https://github.com/aspauldingcode/SystemSettings2/issues/64) | 1 verified | Enrollment, class/session access, teacher permissions and managed-device variants. | → General |
| `general` — [General](docs/re/general.features.json) | 1 / [#4](https://github.com/aspauldingcode/SystemSettings2/issues/4) · [GG #65](https://github.com/aspauldingcode/SystemSettings2/issues/65) | 15 verified, 1 partial | 27.2 live AX confirms all 14 hub rows, including Passwords. A clean-source About CLI check matches current hardware and OS reads; AutoFill visibility across account and management states remains open. | pane |
| `accessibility` — [Accessibility](docs/re/accessibility.features.json) | 4 / [#18](https://github.com/aspauldingcode/SystemSettings2/issues/18) · [GG #66](https://github.com/aspauldingcode/SystemSettings2/issues/66) | 6 verified | Every vision, hearing, motor and speech subtree: VoiceOver, Zoom, Display, Audio, captions, Voice Control, keyboard, pointer, Switch Control, speech and shortcuts; utility handoffs need explicit contracts. | pane |
| `appearance` — [Appearance](docs/re/appearance.features.json) | 1 / [#2](https://github.com/aspauldingcode/SystemSettings2/issues/2) · [GG #67](https://github.com/aspauldingcode/SystemSettings2/issues/67) | 13 feature records verified | 27.2.1 traps cover the Liquid Glass tint store and slider, accent and scroll click roundtrips, and the Accessibility → Display handoff. The 12/20 source recheck fixed the 1% token being read as 100%; 12/28 source hardening rejects invalid picker and boolean tokens before writes; 12/30 aligns icon tint validation with the shared nine-option picker. Full replacement acceptance remains partial. | partial |
| `siri` — [Apple Intelligence & Siri](docs/re/siri.features.json) | 4 / [#19](https://github.com/aspauldingcode/SystemSettings2/issues/19) · [GG #68](https://github.com/aspauldingcode/SystemSettings2/issues/68) | 5 crate, 3 identified, 2 verified | Keyboard shortcut writes, delete history, ChatGPT/extensions, downloads/languages, Suggestions scopes and availability gates. | get-smoke |
| `desktop-dock` — [Desktop & Dock](docs/re/desktop-dock.features.json) | 4 / [#14](https://github.com/aspauldingcode/SystemSettings2/issues/14) · [GG #69](https://github.com/aspauldingcode/SystemSettings2/issues/69) | 15 verified | Stage Manager, Mission Control, Hot Corners, tiling, Spaces, widgets and default browser; resolve live-state lag. | store-proven |
| `displays` — [Displays](docs/re/displays.features.json) | 4 / [#15](https://github.com/aspauldingcode/SystemSettings2/issues/15) · [GG #70](https://github.com/aspauldingcode/SystemSettings2/issues/70) | 4 verified | Arrangement, mirroring, scaling/refresh, HDR, color profiles, rotation, Night Shift schedules, external/wireless displays and hardware conditions. Brightness percent parsing now agrees with the Slint slider at 1%; its focused crate regression test passes, with no new Golden Gate live acceptance credit. | get-smoke |
| `menu-bar` — [Menu Bar](docs/re/menu-bar.features.json) | 4 / [#16](https://github.com/aspauldingcode/SystemSettings2/issues/16) · [GG #71](https://github.com/aspauldingcode/SystemSettings2/issues/71) | 5 verified | Every module and third-party item, clock details, auto-hide conditions and Golden Gate additions. | store-proven |
| `spotlight` — [Spotlight](docs/re/spotlight.features.json) | 4 / [#17](https://github.com/aspauldingcode/SystemSettings2/issues/17) · [GG #72](https://github.com/aspauldingcode/SystemSettings2/issues/72) | 2 verified | All result categories, privacy exclusions, indexing actions, shortcuts and newly exposed search controls. | get-smoke |
| `wallpaper` — [Wallpaper](docs/re/wallpaper.features.json) | 1 / [#3](https://github.com/aspauldingcode/SystemSettings2/issues/3) · [GG #73](https://github.com/aspauldingcode/SystemSettings2/issues/73) | 20 verified, 1 partial | 27.2.1 evidence covers the all-spaces store, sheet navigation and timing warning. A 2027-01-01 current-source read (`2ec5b10`) matched `ss2 get all-spaces=on` to Index `Type=individual`, empty Spaces/Displays and present Desktop/Idle; no Settings UI was changed. 12/28–29 token hardening validates public values before writes; gallery transfers now have connect / total time limits and clean up after child-wait errors. A 12/27 headless Ghidra pass imported and analyzed DSC-resident WallpaperSettingsUI; narrow procedure searches found no handler and broader string searches timed out. The inline link still needs a live hit test. | partial |
| `notifications` — [Notifications](docs/re/notifications.features.json) | 3 / [#10](https://github.com/aspauldingcode/SystemSettings2/issues/10) · [GG #74](https://github.com/aspauldingcode/SystemSettings2/issues/74) | 8 verified | Per-app delivery, previews, grouping, sounds, summaries, exceptions and usernoted authorization; all nested app options. | get-smoke |
| `sound` — [Sound](docs/re/sound.features.json) | 3 / [#11](https://github.com/aspauldingcode/SystemSettings2/issues/11) · [GG #75](https://github.com/aspauldingcode/SystemSettings2/issues/75) | 4 implemented, 10 verified | Revalidate device switching, balance, alert routing, input processing and device-dependent controls. | get-smoke |
| `focus` — [Focus](docs/re/focus.features.json) | 3 / [#12](https://github.com/aspauldingcode/SystemSettings2/issues/12) · [GG #76](https://github.com/aspauldingcode/SystemSettings2/issues/76) | 6 verified | Activation, create/delete modes, people/apps exceptions, schedules/triggers, filters and cross-device behavior. | get-smoke |
| `screen-time` — [Screen Time](docs/re/screen-time.features.json) | 3 / [#13](https://github.com/aspauldingcode/SystemSettings2/issues/13) · [GG #77](https://github.com/aspauldingcode/SystemSettings2/issues/77) | 7 read, 3 verified | Downtime, App Limits, Always Allowed, communication limits/safety, content/privacy restrictions, child/family contexts and reports; seven manifest rows are read-only. | pane |
| `lock-screen` — [Lock Screen](docs/re/lock-screen.features.json) | 5 / [#21](https://github.com/aspauldingcode/SystemSettings2/issues/21) · [GG #78](https://github.com/aspauldingcode/SystemSettings2/issues/78) | 8 verified | Require-password writes, all timing/power conditions, login-window options, messages and user-switching behavior. Shared large-clock setter now rejects invalid tokens before writes. | get-smoke |
| `privacy` — [Privacy & Security](docs/re/privacy.features.json) | 4 / [#20](https://github.com/aspauldingcode/SystemSettings2/issues/20) · [GG #79](https://github.com/aspauldingcode/SystemSettings2/issues/79) | 12 verified | Deep-link anchors, proto hub rows and nested shells share the subpage registry; live navigation and page-content acceptance remain open. | partial |
| `touch-id` — [Touch ID & Password](docs/re/touch-id.features.json) | 5 / [#22](https://github.com/aspauldingcode/SystemSettings2/issues/22) · [GG #80](https://github.com/aspauldingcode/SystemSettings2/issues/80) | 10 verified | Revalidate enrollment including edges/cancel/failure, rename/delete, password change, all purpose toggles and Watch authorization on supported hardware. | get-smoke |
| `users-groups` — [Users & Groups](docs/re/users-groups.features.json) | 5 / [#23](https://github.com/aspauldingcode/SystemSettings2/issues/23) · [GG #81](https://github.com/aspauldingcode/SystemSettings2/issues/81) | 1 crate, 11 slint | Prove full user/group CRUD, roles, password/reset flows, automatic-login/FileVault constraints and all avatar editors; Memoji save remains unfinished. | pane |
| `internet-accounts` — [Internet Accounts](docs/re/internet-accounts.features.json) | 6 / [#27](https://github.com/aspauldingcode/SystemSettings2/issues/27) · [GG #82](https://github.com/aspauldingcode/SystemSettings2/issues/82) | 1 verified | Provider sign-in, add/remove accounts, service toggles, credentials and error/re-authentication flows. | pane |
| `game-center` — [Game Center](docs/re/game-center.features.json) | 6 / [#28](https://github.com/aspauldingcode/SystemSettings2/issues/28) · [GG #83](https://github.com/aspauldingcode/SystemSettings2/issues/83) | 1 verified | Sign-in/out, profile, friends, discovery, privacy and invitations. | pane |
| `icloud` — [iCloud](docs/re/icloud.features.json) | 6 / [#24](https://github.com/aspauldingcode/SystemSettings2/issues/24) · [GG #84](https://github.com/aspauldingcode/SystemSettings2/issues/84) | 4 verified | All app dataclasses, storage plans/management, Drive, Photos, passwords/keychain, Private Relay, Hide My Email, recovery and protection controls. | not captured |
| `wallet` — [Wallet & Apple Pay](docs/re/wallet.features.json) | 6 / [#29](https://github.com/aspauldingcode/SystemSettings2/issues/29) · [GG #85](https://github.com/aspauldingcode/SystemSettings2/issues/85) | 1 verified | Card add/remove, default card, billing/shipping, transaction details and payment authorization. | pane |
| `passwords` — [AutoFill & Passwords](docs/re/passwords.features.json) | 8 / [#26](https://github.com/aspauldingcode/SystemSettings2/issues/26) · [GG #86](https://github.com/aspauldingcode/SystemSettings2/issues/86) | 4 verified, 1 identified | AutoFill master/from + Delete After Use trapped to Safari container + OTP prefs; Set Up Codes In GET-only. | partial |
| `headphones` — [Headphones](docs/re/headphones.features.json) | 7 / [#30](https://github.com/aspauldingcode/SystemSettings2/issues/30) · [GG #87](https://github.com/aspauldingcode/SystemSettings2/issues/87) | 1 verified | Model-specific listening modes, controls, spatial audio, microphone, accessibility, battery and device management. | → General |
| `keyboard` — [Keyboard](docs/re/keyboard.features.json) | 7 / [#31](https://github.com/aspauldingcode/SystemSettings2/issues/31) · [GG #88](https://github.com/aspauldingcode/SystemSettings2/issues/88) | 22 verified | Input Sources CRUD/order, replacements, Dictation options, all shortcuts/remaps, persistent modifier keys and device-specific function keys. | partial |
| `mouse` — [Mouse](docs/re/mouse.features.json) | 7 / [#32](https://github.com/aspauldingcode/SystemSettings2/issues/32) · [GG #89](https://github.com/aspauldingcode/SystemSettings2/issues/89) | 3 verified | All hardware-specific buttons, gestures, scrolling, speed and advanced settings beyond the three recorded controls. | not captured |
| `trackpad` — [Trackpad](docs/re/trackpad.features.json) | 7 / [#33](https://github.com/aspauldingcode/SystemSettings2/issues/33) · [GG #90](https://github.com/aspauldingcode/SystemSettings2/issues/90) | 18 verified | All tabs and gestures, force/quiet click hardware support, tutorials and cross-links to accessibility dragging. | pane |
| `game-controllers` — [Game Controllers](docs/re/game-controllers.features.json) | 7 / [#34](https://github.com/aspauldingcode/SystemSettings2/issues/34) · [GG #91](https://github.com/aspauldingcode/SystemSettings2/issues/91) | 1 verified | Pairing, controller profiles, button remapping, per-game overrides and hardware variants. | not captured |
| `cds-dvds` — [CDs & DVDs](docs/re/cds-dvds.features.json) | 7 / [#35](https://github.com/aspauldingcode/SystemSettings2/issues/35) · [GG #92](https://github.com/aspauldingcode/SystemSettings2/issues/92) | 1 verified | Insertion actions for every media type; connected-drive conditions. | → General |
| `printers` — [Printers & Scanners](docs/re/printers.features.json) | 7 / [#36](https://github.com/aspauldingcode/SystemSettings2/issues/36) · [GG #93](https://github.com/aspauldingcode/SystemSettings2/issues/93) | 5 slint | Physical-device proof; discovery/add/remove, drivers, queues, options/supplies, scanning and sharing. | pane |
| `home` — [Home](docs/re/home.features.json) | 9 / [#53](https://github.com/aspauldingcode/SystemSettings2/issues/53) · [GG #94](https://github.com/aspauldingcode/SystemSettings2/issues/94) | 2 verified | Per-app Home access, home/hub states and all conditional controls. | not captured |
| `about` — [About](docs/re/about.features.json) | 8 / [#37](https://github.com/aspauldingcode/SystemSettings2/issues/37) · [GG #95](https://github.com/aspauldingcode/SystemSettings2/issues/95) | 5 verified | Computer-name changes, hardware/software/storage/display details and all linked destinations. | pane |
| `software-update` — [Software Update](docs/re/software-update.features.json) | 8 / [#38](https://github.com/aspauldingcode/SystemSettings2/issues/38) · [GG #96](https://github.com/aspauldingcode/SystemSettings2/issues/96) | 2 verified | Check/download/install, automatic-update options, beta channels, progress, restart and failure/cancel states; installer write withheld. | pane |
| `storage` — [Storage](docs/re/storage.features.json) | 8 / [#39](https://github.com/aspauldingcode/SystemSettings2/issues/39) · [GG #97](https://github.com/aspauldingcode/SystemSettings2/issues/97) | 3 verified, 4 unimplemented | Volume header and two recommendation settings verified; category sizes, capacity bar, detail sheets and Store in iCloud remain open. | pane |
| `coverage` — [AppleCare & Warranty](docs/re/coverage.features.json) | 8 / [#42](https://github.com/aspauldingcode/SystemSettings2/issues/42) · [GG #98](https://github.com/aspauldingcode/SystemSettings2/issues/98) | 1 verified | Coverage details for this Mac and associated devices; eligibility and external support actions. | pane |
| `airdrop-handoff` — [AirDrop & Handoff](docs/re/airdrop-handoff.features.json) | 8 / [#40](https://github.com/aspauldingcode/SystemSettings2/issues/40) · [GG #99](https://github.com/aspauldingcode/SystemSettings2/issues/99) | 2 identified, 2 verified | AirDrop writes, Continuity options, iPhone widgets, AirPlay Receiver authorization, audience/password and related device conditions. | partial |
| `date-time` — [Date & Time](docs/re/date-time.features.json) | 8 / [#44](https://github.com/aspauldingcode/SystemSettings2/issues/44) · [GG #100](https://github.com/aspauldingcode/SystemSettings2/issues/100) | 4 verified | Automatic/manual time, server, timezone, location-driven timezone and clock display options. | store-proven |
| `language-region` — [Language & Region](docs/re/language-region.features.json) | 8 / [#43](https://github.com/aspauldingcode/SystemSettings2/issues/43) · [GG #101](https://github.com/aspauldingcode/SystemSettings2/issues/101) | 8 verified | Preferred-language CRUD/order, region, per-app languages, all formats and restart prompts. | store-proven |
| `login-items` — [Login Items & Extensions](docs/re/login-items.features.json) | 8 / [#41](https://github.com/aspauldingcode/SystemSettings2/issues/41) · [GG #102](https://github.com/aspauldingcode/SystemSettings2/issues/102) | 1 identified, 1 verified | Open-at-login add/remove, background-item toggles, all extension categories and entitled BTMManager path. | get-proven |
| `sharing` — [Sharing](docs/re/sharing.features.json) | 8 / [#45](https://github.com/aspauldingcode/SystemSettings2/issues/45) · [GG #103](https://github.com/aspauldingcode/SystemSettings2/issues/103) | 17 read, 1 partial, 7 unimplemented, 2 identified | Guest sharing and Library Name are read-only: their former plist writes left the live sheet unchanged on 26B131. Authorized service-backed writes remain unverified. Internet from/to GET. | pane |
| `startup-disk` — [Startup Disk](docs/re/startup-disk.features.json) | 8 / [#48](https://github.com/aspauldingcode/SystemSettings2/issues/48) · [GG #104](https://github.com/aspauldingcode/SystemSettings2/issues/104) | 2 verified | Bootable-volume enumeration, authenticated selection, restart and recovery constraints; bless write withheld. | pane |
| `time-machine` — [Time Machine](docs/re/time-machine.features.json) | 8 / [#46](https://github.com/aspauldingcode/SystemSettings2/issues/46) · [GG #105](https://github.com/aspauldingcode/SystemSettings2/issues/105) | 2 verified | Destination add/remove, encryption, scheduling, exclusions, backup lifecycle and restore handoffs; writes withheld. | pane |
| `profiles` — [Device Management](docs/re/profiles.features.json) | 8 / [#49](https://github.com/aspauldingcode/SystemSettings2/issues/49) · [GG #106](https://github.com/aspauldingcode/SystemSettings2/issues/106) | 1 verified | Profile details, installation/removal/enrollment, restrictions and managed/read-only states; empty inventory is not completion. | pane |
| `transfer-reset` — [Transfer or Reset](docs/re/transfer-reset.features.json) | 8 / [#47](https://github.com/aspauldingcode/SystemSettings2/issues/47) · [GG #107](https://github.com/aspauldingcode/SystemSettings2/issues/107) | 1 verified | Migration and Erase All Content and Settings workflows, authorization, preflight and destructive-action validation on disposable systems. | pane |

## Privacy & Security: full replacement checklist

Existing evidence: [Rust backend](crates/system-settings-core/src/privacy.rs), [catalog](crates/system-settings-core/src/catalog.rs), [Slint client](src/main.rs), [RE notes](docs/re/privacy.md). The backend has user/system TCC inventory, generic `grant:`/`add:` operations, deny/revoke, URL parsing and security actions. Slint renders permission groups and app controls. **These are implemented paths, not proof every category works.** The recorded camera probe inserted a database row but did not appear in Apple Settings because the stub was not LaunchServices-visible.

Golden Gate builds this pane from `loadVisibleTCCServices()` and a per-category descriptor (`hasPicker`, `hideControl`, `controlType`, `detailsButtonAlwaysEnabled`, `itemAtPath`, …), not from a generic allow/deny matrix. Current-build Swift paths, TCC keys, FileVault/Lockdown/Sensitive-Content symbols and the decompilation wall are recorded in [Golden Gate current-build evidence](docs/re/privacy.md#golden-gate-current-build-evidence-2026-11-30). That names the model; it does not yet prove any category's runtime behavior.

The 2026-12-03 native AX inventory captured 30 of 40 candidate nested destinations without changing settings; app/account names and grant-state values are redacted in the snapshots. The live base pane also shows **Device Control and Data Access**, a row absent from the earlier static list. Its nested controls and store are not yet mapped, and its acceptance issue is not yet allocated; the dashboard retains 42 tracked items until that scope is registered. Static catalog strings expose a separate `Device Connections` pairing view, but do not link it to the observed category. See the [inventory manifest](docs/re/privacy-inventory.json) for captured, unresolved and pending rows; `Allow applications from` is a popup control. This is discovery evidence, not acceptance credit.

The required Rust surface — category state, client identity, grant/deny/reset/remove, pickers, scopes, authorization, request lifecycle and managed overrides — is specified in the [Privacy & Security API contract](docs/re/privacy-api-contract.md). Grant, deny, **reset** (ask next time, row kept) and **remove** (row deleted) are now distinct crate operations with catalog/ss2 keys and a Slint `on / off / ask / remove` menu; per-app detail-sheet parity is still open. `TCCServiceList.plist` on Golden Gate ships **28 rows**. Two are not TCC and now have their own stores — Analytics & Improvements (`DiagnosticMessagesHistory.plist`) and Apple Advertising (`com.apple.AdLib`) — Location Services is `locationd`, not a TCC service, and Location Access Report is still a read-only lead.

Each category below needs independent Rust / Slint / Golden Gate acceptance. `P/P/—` means partial generic backend and UI present, no current-build acceptance. `—/—/—` means no implementation evidence established in this audit. Exact Golden Gate labels and category presence remain inventory work.

| ID | Category / subtree | Rust / Slint / accepted | Remaining acceptance work |
| --- | --- | --- | --- |
| [PS-01](https://github.com/aspauldingcode/SystemSettings2/issues/108) | Location Services | P/P/P | Not TCC: `locationd` `clients.plist` per-app `Authorized` (true Allow / missing Ask / false Never) plus the ByHost master switch. Crate reads/writes both, verifies the master through `CLLocationManager` and proves Settings two-way. System Services detail, history and the Add picker identity check remain open. |
| [PS-02](https://github.com/aspauldingcode/SystemSettings2/issues/109) | Contacts | P/P/— | All authorization levels, limited-selection editor and changes to the allowed contacts set. |
| [PS-03](https://github.com/aspauldingcode/SystemSettings2/issues/110) | Calendars | P/P/— | All access levels including write-only/full access where present; correct service/schema for this OS. |
| [PS-04](https://github.com/aspauldingcode/SystemSettings2/issues/111) | Reminders | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-05](https://github.com/aspauldingcode/SystemSettings2/issues/112) | Photos | P/P/— | Full, limited and add-only authorization, selected-library items and selection editing. |
| [PS-06](https://github.com/aspauldingcode/SystemSettings2/issues/113) | Bluetooth | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-07](https://github.com/aspauldingcode/SystemSettings2/issues/114) | Local Network | P/P/— | Verify owning daemon and real network access after grant/deny; alias presence alone proves nothing. |
| [PS-08](https://github.com/aspauldingcode/SystemSettings2/issues/115) | Microphone | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-09](https://github.com/aspauldingcode/SystemSettings2/issues/116) | Camera | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-10](https://github.com/aspauldingcode/SystemSettings2/issues/117) | Motion & Fitness | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-11](https://github.com/aspauldingcode/SystemSettings2/issues/118) | Home | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-12](https://github.com/aspauldingcode/SystemSettings2/issues/119) | Speech Recognition | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-13](https://github.com/aspauldingcode/SystemSettings2/issues/120) | Media & Apple Music | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-14](https://github.com/aspauldingcode/SystemSettings2/issues/121) | Files & Folders | P/P/— | Separate Desktop, Documents, Downloads, network and removable volumes per app; retain each scope. Golden Gate's combined category also covers `SystemPolicyAppData` ("other app data"), now filed under this group with an **App Data** scope; `FileProviderDomain` stays a lead. |
| [PS-15](https://github.com/aspauldingcode/SystemSettings2/issues/122) | Full Disk Access | P/P/— | Authenticated add/remove/toggle, binary and bundle clients, actual protected-file access and relaunch. |
| [PS-16](https://github.com/aspauldingcode/SystemSettings2/issues/123) | Focus | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-17](https://github.com/aspauldingcode/SystemSettings2/issues/124) | Device Control and Data Access | P/P/— | Golden Gate draws the Accessibility privacy category as **Device Control and Data Access** (`Localizable.loctable` key `ACCESSIBILITY`, `TCCServiceAccessibility`), while the AX navigator stays `Device Control and Data Access_Navigator` and the URL token stays `Privacy_Accessibility`. The crate group, `ss2 route` and Slint now use the live title; services are `kTCCServiceAccessibility` + `kTCCServicePostEvent`. Trusted-client state, add/remove, event-control behavior and privilege boundary remain open. |
| [PS-18](https://github.com/aspauldingcode/SystemSettings2/issues/125) | Input Monitoring | P/P/— | Monitoring versus event posting scopes and real input access after restart. |
| [PS-19](https://github.com/aspauldingcode/SystemSettings2/issues/126) | Remote Desktop | P/P/— | Actual remote screen/audio access and relationship to remote management controls. |
| [PS-20](https://github.com/aspauldingcode/SystemSettings2/issues/127) | Screen & System Audio Recording | P/P/— | Screen-plus-audio versus audio-only, any temporary/persistent choices, reminders and relaunch behavior. |
| [PS-21](https://github.com/aspauldingcode/SystemSettings2/issues/128) | Passkeys Access for Web Browsers | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-22](https://github.com/aspauldingcode/SystemSettings2/issues/129) | Automation | P/P/— | Rows are sender→target pairs in the per-user TCC database. Golden Gate moved that database into a `ProtectedSystem/<uuid>` container (the legacy `$HOME` path is gone and `REG.db` still lists it), so the crate resolves the container owned by `getuid()` and never hardcodes a user. Settings writes `client` = sender (bundle id type 0, absolute path type 1), `indirect_object_identifier` = controlled bundle id type 0, plus the target's requirement in `indirect_object_code_identity`; a row without that identity is silently dropped by the privacy appex. `privacy::automation_grant` / `reset_automation_grant` / `remove_automation_grant` write that pair, `TccGrant::automation_visible` mirrors the pane filter, and `ss2` prints `automation:<sender>:<target>` with `on`/`off`/`ask`/`remove`. Live both ways: a Settings switch wrote `auth_value` 0 and `ss2` wrote 2 back into the live switch; inserting `Terminal → Calculator`/`Finder` added a tenth group to the pane and removing both restored 9 groups / 219 rows. Enforcement is proven too: setting `OpenCode → System Events` off made `osascript` fail `-1743 Not authorized to send Apple events`, and setting it on made the same command succeed; TCC attributes the event to the responsible GUI app, so a shell row does not stand in for it. |
| [PS-23](https://github.com/aspauldingcode/SystemSettings2/issues/130) | App Management | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-24](https://github.com/aspauldingcode/SystemSettings2/issues/131) | Developer Tools | P/P/— | Inventory every option; prove app identity, allow/deny/reset/remove where supported, authorization, actual app behavior and Slint errors/cancel. |
| [PS-25](https://github.com/aspauldingcode/SystemSettings2/issues/132) | Paste from Other Apps | P/P/— | Every permission choice including prompt behavior where present; do not flatten multi-state choices to bool. |
| [PS-26](https://github.com/aspauldingcode/SystemSettings2/issues/133) | Location System Services | P/P/— | The sheet's nine toggles plus the Control Center location-icon option are catalogued in the crate with their Settings English labels and AX identifiers; `ss2 get privacy` exposes `location-system-services` and one `location-system-service:<slug>=settings-only` row each, and Slint renders the same read-only group. The store layer is separate: `location-system-clients` counts the 16 `isSystemService` entries and `location-system-client:<key>` reports their `Authorized` tri-state as a diagnostic only. Every write is `Unsupported` because the switch state lives in `locationd`'s gating map and each press raises the administrator password sheet. |
| [PS-27](https://github.com/aspauldingcode/SystemSettings2/issues/134) | Analytics & Improvements | P/P/P | Four of five rows are read/write in `privacy.rs`: `AutoSubmit` + `ThirdPartyDataSubmit` (`DiagnosticMessagesHistory.plist`), `Siri Data Sharing Opt-In Status` (`1` on/`2` off) and `AXSAudioDonationSiriImprovementEnabled` (`1`/`0`). A new read-only `ss2-crread` helper calls the authoritative `CrashReporterSupport` API: `CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled` and `CRAutoSubmitPreferenceIsLocked`; `privacy::DiagnosticsStatus` prefers those values and `analytics-managed` exposes the profile lock, with the Slint hint saying the switch is managed. A crate plist write is immediately observed by `CRIsAutoSubmitEnabled` (proven on/off, baseline restored), so `CRSetIsAutoSubmitEnabled` is not needed — and is not exported on this OS. Share iCloud Analytics remains account-scoped. |
| [PS-28](https://github.com/aspauldingcode/SystemSettings2/issues/135) | Apple Advertising | P/P/P | `com.apple.AdLib allowApplePersonalizedAdvertising` read/write, and a direct write is observed by the private `ADTrackingTransparency` model Settings asks. A new read-only `ss2-adread` helper exposes `shouldShowPersonalizedAdsToggle`, `personalizedAdsAvailable`, `personalizedAdsSwitchEnabled` and the disabled reason; on this host the toggle is hidden (`visible=off`) because consent is unacknowledged (`ack 0 < latest 1`), so Slint now shows the row only when it is visible. `setPersonalizedAds:` from an ad-hoc process did not commit, so the service write path, info sheet and live Settings proof remain open. |
| [PS-29](https://github.com/aspauldingcode/SystemSettings2/issues/136) | Sensitive Content Warning | P/—/— | It is Screen Time **Communication Safety**, not TCC. A new read-only `ss2-cssread` helper asks `NudityDetectionPreferencesHelper` in the private `CommunicationSafetySettingsUI` framework for the row label, feature/row visibility, on/off label and per-bundle availability; `privacy::SensitiveContentStatus`, `ss2 get privacy sensitive-content-*` and a Slint row gated on visibility use it. Live host: row visible, label “Sensitive Content Warning”, state off, only Messages available, matching `communication-safety=off` from Screen Time. Writes still share the AMFI-restricted Screen Time entitlement; reporting and live Settings capture remain open. |
| [PS-30](https://github.com/aspauldingcode/SystemSettings2/issues/137) | Security: application execution | P/P/P | `ss2-gkread` reads the same `SecAssessmentControl` SPI as the Settings popup (`ui-status`, `ui-get-devid`, `ui-get-notarized` → App Store / App Store & Known Developers / Anywhere), and `ss2 get privacy` exposes the detail. All non-interactive writes are authorization-gated (`errKCAuthFailed`, `SPErrorDomain 4`, or “confirmed in System Settings”); write parity remains open. |
| [PS-31](https://github.com/aspauldingcode/SystemSettings2/issues/138) | FileVault | P/P/P | `fdesetup status -verbose` is parsed into `FileVaultStatus`: five states (including the `off-pending-enable`, `on-pending-restart` and `off-pending-revert` transitions the old substring check collapsed), deferred-enablement user, encryption/decryption progress, and `supportsauthrestart`. `ss2 get privacy filevault-*` prints the detail and Slint hints it. The FileVault-enabled user list is read too: `privacy::filevault_users()` parses root-only `fdesetup list` (`name,uuid`) through `sudo -n`, exposes `filevault-users` and `filevault-user:<name>` (GUID), and Slint lists the names/UUIDs. Live host: three users. Enable/disable (privileged disk op), recovery-key/recovery-user mutation and authenticated restart execution remain open. |
| [PS-32](https://github.com/aspauldingcode/SystemSettings2/issues/139) | Lockdown Mode | P/—/— | A new read-only `ss2-ldread` helper asks `LockdownModeManager.shared` for `enabled`, `enabledInAccount`, `threatNotificationDate` and the exempt-contact query; `ss2 get privacy` now prefers the manager and prints `lockdown-enabled-in-account`, `lockdown-threat-notification-date`, `lockdown-exemptions` and `lockdown-exemptions-error`, with the Slint row hinting the same. Live host: off/off, no threat date, exemptions refused with `lockdownModeDisabled`. Full activation/deactivation (restart), exempt-contact mutation (entitlement-gated) and effective system behavior remain open. |
| [PS-33](https://github.com/aspauldingcode/SystemSettings2/issues/140) | Accessories / external devices | R/—/— | The pane's rows are backed by `HIDRMDeviceState` on each `IOHIDDevice` in the IORegistry. `privacy::Accessory` / `privacy::accessories()` read `ioreg -a`, collapse usage interfaces by product/vendor/product/location, and expose `approved = state == "Allowed"`; `ss2 get privacy accessories` / `accessory:<slug>` and Slint show them read-only. The pane's controls and every disabled reason were extracted from `InputAccessoriesSettings`/`AccessoryAccess` resources ("Ask for new input accessories", "Always allow", SEB/hardware/password/external-volume/Setup Assistant/global-switch reasons, profile-managed). Live host: four `Allowed` rows (built-in keyboard/trackpad, Headset, `als`, `wakehint`). Approval/denial is entitlement-gated through the `com.apple.private.accessory-access` XPC service in `accessoryaccessd`; `InputAccessoriesSettings` is Swift-only (no ObjC selectors) and `hidutil property --get HIDRM_PolicyEnabled` returns `(null)`. A non-built-in row needs external hardware. |
| [PS-34](https://github.com/aspauldingcode/SystemSettings2/issues/141) | System software / extensions approval | Partial | `/Library/SystemExtensions/db.plist` read: `identifier`, `teamID`, version, `categories`, `originPath`, `state`; crate `privacy::system_extensions()` returns `SystemExtensionsStatus` with the extensions plus top-level `developerMode`, `rebootRequired` and `extensionPolicies`. The `state` vocabulary is taken from `sysextd`: `activated_enabled` is `enabled`, `activated_waiting_for_user` is `pending_approval`, and `*_on_reboot` is `restart_required`. `ss2 get privacy system-extensions`, `system-extensions-pending`, `-developer-mode`, `-reboot-required`, `-policies` and `system-extension:<id>` print the rows (live: one enabled GlobalProtect extension, pending `0`, developer mode off, no reboot). Slint shows the same read-only rows. Approval/denial mutation and recovery requirements live in General → Login Items & Extensions and remain open. |
| [PS-35](https://github.com/aspauldingcode/SystemSettings2/issues/142) | Advanced security options | P/—/— | Advanced sheet mapped and read: `AutoLogOut.swift` → `com.apple.autologout` `AutoLogOutDelay`, read as `privacy::auto_logout` with loginwindow's `>= 150` second rule; `PreferencesLock.swift` → the eight `system.preferences*` authorizationdb rights, read as `privacy::preferences_lock` (no `sudo`); `SecureToken.swift` → `sysadminctl -secureTokenStatus <user>`, read as `privacy::secure_token` / `current_secure_token` (the answer is on stderr, not stdout), exposed as `secure-token` / `secure-token-user`. Live host: auto-logout off/0, preferences lock on with 8 readable rights, `secure-token=on`. The `class=allow` authorizationdb write and Secure Token enable/disable remain open (administrator password / entitled ADM helper). |
| [PS-36](https://github.com/aspauldingcode/SystemSettings2/issues/143) | Firewall (cross-link Network) | Partial | The global toggle and every Options control read correctly and round-trip through `network::apply_field`: stealth (its read tested `enabled`, but `socketfilterfw` prints `on`/`off`), block-all (prints `blocking all`/`disabled`, not `enabled`), both signed-software flags (one `--getallowsigned` call; there is no `--getallowsignedapp` query), per-app incoming (`--blockapp`/`--unblockapp`, public `off` = blocked) and add/remove. `ss2 get network` exposes each rule and `firewall-app-incoming:<path>`. Global off→on→off and every Options write were verified against the OS flag and restored. Writes use passwordless `sudo -n`; parity with Settings' authenticated sheet and the no-sudo error path remain open. |
| [PS-37](https://github.com/aspauldingcode/SystemSettings2/issues/144) | Permission request lifecycle | Partial | `TccGrant` classifies `auth_value` (`0` denied, `1` undetermined, `2` allowed, `3` limited) and `privacy::pending` returns only undecided rows; a host with 47 recorded denials now reports `pending=0 denied=47 limited=0` instead of `pending=47`. URL routing is implemented: `privacy::route_url` maps Apple `Privacy_*` and `ss2://privacy` links to a `PrivacyRoute { page, group, service, client, anchor }`, accepts case/separator variants, preserves the ss2 client, covers every permission group (unit-tested), and `ss2 route` prints the destination; Slint selects the group or named client row at launch (delivery to an already-running instance remains open). TCC mutations now post `com.apple.tcc.access.changed` after the `tccd` reload, the same notify name `tccd` publishes. Live prompting and a synchronous prompt reply remain tccd's `TCCAccessRequest` path; Settings writes through its entitled `TCCAccessSetForPath` API, and the same call from an ad-hoc probe returned `false` without writing. |
| [PS-38](https://github.com/aspauldingcode/SystemSettings2/issues/145) | Permission backend correctness | Partial | Every write runs `PRAGMA user_version` and `PRAGMA table_info(access)` first and is refused if `service`, `client`, `client_type` or `auth_value` is missing. Snapshots now go through SQLite's online backup API (`.timeout` + `.backup`) instead of `fs::copy`, must pass `PRAGMA integrity_check`, and a failed snapshot aborts the write. The WAL unit test holds a live writer open; a live grant/remove round-trip produced pre-write and pre-removal snapshots with `integrity_check = ok`, and `HOME=/dev/null` refused the write. `ss2 get privacy tcc-backup[-integrity|-journal-mode]` reports the newest snapshot (host: `journal_mode = delete`). Code-requirement identity is now read: `TccGrant.code_requirement` carries `access.csreq`, and `code_requirement_state` decodes it with `csreq -t` and compares it to `codesign -d -r-` (`match`/`stale`/`unpinned`/`unknown`); ad-hoc `# designated =>` requirements are parsed, so those clients are no longer stored with a NULL blob. Host: 83/86 grants pinned, Xcode/helper `match`, a re-signed probe `stale`, and a fresh grant of it stored a blob and `match`ed. `tcc-csreq`, `tcc-csreq-missing` and `tcc-csreq:<service>:<client>` expose it. Batch verification is now explicit: `code_requirement_report()` / `ss2 get privacy tcc-csreq-report` checks every user and system grant in one pass and prints `tcc-csreq-match`, `tcc-csreq-stale`, `tcc-csreq-unpinned`, `tcc-csreq-unknown` plus each stale/unknown row. Live: 86 grants → 40 match, 2 stale (`org.prismlauncher.PrismLauncher` Full Disk Access, `dev.shoji.ShojiCaptureWindow` Screen Recording), 3 unpinned and 41 unknown (mostly uninstalled clients and vanished `/nix/store` paths). `restore_backup` / `ss2 set privacy tcc-restore <path>` restores only ss2 snapshots (canonical path check), requires a matching `user_version`, snapshots the live database first, runs `.restore` under `sudo -n`, then `quick_check` and a `tccd` reload; a live 86-row pre-grant snapshot restored a 87-row grant back to 86 with Xcode's grants intact. Every mutation now appends `PRAGMA wal_checkpoint(TRUNCATE)` in the same `sqlite3` invocation (a no-op on this host's rollback journal), so a WAL-backed TCC database does not leave committed pages behind; a unit test holds a live WAL writer open and asserts the sidecar truncates to zero. Live grant/remove of `/tmp/SS2CheckpointProbe` went 86→87→86. Prompt parity, a policy for unpinned rows, limited-state parity and cache invalidation remain open. |
| [PS-39](https://github.com/aspauldingcode/SystemSettings2/issues/146) | Managed / restricted permissions | P/—/— | `privacy::ManagedStatus` reads the appex's own signals: `CFPreferencesAppValueIsForced` on `com.apple.applicationaccess` (`allowDiagnosticSubmission`, `allowSiriServerLogging`, `allowAppleIntelligenceReport`), `CP_CaspianProfilesAreInstalled`, `CP_ManagedAccessibilityBundleIDs`, `profiles status -type enrollment`, `csr_get_active_config`, and `getpwuid`/`dseditgroup` admin state. `ss2 get privacy` exposes `managed-sip[-config]`, `mdm-enrolled`, `dep-enrolled`, `caspian-profiles`, `managed-accessibility[:<bundle>]`, `privacy-user`, `user-admin` and the three `managed-*` restrictions, and Slint shows them read-only. Writes for a profile-owned analytics/Apple Intelligence control, and Accessibility grants for managed bundles, return `Unsupported` before touching a store. Live host: SIP off (mask 4207), no MDM/DEP/profiles, admin, restrictions `none`; an unmanaged TCC probe still granted/removed. Live profile proof is blocked because Golden Gate's `profiles install` only directs to System Settings; standard-user and SIP-state write parity remain open. |
| [PS-40](https://github.com/aspauldingcode/SystemSettings2/issues/147) | New Golden Gate categories | P/P/— | Location Access Report reads `LocationAccessRecordsAge`; Apple Intelligence Report's **Report Duration** popup is now owned: `com.apple.AppleIntelligenceReport` `reportDuration` (`0` off, `900` 15 minutes, `604800` 7 days), with crate `privacy::apple_intelligence_report`, `ss2` token and Slint cycle row. Crate → Settings renders `Off`/`7 days`; Settings → crate wrote `0` on the confirmed Off sheet and `900` for 15 minutes. Raising the popup to 7 days did not commit without the appex confirmation path. Export Activity and Profiles/extension rows remain open; keep scanning. |
| [PS-41](https://github.com/aspauldingcode/SystemSettings2/issues/155) | Background Security Improvements | P/P/— | Store is `/Library/Preferences/com.apple.SoftwareUpdate.plist` `SplatEnabled`; authorization right `com.apple.SoftwareUpdate.modify-splat-settings` requires root-or-entitled-admin-or-app-specific-admin. Crate `security_improvements`, `ss2` and Slint toggle have two-way store proof. Current `sudo -n` writer does not reproduce Settings' interactive auth. DDM fields `RapidSecurityResponse.Enable`, `EnableRollback`, `AutomaticActions.InstallSecurityUpdate` and enforced-update behavior need runtime mapping, along with the controller call-site, supported auth flow, install/rollback and restart. |
| [PS-42](https://github.com/aspauldingcode/SystemSettings2/issues/156) | Privacy Indicators | P/P/O | SkyLight `SLSGet/SetSuppressPrivacyIndicatorOnExternalDisplays`; persisted as `NSGlobalDomain` `SuppressPrivacyIndicatorOnExternalDisplays` (true = suppression = Settings switch off). Crate `privacy_indicator`, `ss2` token and Slint toggle; crate ↔ SkyLight two-way proven and appex disassembly confirms inversion. Settings hides the row when `SLSAllowPrivacyIndicatorSuppression` is false (no external display on this Mac), so switch parity needs external-display hardware. |

## Existing feature ledger

This preserves **every feature entry in the current repository manifests**, including completed historical slices and unfinished ones. It is a seed, not the final Golden Gate denominator. Historical states are copied verbatim: `verified` = prior claim; `slint` = UI wiring recorded; `crate`/`implemented` = implementation recorded; `identified`/`observed`/`catalogued`/`partial`/`read` retain their limited meaning. Inspect notes before promoting any claim.

Acceptance columns are independent: **R** = full Rust contract accepted, **S** = complete Slint flow accepted, **G** = Golden Gate bidirectional proof. `—` means not audited to that standard, not “no code exists.” Replace with `✓` only with linked evidence. Record legitimate non-applicability with its predicate; absence on one host is not completion.

<details>
<summary>Foundation — 7 historical feature records</summary>

[Source ledger](docs/re/foundation.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `sip` | SIP detect | verified | — | — |
| `prefs-global` | CFPreferences NSGlobalDomain | verified | — | — |
| `prefs-current-host` | CFPreferences current-user current-host | verified | — | — |
| `notify` | Darwin CFNotificationCenter | verified | — | — |
| `cabi` | C ABI dlopen | verified | — | — |
| `hook` | Listener dylib | verified | — | — |
| `proto-nav` | Slint proto crate-backed nav only | verified | — | — |

</details>

<details>
<summary>Apple Account — 14 historical feature records</summary>

[Source ledger](docs/re/apple-account.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `configured` | Signed in | verified | — | — |
| `name` | Name | verified | — | — |
| `email` | Apple Account | verified | — | — |
| `picture` | Picture | verified | — | — |
| `icloud-drive` | iCloud Drive | verified | — | — |
| `news` | News | verified | — | — |
| `optimize-storage` | Optimize Mac Storage | verified | — | — |
| `sign-out` | Sign Out... | verified | — | — |
| `personal-information` | Personal Information | partial | — | — |
| `sign-in-security` | Sign-In & Security | partial | — | — |
| `family` | Family | verified | — | pane |
| `payment-shipping` | Payment & Shipping | verified | — | — |
| `icloud` | iCloud | verified | — | not captured |
| `devices` | Devices | verified | — | — |

</details>

<details>
<summary>Family — 7 historical feature records</summary>

[Source ledger](docs/re/family.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Family | verified | — | — |
| `members` | Family members | verified | — | — |
| `add-member` | Add Member… | catalogued | — | — |
| `recommended` | Recommended for Your Family | catalogued | — | — |
| `subscriptions` | Subscriptions | verified | — | — |
| `purchase-sharing` | Purchase Sharing | verified | — | — |
| `location-sharing` | Location Sharing | catalogued | — | — |

</details>

<details>
<summary>Follow-up — 1 historical feature records</summary>

[Source ledger](docs/re/follow-up.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `items` | Follow-up items | verified | — | — |

</details>

<details>
<summary>Wi-Fi — 101 historical feature records</summary>

[Source ledger](docs/re/wifi.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `power` | Wi-Fi | verified | — | — |
| `network_name` | Current network | verified | — | — |
| `interface` | Wi-Fi interface | verified | — | — |
| `ip_address` | IP address | verified | — | — |
| `router` | Router | verified | — | — |
| `hardware-address` | Hardware Wi-Fi address | verified | — | — |
| `current-security` | Current network security | verified | — | — |
| `signal-strength` | Signal strength | verified | — | — |
| `current-network-details` | Details… | verified | — | — |
| `current-network-auto-join` | Automatically join this network | verified | — | — |
| `current-network-private-address` | Private Wi-Fi address | verified | — | — |
| `current-network-low-data` | Low data mode | verified | — | — |
| `current-network-limit-ip-tracking` | Limit IP address tracking | verified | — | — |
| `details-summary` | Current network summary | verified | — | — |
| `current-network-wifi-address` | Wi-Fi address | verified | — | — |
| `details-sheet-cancel` | Cancel | verified | — | — |
| `details-sheet-ok` | OK | verified | — | — |
| `details-tcp-ip` | TCP/IP | verified | — | — |
| `details-tcp-ipv4-config` | Configure IPv4 | verified | — | — |
| `details-tcp-ipv4-address` | IP address | verified | — | — |
| `details-tcp-subnet-mask` | Subnet mask | verified | — | — |
| `details-tcp-ipv4-router` | Router | verified | — | — |
| `details-tcp-renew-dhcp-lease` | Renew DHCP Lease | verified | — | — |
| `details-tcp-renew-confirmation` | Renewing the DHCP lease will cause any unsaved changes to be lost | verified | — | — |
| `details-tcp-renew-apply` | Apply | verified | — | — |
| `details-tcp-renew-dont-apply` | Don’t Apply | verified | — | — |
| `details-tcp-renew-cancel` | Cancel | verified | — | — |
| `details-tcp-dhcp-client-id` | DHCP client ID (if required) | verified | — | — |
| `details-tcp-ipv6-config` | Configure IPv6 | verified | — | — |
| `details-tcp-ipv6-addresses` | IPv6 address | verified | — | — |
| `details-tcp-ipv6-prefix-length` | Prefix length | verified | — | — |
| `details-tcp-ipv6-router` | IPv6 Router | verified | — | — |
| `details-dns` | DNS | verified | — | — |
| `details-dns-servers` | Encrypted DNS Servers or IP addresses | verified | — | — |
| `details-dns-add-server` | Add DNS server | verified | — | — |
| `details-dns-remove-server` | Remove DNS server | verified | — | — |
| `details-dns-search-domains` | Search Domains | verified | — | — |
| `details-dns-add-search-domain` | Add search domain | verified | — | — |
| `details-dns-remove-search-domain` | Remove search domain | verified | — | — |
| `details-wins` | WINS | verified | — | — |
| `details-wins-netbios-name` | NetBIOS name | verified | — | — |
| `details-wins-workgroup` | Workgroup | verified | — | — |
| `details-wins-servers` | WINS Servers | verified | — | — |
| `details-wins-add-server` | Add WINS server | verified | — | — |
| `details-wins-remove-server` | Remove WINS server | verified | — | — |
| `details-8021x` | 802.1X | verified | — | — |
| `details-8021x-profiles` | 802.1X profiles | verified | — | — |
| `details-proxies` | Proxies | verified | — | — |
| `details-proxy-auto-discovery` | Auto proxy discovery | verified | — | — |
| `details-proxy-auto-config` | Automatic proxy configuration | verified | — | — |
| `details-proxy-auto-config-url` | Proxy configuration file URL | verified | — | — |
| `details-proxy-http` | Web proxy (HTTP) | verified | — | — |
| `details-proxy-http-server` | Web proxy server | verified | — | — |
| `details-proxy-http-port` | Web proxy port | verified | — | — |
| `details-proxy-http-auth` | Web proxy server requires password | verified | — | — |
| `details-proxy-http-username` | Web proxy username | verified | — | — |
| `details-proxy-http-password` | Web proxy password | verified | — | — |
| `details-proxy-https` | Secure web proxy (HTTPS) | verified | — | — |
| `details-proxy-https-server` | Secure web proxy server | verified | — | — |
| `details-proxy-https-port` | Secure web proxy port | verified | — | — |
| `details-proxy-https-auth` | Secure web proxy server requires password | verified | — | — |
| `details-proxy-https-username` | Secure web proxy username | verified | — | — |
| `details-proxy-https-password` | Secure web proxy password | verified | — | — |
| `details-proxy-socks` | SOCKS proxy | verified | — | — |
| `details-proxy-socks-server` | SOCKS proxy server | verified | — | — |
| `details-proxy-socks-port` | SOCKS proxy port | verified | — | — |
| `details-proxy-socks-auth` | SOCKS proxy server requires password | verified | — | — |
| `details-proxy-socks-username` | SOCKS proxy username | verified | — | — |
| `details-proxy-socks-password` | SOCKS proxy password | verified | — | — |
| `details-proxy-exclude-simple` | Exclude simple hostnames | verified | — | — |
| `details-proxy-bypass` | Bypass proxy settings for these hosts & domains | verified | — | — |
| `details-hardware` | Hardware | verified | — | — |
| `details-hardware-configure` | Configure | verified | — | — |
| `details-hardware-mtu` | MTU | verified | — | — |
| `details-hardware-mtu-custom` | Custom MTU | verified | — | — |
| `ask-to-join-networks` | Ask to join networks | verified | — | — |
| `ask-to-join-hotspots` | Ask to join hotspots | verified | — | — |
| `available-networks` | Other Networks | verified | — | — |
| `personal-hotspots` | Personal Hotspots | verified | — | — |
| `join-network` | Join a listed network | verified | — | — |
| `other-network-join` | Other… / Add a Wi-Fi Network Profile | verified | — | — |
| `other-network-name` | Network Name | verified | — | — |
| `other-network-security` | Security | verified | — | — |
| `other-network-account-name` | Username | verified | — | — |
| `other-network-enterprise-mode` | Mode | verified | — | — |
| `other-network-password` | Password | verified | — | — |
| `other-network-show-password` | Show password | verified | — | — |
| `other-network-submit` | OK | verified | — | — |
| `advanced` | Advanced… | verified | — | — |
| `show-legacy-networks-options` | Show legacy networks and options | verified | — | — |
| `require-admin-network-change` | Change networks | verified | — | — |
| `require-admin-power-toggle` | Turn Wi-Fi on or off | verified | — | — |
| `wifi-mac-address` | Wi-Fi MAC address | verified | — | — |
| `networks` | Known Networks | verified | — | — |
| `known-network-row-menu` | Known network row menu | verified | — | — |
| `forget-network` | Forget This Network… / Remove From List | verified | — | — |
| `copy-network-password` | Copy Password | verified | — | — |
| `run-diagnostics` | Run Diagnostics… | verified | — | — |
| `wifi-6e-mode` | Wi-Fi 6E mode | verified | — | — |
| `managed-profile-indicator` | Managed network profile | verified | — | — |
| `lockdown-join-confirmation` | Lockdown Mode join confirmation | verified | — | — |

</details>

<details>
<summary>Bluetooth — 13 historical feature records</summary>

[Source ledger](docs/re/bluetooth.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `power` | Bluetooth | verified | — | — |
| `discoverable` | Discoverable | verified | — | — |
| `controller-address` | Bluetooth address | verified | — | — |
| `controller-chipset` | Chipset | verified | — | — |
| `devices` | My Devices | verified | — | — |
| `device-connect` | Connect | verified | — | — |
| `device-disconnect` | Disconnect | verified | — | — |
| `device-forget` | Forget This Device | verified | — | — |
| `nearby-devices` | Nearby Devices | verified | — | — |
| `serial-ports` | Bluetooth serial ports | verified | — | — |
| `auto-seek-keyboard` | Open Bluetooth setup assistant if no keyboard is detected | verified | — | — |
| `auto-seek-pointing` | Open Bluetooth setup assistant if no mouse or trackpad is detected | verified | — | — |
| `setup-assistant` | Bluetooth Setup Assistant | verified | — | — |

</details>

<details>
<summary>Network — 10 historical feature records</summary>

[Source ledger](docs/re/network.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `network-services` | Network services | verified | — | — |
| `active-interface` | Active network interface | verified | — | — |
| `ipv4-address` | IPv4 address | verified | — | — |
| `default-gateway` | Default router | verified | — | — |
| `firewall` | Firewall | verified | — | — |
| `firewall-stealth` | Stealth mode | verified | — | — |
| `firewall-options` | Options… | verified | — | — |
| `firewall-app-incoming` | Block incoming connections (per app) | verified | — | — |
| `service-enable` | Make service active | verified | — | — |
| `service-details` | Details… | verified | — | — |

</details>

<details>
<summary>VPN — 6 historical feature records</summary>

[Source ledger](docs/re/vpn.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `configurations` | VPN configurations | verified | — | — |
| `connection` | Connect or disconnect VPN | verified | — | — |
| `providers` | Installed NetworkExtension providers | verified | — | — |
| `on-demand` | VPN on Demand | verified | — | — |
| `add-configuration` | Add VPN Configuration… | verified | — | — |
| `about-privacy` | About VPNs & Privacy… | verified | — | — |

</details>

<details>
<summary>Battery — 14 historical feature records</summary>

[Source ledger](docs/re/battery.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `low-power-mode` | Low Power Mode | verified | — | — |
| `charge-status` | Charge status | verified | — | — |
| `battery-health` | Battery Health | verified | — | — |
| `power-nap` | Power Nap | verified | — | — |
| `slightly-dim-display-on-battery` | Slightly dim the display on battery | verified | — | — |
| `prevent-sleep-on-power-adapter` | Prevent automatic sleeping on power adapter when the display is off | verified | — | — |
| `put-hard-disks-to-sleep` | Put hard disks to sleep when possible | verified | — | — |
| `wake-for-network-access` | Wake for network access | verified | — | — |
| `optimize-video-streaming-on-battery` | Optimize video streaming while on battery | observed | — | — |
| `display-sleep` | Turn display off after | verified | — | — |
| `system-sleep` | Prevent automatic sleeping | verified | — | — |
| `optimized-battery-charging` | Optimized Battery Charging | verified | — | — |
| `battery-usage` | Battery usage history | verified | — | — |
| `ups` | UPS | verified | — | — |

</details>

<details>
<summary>Class Progress — 1 historical feature records</summary>

[Source ledger](docs/re/class-progress.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `available` | Class Progress | verified | — | — |

</details>

<details>
<summary>Classroom — 1 historical feature records</summary>

[Source ledger](docs/re/classroom.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Classroom | verified | — | — |

</details>

<details>
<summary>General — 16 historical feature records</summary>

[Source ledger](docs/re/general.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `about` | About (Name / model / chip / memory / serial / macOS) | verified | — | pane |
| `sip` | SIP status | verified | — | — |
| `hosted-about` | About | verified | — | — |
| `hosted-software-update` | Software Update | verified | — | — |
| `hosted-storage` | Storage | verified | — | — |
| `hosted-coverage` | AppleCare & Warranty | verified | — | — |
| `hosted-airdrop` | AirDrop & Continuity | verified | — | — |
| `hosted-autofill` | AutoFill & Passwords | partial | — | — |
| `hosted-date-time` | Date & Time | verified | — | — |
| `hosted-language` | Language & Region | verified | — | — |
| `hosted-login-items` | Login Items & Extensions | verified | — | — |
| `hosted-sharing` | Sharing | verified | — | — |
| `hosted-startup-disk` | Startup Disk | verified | — | — |
| `hosted-time-machine` | Time Machine | verified | — | — |
| `hosted-profiles` | Device Management | verified | — | — |
| `hosted-transfer` | Transfer or Reset | verified | — | — |

</details>

<details>
<summary>Accessibility — 6 historical feature records</summary>

[Source ledger](docs/re/accessibility.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `voiceover` | voiceover | verified | — | — |
| `grayscale` | grayscale | verified | — | — |
| `reduce-transparency` | reduce-transparency | verified | — | — |
| `reduce-motion` | reduce-motion | verified | — | — |
| `increase-contrast` | increase-contrast | verified | — | — |
| `nested-trees` | nested-trees | verified | — | — |

</details>

Accessibility source audit (2026-12-30): the crate launches VoiceOver only from
an explicit `voiceover=on` apply; invalid values are rejected before any write
or launch. A repository-wide search found no script or CLI invocation, but it
cannot identify runtime UI events or a system keyboard shortcut. No host state
was changed. See [the evidence note](docs/re/accessibility.md#voiceover-activation-path-source-audit-2026-12-30).

<details>
<summary>Appearance — 12 verified and 1 partial feature record</summary>

[Source ledger](docs/re/appearance.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `theme` | Appearance Light / Dark / Auto | verified | — | — |
| `liquid-glass` | Liquid Glass Clear / Tinted | verified | — | — |
| `accent` | Accent color | verified | — | — |
| `highlight` | Text highlight color | partial | — | — |
| `icon-style` | Icon & widget style | verified | — | — |
| `icon-theme` | Icon theme Light / Dark / Auto | verified | — | — |
| `icon-tint` | Icon, widget & folder color | verified | — | — |
| `sidebar` | Sidebar icon size | verified | — | — |
| `wallpaper-tint` | Tint window background with wallpaper color | verified | — | — |
| `scroll-bars` | Show scroll bars | verified | — | — |
| `scroll-click` | Click in the scroll bar to | verified | — | — |
| `accessibility-settings-link` | More in Accessibility Settings… | verified | — | — |
| `liquid-glass-tint-amount` | Liquid Glass Tint Amount | verified | — | — |

</details>

<details>
<summary>Apple Intelligence & Siri — 10 historical feature records</summary>

[Source ledger](docs/re/siri.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `apple-intelligence` | Turn on Apple Intelligence | crate | — | — |
| `assistant-enabled` | Siri | verified | — | — |
| `listen-for` | Listen for | crate | — | — |
| `keyboard-shortcut` | Keyboard shortcut | identified | — | — |
| `language` | Language | crate | — | — |
| `voice` | Voice | crate | — | — |
| `delete-history` | Delete Siri & Dictation History… | identified | — | — |
| `siri-responses` | Siri responses | crate | — | — |
| `suggestions-privacy` | Siri Suggestions & Privacy… | verified | — | — |
| `chatgpt-extensions` | Extended Apple Intelligence / ChatGPT | identified | — | — |

</details>

<details>
<summary>Desktop & Dock — 15 historical feature records</summary>

[Source ledger](docs/re/desktop-dock.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `size` | Size | verified | — | — |
| `magnification` | Magnification | verified | — | — |
| `orientation` | Dock position on screen | verified | — | — |
| `minimize-effect` | Minimized window animation | verified | — | — |
| `title-bar-double-click` | Window title bar double-click action | verified | — | — |
| `minimize-to-application` | Minimize windows into application icon | verified | — | — |
| `autohide` | Automatically hide and show the Dock | verified | — | — |
| `animate-opening` | Animate opening applications | verified | — | — |
| `show-process-indicators` | Show indicators for open applications | verified | — | — |
| `show-recents` | Show suggested and recent apps in Dock | verified | — | — |
| `tile-margins` | Tiled windows have margins | verified | — | — |
| `tile-option-accelerator` | Hold ⌥ key while dragging windows to tile | verified | — | — |
| `ask-to-keep-changes` | Ask to keep changes when closing documents | verified | — | — |
| `close-windows-when-quitting` | Close windows when quitting an application | verified | — | — |
| `rearrange-spaces` | Automatically rearrange Spaces based on most recent use | verified | — | — |

</details>

<details>
<summary>Displays — 4 historical feature records</summary>

[Source ledger](docs/re/displays.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `name` | name | verified | — | — |
| `resolution` | resolution | verified | — | — |
| `auto-brightness` | auto-brightness | verified | — | — |
| `brightness` | brightness | verified | — | — |

</details>

<details>
<summary>Menu Bar — 5 historical feature records</summary>

[Source ledger](docs/re/menu-bar.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `wifi-visible` | wifi-visible | verified | — | — |
| `battery-visible` | battery-visible | verified | — | — |
| `clock-visible` | clock-visible | verified | — | — |
| `focus-visible` | focus-visible | verified | — | — |
| `visibility-write` | visibility-write | verified | — | — |

</details>

<details>
<summary>Spotlight — 2 historical feature records</summary>

[Source ledger](docs/re/spotlight.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `boot-volume-indexing` | boot-volume-indexing | verified | — | — |
| `index-toggle` | index-toggle | verified | — | — |

</details>

<details>
<summary>Wallpaper — 20 verified + 1 partial feature records</summary>

[Source ledger](docs/re/wallpaper.features.json)

| Feature ID | Control | Feature state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `all-spaces` | Show on all Spaces | verified | — | — |
| `placement` | Style / Fill Screen | verified | — | — |
| `desktop-image` | Desktop image (current / gallery apply) | verified | — | — |
| `selection` | Wallpaper | verified | — | — |
| `color` | Background color | verified | — | — |
| `shuffle-interval` | Shuffle | verified | — | — |
| `shuffle-randomly` | Randomly | verified | — | — |
| `gradient` | Gradient | verified | — | — |
| `dynamic-style` | Automatic / Light / Dark | verified | — | — |
| `idle-image` | Idle / lock image | verified | — | — |
| `import-photo` | Add Photo… / Choose File… | verified | — | — |
| `saver-delay` | Start Screen Saver… delay | verified | — | — |
| `use-screen-saver` | Use Screen Saver | verified | — | — |
| `saver-mode` | Automatic / Custom screen saver | verified | — | — |
| `clock-large` | Show large clock | verified | — | — |
| `clock-font` | Clock font | verified | — | — |
| `clock-weight` | Weight | verified | — | — |
| `screen-saver-button` | Screen Saver… | verified | — | — |
| `clock-appearance-button` | Clock Appearance… | verified | — | — |
| `sleep-timing-warning` | Display sleep timing warning | verified | — | — |
| `lock-screen-settings-link` | Lock Screen Settings… | partial | — | — |

</details>

<details>
<summary>Notifications — 8 historical feature records</summary>

[Source ledger](docs/re/notifications.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `application-inventory` | Application Notifications | verified | — | — |
| `allow-when-sleeping` | Show notifications when display is sleeping | verified | — | — |
| `allow-when-locked` | Show notifications when screen is locked | verified | — | — |
| `allow-when-mirroring` | Show notifications when mirroring or sharing the display | verified | — | — |
| `summarize-previews` | Summarize notification previews | verified | — | — |
| `content-visibility` | Show previews | verified | — | — |
| `sort-order` | Notification grouping / sort | verified | — | — |
| `per-app-alerts` | Per-app Allow Notifications / Banner style | verified | — | — |

</details>

<details>
<summary>Sound — 14 historical feature records</summary>

[Source ledger](docs/re/sound.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `alert-sound` | Alert sound | implemented | — | — |
| `play-alert` | Play sound | implemented | — | — |
| `alert-volume` | Alert volume | verified | — | — |
| `boot-chime` | Play sound on startup | verified | — | — |
| `ui-effects` | Play user interface sound effects | verified | — | — |
| `volume-feedback` | Play feedback when volume is changed | verified | — | — |
| `output-device` | Output device | implemented | — | — |
| `output-volume` | Output volume | verified | — | — |
| `output-mute` | Mute | verified | — | — |
| `input-device` | Input device | implemented | — | — |
| `input-volume` | Input volume | verified | — | — |
| `alert-device` | Play sound effects through | verified | — | — |
| `output-balance` | Balance | verified | — | — |
| `ambient-noise-reduction` | Ambient noise reduction | verified | — | — |

</details>

<details>
<summary>Focus — 6 historical feature records</summary>

[Source ledger](docs/re/focus.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `mode-inventory` | Focus modes | verified | — | — |
| `active-mode` | Active Focus mode | verified | — | — |
| `share-across-devices` | Share across devices | verified | — | — |
| `focus-status` | Focus status | verified | — | — |
| `add-focus` | Add Focus… | verified | — | — |
| `allowed-people-apps` | Allowed people and apps | verified | — | — |

</details>

<details>
<summary>Screen Time — 10 historical feature records</summary>

[Source ledger](docs/re/screen-time.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `app-website-activity` | App & Website Activity | verified | — | — |
| `share-across-devices` | Share across devices | verified | — | — |
| `lock-settings` | Lock Screen Time Settings | verified | — | — |
| `screen-distance` | Screen Distance | read | — | — |
| `communication-limits` | Communication Limits | read | — | — |
| `communication-safety` | Communication Safety | read | — | — |
| `content-privacy` | Content & Privacy | read | — | — |
| `app-limits` | App Limits | read | — | — |
| `downtime` | Downtime | read | — | — |
| `always-allowed` | Always Allowed | read | — | — |

</details>

<details>
<summary>Lock Screen — 8 historical feature records</summary>

[Source ledger](docs/re/lock-screen.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `start-screen-saver` | Start Screen Saver when inactive | verified | — | — |
| `display-off-on-battery` | Turn display off on battery when inactive | verified | — | — |
| `display-off-on-power-adapter` | Turn display off on power adapter when inactive | verified | — | — |
| `require-password` | Require password after screen saver begins or display is turned off | verified | — | — |
| `guest-enabled` | Allow guests | verified | — | — |
| `clock-font` | Clock font | verified | — | — |
| `clock-weight` | Weight | verified | — | — |
| `clock-large` | Show large clock | verified | — | — |

</details>

<details>
<summary>Privacy & Security — 8 historical feature records</summary>

[Source ledger](docs/re/privacy.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `tcc-user-inventory` | User TCC grants | verified | — | — |
| `tcc-grant` | Allow permission | verified | — | — |
| `tcc-revoke` | Deny permission | verified | — | — |
| `tcc-add-client` | Add app or binary | verified | — | — |
| `permission-request` | Permission request inbox | verified | — | — |
| `full-disk` | Full Disk Access | verified | — | — |
| `gatekeeper-assessments` | App assessment | verified | — | — |
| `gatekeeper-unblock` | Open Anyway / unblock | verified | — | — |

</details>

<details>
<summary>Touch ID & Password — 10 historical feature records</summary>

[Source ledger](docs/re/touch-id.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `password` | Change… | verified | — | — |
| `enroll` | Add Fingerprint | verified | — | — |
| `rename-fingerprint` | Name | verified | — | — |
| `delete-fingerprint` | Remove Fingerprint | verified | — | — |
| `unlock` | Use Touch ID to unlock your Mac | verified | — | — |
| `applepay` | Use Touch ID for Apple Pay | verified | — | — |
| `stores` | Use Touch ID for purchases in iTunes Store, App Store, and Apple Books | verified | — | — |
| `autofill` | Use Touch ID for autofilling passwords | verified | — | — |
| `fast-user-switching` | Use Touch ID for fast user switching | verified | — | — |
| `apple-watch` | Alex's Apple Watch | verified | — | — |

</details>

<details>
<summary>Users & Groups — 12 historical feature records</summary>

[Source ledger](docs/re/users-groups.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `guest` | Allow guests to log in to this computer | slint | — | — |
| `guest-shared-folders` | Allow guest users to connect to shared folders | slint | — | — |
| `automatic-login` | Automatically log in as | slint | — | — |
| `allow-admin` | Allow this user to administer this computer | slint | — | — |
| `full-name` | Full name | slint | — | — |
| `add` | Add User… | slint | — | — |
| `remove` | Delete User… | slint | — | — |
| `picture-suggestion` | Suggestions | slint | — | — |
| `picture-emoji` | Emoji | slint | — | — |
| `picture-monogram` | Monogram | slint | — | — |
| `picture-photos` | Photos | slint | — | — |
| `picture-memoji` | Memoji | crate | — | — |

</details>

<details>
<summary>Internet Accounts — 1 historical feature records</summary>

[Source ledger](docs/re/internet-accounts.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Internet Accounts | verified | — | — |

</details>

<details>
<summary>Game Center — 1 historical feature records</summary>

[Source ledger](docs/re/game-center.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Game Center | verified | — | — |

</details>

<details>
<summary>iCloud — 4 historical feature records</summary>

[Source ledger](docs/re/icloud.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `configured` | iCloud | verified | — | — |
| `icloud-drive` | iCloud Drive | verified | — | — |
| `optimize-storage` | Optimize Mac Storage | verified | — | — |
| `private-relay` | Private Relay | verified | — | — |

</details>

<details>
<summary>Wallet & Apple Pay — 1 historical feature records</summary>

[Source ledger](docs/re/wallet.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Wallet & Apple Pay | verified | — | — |

</details>

<details>
<summary>AutoFill & Passwords — 5 historical feature records</summary>

[Source ledger](docs/re/passwords.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | AutoFill & Passwords | verified | — | — | — |
| `autofill-passwords-passkeys` | AutoFill Passwords and Passkeys | verified | — | — | — |
| `autofill-from-passwords` | AutoFill from | verified | — | — | — |
| `delete-after-use` | Delete After Use | verified | — | — | — |
| `set-up-codes-in` | Set Up Codes In | identified | — | — | — |

</details>

<details>
<summary>Headphones — 1 historical feature records</summary>

[Source ledger](docs/re/headphones.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `off_listening_mode` | OFF_LISTENING_MODE | verified | — | — |

</details>

<details>
<summary>Keyboard — 22 historical feature records</summary>

[Source ledger](docs/re/keyboard.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `key-repeat-rate` | Key repeat rate | verified | — | — |
| `delay-until-repeat` | Delay until repeat | verified | — | — |
| `keyboard-brightness` | Keyboard brightness | verified | — | — |
| `adjust-keyboard-brightness-in-low-light` | Adjust keyboard brightness in low light | verified | — | — |
| `backlight-off-after-inactivity` | Turn keyboard backlight off after inactivity | verified | — | — |
| `press-globe-key-to` | Press 🌐︎ key to | verified | — | — |
| `keyboard-navigation` | Keyboard navigation | verified | — | — |
| `fn-state` | Use F1, F2, etc. keys as standard function keys | verified | — | — |
| `correct-spelling-automatically` | Correct spelling automatically | verified | — | — |
| `capitalize-words-automatically` | Capitalize words automatically | verified | — | — |
| `add-period-with-double-space` | Add period with double-space | verified | — | — |
| `use-smart-quotes-and-dashes` | Use smart quotes and dashes | verified | — | — |
| `show-inline-predictive-text` | Show inline predictive text | verified | — | — |
| `show-input-menu-in-menu-bar` | Show Input menu in menu bar | verified | — | — |
| `automatically-switch-to-documents-input-source` | Automatically switch to a document’s input source | verified | — | — |
| `dictation` | Dictation | verified | — | — |
| `dictation-languages` | Languages | verified | — | — |
| `dictation-shortcut` | Shortcut | verified | — | — |
| `microphone-source` | Microphone source | verified | — | — |
| `shortcuts` | Keyboard Shortcuts… | verified | — | — |
| `modifier-caps-lock` | Caps Lock (⇪) key | verified | — | — |
| `combo` | Shortcut combo | verified | — | — |

</details>

<details>
<summary>Mouse — 3 historical feature records</summary>

[Source ledger](docs/re/mouse.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `tracking-speed` | Tracking speed | verified | — | — |
| `scroll-direction` | Natural scrolling | verified | — | — |
| `secondary-click` | Secondary click | verified | — | — |

</details>

<details>
<summary>Trackpad — 18 historical feature records</summary>

[Source ledger](docs/re/trackpad.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `tracking-speed` | Tracking speed | verified | — | — |
| `click` | Click | verified | — | — |
| `quiet-click` | Quiet Click | verified | — | — |
| `force-click` | Force Click and haptic feedback | verified | — | — |
| `look-up` | Look up & data detectors | verified | — | — |
| `secondary-click` | Secondary click | verified | — | — |
| `tap-to-click` | Tap to click | verified | — | — |
| `natural-scrolling` | Natural scrolling | verified | — | — |
| `zoom-in-or-out` | Zoom in or out | verified | — | — |
| `smart-zoom` | Smart zoom | verified | — | — |
| `rotate` | Rotate | verified | — | — |
| `swipe-between-pages` | Swipe between pages | verified | — | — |
| `swipe-between-full-screen-applications` | Swipe between full-screen applications | verified | — | — |
| `notification-center` | Notification Center | verified | — | — |
| `mission-control` | Mission Control | verified | — | — |
| `app-expose` | App Exposé | verified | — | — |
| `launchpad` | Launchpad | verified | — | — |
| `show-desktop` | Show Desktop | verified | — | — |

</details>

<details>
<summary>Game Controllers — 1 historical feature records</summary>

[Source ledger](docs/re/game-controllers.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Game Controllers | verified | — | — |

</details>

<details>
<summary>CDs & DVDs — 1 historical feature records</summary>

[Source ledger](docs/re/cds-dvds.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `available` | CDs & DVDs | verified | — | — |

</details>

<details>
<summary>Printers & Scanners — 5 historical feature records</summary>

[Source ledger](docs/re/printers.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `default` | Default printer | slint | — | — |
| `sharing` | Printer sharing | slint | — | pane |
| `add` | Add Printer, Scanner, or Fax… | slint | — | — |
| `remove` | Remove Printer… | slint | — | — |
| `share` | Share this printer on the network | slint | — | — |

</details>

<details>
<summary>Home — 2 historical feature records</summary>

[Source ledger](docs/re/home.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `homes` | Homes | verified | — | — |
| `hubs` | Hubs | verified | — | — |

</details>

<details>
<summary>About — 5 historical feature records</summary>

[Source ledger](docs/re/about.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `computer-name` | Name | verified | — | — |
| `chip` | Chip | verified | — | — |
| `memory` | Memory | verified | — | — |
| `serial` | Serial Number | verified | — | — |
| `macos` | macOS | verified | — | — |

</details>

<details>
<summary>Software Update — 2 historical feature records</summary>

[Source ledger](docs/re/software-update.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `recommended` | recommended | verified | — | — |
| `install` | install | verified | — | — |

</details>

<details>
<summary>Storage — 7 historical feature records</summary>

[Source ledger](docs/re/storage.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `volume-header` | Macintosh HD usage line | verified | — | — |
| `recommendation-optimize-storage` | Optimize Storage | verified | — | — |
| `recommendation-empty-trash` | Empty Trash automatically | verified | — | — |
| `recommendation-store-in-icloud` | Store in iCloud | unimplemented | — | — |
| `category-sizes` | Category list sizes | unimplemented | — | — |
| `capacity-bar` | Segmented capacity bar | unimplemented | — | — |
| `category-detail-sheets` | Category info / detail | unimplemented | — | — |

</details>

Storage checkpoint (2027-01-01): `cargo check --locked --workspace` passed on
the local working tree and was rerun after the source change. The pass hardened
helper cancellation and preserved dynamic service row order; no tests or host
Settings actions ran. STM XPC categories still need an entitled or in-process
reader and live parity.

<details>
<summary>AppleCare & Warranty — 1 historical feature records</summary>

[Source ledger](docs/re/coverage.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `warranty` | Coverage | verified | — | — |

</details>

<details>
<summary>AirDrop & Handoff — 4 historical feature records</summary>

[Source ledger](docs/re/airdrop-handoff.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `discoverable` | AirDrop | verified | — | — |
| `handoff` | Allow Handoff between this Mac and your iCloud devices | verified | — | — |
| `iphone-widgets` | iPhone Widgets | identified | — | — |
| `airplay-receiver` | AirPlay Receiver | identified | — | — |

</details>

<details>
<summary>Date & Time — 4 historical feature records</summary>

[Source ledger](docs/re/date-time.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `24-hour-time` | 24-hour time | verified | — | — |
| `timezone` | Time zone | verified | — | — |
| `set-time-automatically` | Set time and date automatically | verified | — | — |
| `set-timezone-automatically` | Set time zone automatically using your current location | verified | — | — |

</details>

<details>
<summary>Language & Region — 8 historical feature records</summary>

[Source ledger](docs/re/language-region.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `temperature` | Temperature | verified | — | — |
| `measurement` | Measurement system | verified | — | — |
| `first-day-of-week` | First day of week | verified | — | — |
| `live-text` | Live Text | verified | — | — |
| `locale` | Region | verified | — | — |
| `languages` | Preferred Languages | verified | — | — |
| `date-format` | Date format | verified | — | — |
| `number-format` | Number format | verified | — | — |

</details>

<details>
<summary>Login Items & Extensions — 2 historical feature records</summary>

[Source ledger](docs/re/login-items.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `open-at-login` | Open at Login | verified | — | — |
| `background` | App Background Activity | identified | — | — |

</details>

<details>
  <summary>Sharing — 27 feature records</summary>

[Source ledger](docs/re/sharing.features.json)

| Feature ID | Control | State | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `computer-name` | Computer Name | read | — | — |
| `local-hostname` | Local Hostname | read | — | — |
| `screen-sharing` | Screen Sharing | read | — | — |
| `screen-sharing-vnc-password` | Screen Sharing · VNC password | unimplemented | — | — |
| `file-sharing` | File Sharing | read | — | — |
| `file-sharing-windows-smb` | File Sharing · Windows SMB | unimplemented | — | — |
| `media-sharing` | Media Sharing | read | — | — |
| `media-sharing-home` | Media Sharing · Home Sharing | read | — | — |
| `media-sharing-guests` | Media Sharing · Guests | read | — | — |
| `media-sharing-photos` | Media Sharing · Photos | partial | — | — |
| `library-name` | Media Sharing · Library Name | read | — | — |
| `printer-sharing` | Printer Sharing | read | — | — |
| `scanner-sharing` | Scanner Sharing | identified | — | — |
| `remote-login` | Remote Login | read | — | — |
| `remote-management` | Remote Management | read | — | — |
| `remote-management-vnc-password` | Remote Management · VNC password | unimplemented | — | — |
| `remote-management-access` | Remote Management · Access | unimplemented | — | — |
| `remote-apple-events` | Remote Application Scripting | read | — | — |
| `bluetooth-sharing` | Bluetooth Sharing | read | — | — |
| `bluetooth-sharing-receive` | Bluetooth Sharing · Receive | unimplemented | — | — |
| `bluetooth-sharing-browse` | Bluetooth Sharing · Browse | unimplemented | — | — |
| `content-caching` | Content Caching | read | — | — |
| `internet-sharing` | Internet Sharing | read | — | — |
| `internet-sharing-from` | Internet Sharing · From | read | — | — |
| `internet-sharing-to` | Internet Sharing · To | read | — | — |
| `dvd-cd-sharing` | DVD or CD Sharing | unimplemented | — | — |
| `service-toggle` | service-toggle (generic) | identified | — | — |

</details>

<details>
<summary>Startup Disk — 2 historical feature records</summary>

[Source ledger](docs/re/startup-disk.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `current` | current | verified | — | — |
| `set-boot` | set-boot | verified | — | — |

</details>

<details>
<summary>Time Machine — 2 historical feature records</summary>

[Source ledger](docs/re/time-machine.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `destinations` | destinations | verified | — | — |
| `add-destination` | add-destination | verified | — | — |

</details>

<details>
<summary>Device Management — 1 historical feature records</summary>

[Source ledger](docs/re/profiles.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `installed` | installed | verified | — | — |

</details>

<details>
<summary>Transfer or Reset — 1 historical feature records</summary>

[Source ledger](docs/re/transfer-reset.features.json)

| Feature ID | Control | Historical state | R | S | G |
| --- | --- | --- | --- | --- | --- |
| `identify` | Transfer or Reset | verified | — | — |

</details>

## Checkpoint validation

Documentation links, all 54 section IDs, all 438 historical feature entries and collapsible-table structure checked on 2026-11-30. GhidraVibe health passed (engine 5.14.2-headless); its MCP `import_file`, `search_strings` and `decompile_function` calls were exercised against the current-build `SecurityPrivacyExtension` slice.

Build gate: `cargo check --workspace` passes on rustc 1.100.1 (LLVM 23.1.5) with the macOS 27.2 SDK, and all native helpers compile, including the new read-only `ss2-locread`. The previous `invalid_runtime_symbol_definitions` stop was a fixed-arity `open` in `native/objc_rt.rs`; it now mirrors libSystem's variadic prototype. `nix build .#ss2-helpers` also passes after replacing nixpkgs `ldid` — which fails to sign on this macOS (assert, exit 1) and was silently ignored by Nix `postFixup` — with ad-hoc `codesign`; `codesign -d` shows the biometric/Screen Time/authorization entitlements and `codesign --verify` passes. Evidence: [Golden Gate build evidence](docs/re/golden-gate-build.md). `nix build .#system-settings` also passes; the wrapped binary (`bin/.system-settings-wrapped`) carries the Bluetooth, Wi-Fi, TCC and AuthorizationServices entitlements and `codesign --verify` succeeds. A GUI launch smoke and a clean-machine build remain open.

Test gate: `cargo test -p system-settings-core --lib` gives **155 passed, 5 failed**. All five failures are host-fixture assertions that encode this or the previous host’s personal state, not product regressions: appearance tinted, clock font, later-wave host reads, a destructive Screen Time roundtrip, and a Wallpaper host read with no desktop entry for the current selection. Two real Golden Gate drifts found this pass were fixed: `about` had no marketing name for major 27 (`macOS` instead of `macOS Golden Gate`), and the new `gatekeeper-source` SET key was missing from the Slint proto. The wallpaper placement write itself works (`set wallpaper placement fit` → read-back `fit`).

Location Services gate: the pane is **not TCC**. The crate now owns the real `locationd` store — `clients.plist` tri-state `Authorized` (true Allow, missing Ask, false Never) and the ByHost master switch — and verifies the master through a new read-only `ss2-locread` helper that asks `CLLocationManager.locationServicesEnabled`. Live Settings two-way proof: `ss2 set privacy location:com.apple.Safari allow` made the Settings switch read 1 and `never` made it read 0 after a pane reload; `ss2 set privacy location-enabled off` made the privacy root read “Location Services, Off” and the pane switch 0, and the host was restored to on. Golden Gate’s Settings UI renders per-app Location Services as an on/off switch, not a three-way popup; `ask` is therefore a store-level state that Settings displays as off. Toggling the master switch in Settings prompts for an administrator password, so the crate’s non-interactive write is only equivalent where passwordless sudo exists and otherwise returns an explicit error instead of claiming success.

Background Security Improvements gate: the privacy root row is a Software Update flag, not TCC. The store is `/Library/Preferences/com.apple.SoftwareUpdate.plist` key `SplatEnabled`, driven by `SUOSUSplatController` in `OSUpdate.framework`; `autoUpdateEnabled` is a selector, not a key. The crate exposes `security_improvements` as `privacy.security-improvements` (`on`/`off`) with an `ss2` token and a Slint Security toggle. Live proof: `ss2 set privacy security-improvements off` made the Settings switch `AutoUpdateSection` read 0 and `on` restored 1, while Settings’ own enable action wrote `SplatEnabled=1`. Disabling prompts for administrator authorization through `SecurityAgent` (“Background Security Improvements is trying to modify your Privacy & Security settings.”); the crate uses passwordless `sudo -n` and reports a root-required error otherwise. Authenticated disable, DDM/managed state, install/rollback progress and restart behavior remain open on PS-41.

Helper gate: Touch ID, Apple Account and user helpers still run ad-hoc with their private entitlements. **Screen Time writes are blocked on Golden Gate**: `ss2-stmgmt enable on` is SIGKILLed (137) because AMFI now restricts `com.apple.private.screen-time`; a Developer ID signature execs but is killed on the first `STManagementState` call, and stripping the entitlement yields `ScreenTimeSettingsServiceClientError 0`. Reads still work. Evidence: [Golden Gate build evidence](docs/re/golden-gate-build.md#restricted-entitlement-screen-time-2026-11-30). This is a platform restriction to track, not a silent gap.

Privacy Indicators gate: this row is SkyLight state, not TCC. The pane imports `SLSAllowPrivacyIndicatorSuppression`, `SLSGetSuppressPrivacyIndicatorOnExternalDisplays` and `SLSSetSuppressPrivacyIndicatorOnExternalDisplays`; WindowServer persists the flag as `NSGlobalDomain` `SuppressPrivacyIndicatorOnExternalDisplays`, and appex disassembly proves the Settings switch is its inverse. The crate exposes `privacy_indicator` as `privacy.privacy-indicators` (`on` = show indicators) with an `ss2` token and Slint toggle. Live proof: `off` makes the SPI read suppression `true` and `defaults -g` write 1; `on` clears both; baseline restored to `off`. The Settings row is absent on this Mac because `SLSAllowPrivacyIndicatorSuppression` is false without an external display, so switch parity is hardware-gated on PS-42.

Location System Services gate: the System Services sheet is user-gated, and its row state is **not** the per-client `Authorized` flag. Golden Gate 27.2.1 shows nine toggles (`Alerts & Shortcuts Automations`, `Suggestions & Search`, `Setting time zone`, `System customization`, `Significant locations & routes`, `Find My Mac`, `Home`, `Networking and wireless`, `Mac Analytics`) plus the Control Center location-icon option, all with stable AX identifiers. Two corrections from the 2026-12-04 probe pass: these SwiftUI toggles report `AXValue = "0"` in both visual states, so the earlier "every toggle stays 0" reading is withdrawn and screenshots are the only trustworthy state read; and setting `Authorized` (or `Authorized + Registered`) on `CarbonAnalytics` or `TimeZone` clients did not move their rows, so `clients.plist` is not the sheet store. `locationd` carries `CLInternalService -promoteSystemServiceWithBundlePath:` plus `isBundlePathRegisteredSystemService` and a gating-harvester path, which is what Settings drives. Every press still raises the administrator authorization sheet, so writes stay user-required and no crate plist write claims success. Host baseline restored with zero `Authorized` diffs. Read-only detail now ships: the crate holds the nine toggles plus the Control Center option with their exact labels and AX identifiers, `ss2 get privacy` prints `location-system-services` and one `location-system-service:<slug>=settings-only` row each, and Slint renders the same group. The 16 `isSystemService` store entries remain available as diagnostics (`location-system-clients` plus `location-system-client:<key>`), explicitly not as the sheet state; every write returns `Unsupported`. The appex's own labels/identifiers were re-confirmed in the arm64e thin slice; the bundle grouping behind each row is internal to `PrivacyLocationSystemService` and is not re-derived from `clients.plist`.

Privacy category identity gate: the live Privacy base pane draws **Device Control and Data Access**, which is **not** a new category — it is Golden Gate's renamed **Accessibility** row. `Localizable.loctable` maps key `ACCESSIBILITY` to that title, `ACCESSIBILITY_EMPTY_APP_LIST` still says "Applications that have requested access to control your computer will appear here", and `TCCServiceList.plist` carries `{serviceClass: TCCServiceAccessibility}` with **no** `serviceName` (the class supplies the key, which also explains the `missing 'serviceName' key` log). The AX navigator, the URL token and the appex class are unchanged: `Device Control and Data Access_Navigator`, `Privacy_Accessibility`, `SecurityPrivacyExtension.TCCServiceAccessibility` (`TCCServiceAccessibility.swift`, `isAppPathManaged(appPath:managedBundleIDs:)`). The crate's `PERMISSION_GROUPS` title, `URL_ROUTES` entry and catalog row now use the live English, while the services stay `kTCCServiceAccessibility` + `kTCCServicePostEvent`; `ss2 route …?Privacy_Accessibility` prints `group=Device Control and Data Access`, and Slint inherits the title from `PERMISSION_GROUPS`. Separately, `PrivacyServicesProvider.swift` adds `SystemPolicyAppDataDetailed` and `FileProviderDomain` beside the five folder services, matching `FILE_ACCESS_COMBINED_SUMMARY` ("files, folders, and other app data"); `kTCCServiceSystemPolicyAppData` now files under **Files & Folders** with an **App Data** scope, while `FileProviderDomain` stays a lead. Live pane detail capture remains blocked: Golden Gate's host process reports 0 AX windows (the `AXWindows` element is the application element, whose only children are `[AXApplication, AXMenuBar]`), so `scripts/ss2-ax-dump.swift` now seeds from windows, guards the `AXApplication → AXApplication` self-loop and truncates output; proof of the resolved label is static (resource + class + binary), and a nested live capture needs inject/Frida.

Automation gate: PS-22 rows are sender→target pairs, not one row per app. Golden Gate's per-user TCC database lives in `ProtectedSystem/<uuid>/…/com.apple.TCC/TCC.db` (the legacy `$HOME` path is gone and `REG.db` still lists it), so the crate resolves the container owned by `getuid()`. Settings stores `client` = sender (bundle id type 0, absolute path type 1), `indirect_object_identifier` = controlled bundle id, and the controlled app's requirement in `indirect_object_code_identity`; a pair without that identity is silently dropped by the privacy appex even though the `access` row exists. `privacy::automation_grant` writes `auth_value` 2/0, `reset_automation_grant` writes 1, `remove_automation_grant` deletes, and `TccGrant::automation_visible` mirrors the pane filter. `ss2 get privacy` prints one `automation:<sender>:<target>` line and `ss2 set privacy` accepts `on`/`off`/`ask`/`remove`; Slint renders each pair as `Sender → Target`. Live both ways: a Settings `Preview` switch wrote `auth_value` 0 and `ss2 … on` moved the live switch 0→1; inserting `Terminal → Calculator`/`Finder` added a tenth group to the pane and removing both restored the nine-group, 219-row baseline. `killall tccd` does not restart Golden Gate's `tccd` (SIGTERM is ignored); the crate reloads the user instance with `launchctl kickstart -k gui/<uid>/com.apple.tccd` using a runtime uid, and the pane itself re-reads committed database state on load. Enforcement is proven: `OpenCode → System Events` off made `osascript` fail `-1743`, and on made it succeed; TCC attributes the event to the responsible GUI app, so a `/bin/zsh` row does not substitute for it.

Permission-request classification: TCC `access.auth_value` is a decision, not a request. `0` is a recorded deny, `1` an undecided preflight, `2` allow, `3` limited. `privacy::pending` now returns only `1` and `ss2 get privacy` reports `pending`/`denied`/`limited` separately; a host with 47 recorded denials that previously printed `pending=47` now prints `pending=0 denied=47 limited=0`. URL routing is implemented on PS-37: `privacy::route_url` resolves Apple `x-apple.systempreferences:…?Privacy_*` and `ss2://privacy?service=…&client=…` to `PrivacyRoute { page, group, service, client, anchor }`, tolerates case and `_`/`-` variants, preserves the ss2 client, and has a unit test that every `PERMISSION_GROUPS` title has a destination. `ss2 route <url>` prints the route; Slint passes the route into the first refresh and selects the group or client row via `field-index`; delivery to an already-running instance remains open. Live prompting and return-to-app remain tccd’s path: the appex imports `TCCAccessSetForBundle`/`TCCAccessSetForPath`/`TCCAccessResetFor*` behind `com.apple.private.tcc.manager.access.modify`, while a disposable ad-hoc probe of `TCCAccessSetForPath(kTCCServiceCamera, …)` returned `false` and wrote no row. A direct database write now posts `com.apple.tcc.access.changed` after `killall tccd`, matching the notify name `tccd` publishes in `-[TCCDServer publishAccessChangedEvent:…]`; a synchronous `TCCAccessRequest` reply cannot be answered by a Settings write.

TCC schema guard: grant/deny/reset/remove run `PRAGMA user_version` and `PRAGMA table_info(access)` first; the write is refused with `unsupported TCC schema: access is missing …` if `service`, `client`, `client_type` or `auth_value` is gone, and the backup filename records the schema version. Golden Gate's system database is `user_version = 0` with all four columns.

TCC snapshots: PS-38 backups moved from `fs::copy` to SQLite's online backup API (`sqlite3 <db> ".timeout 5000" ".backup '<dest>'"`), then must pass `PRAGMA integrity_check`; a failed snapshot now aborts the write instead of being ignored. The unit test holds a live WAL writer with `wal_autocheckpoint=0` open and proves the snapshot still contains the committed row. Live round-trip: granting `kTCCServiceAccessibility` to `/tmp/SS2BackupProbe` produced `TCC.db-1796603062-v0.db` without the probe row (pre-write state), removing it produced `TCC.db-1796603087-v0.db` with the row (pre-removal state); both report `integrity_check = ok`, `journal_mode = delete`, and the 86-row system baseline was restored. With `HOME=/dev/null` the same grant refuses before touching the database. `ss2 get privacy` prints `tcc-backup`, `tcc-backup-integrity` and `tcc-backup-journal-mode`. Code-requirement identity follows: `TccGrant.code_requirement` reads `access.csreq`, and `code_requirement_state` decodes the stored blob (`csreq -r … -t`) and compares it with `codesign -d -r-` (`match`/`stale`/`unpinned`/`unknown`). `codesign` renders implicit/ad-hoc requirements as `# designated =>`, which the old parser skipped, so those clients were stored as NULL; both prefixes are accepted now. Host: 83/86 system grants are pinned, Xcode and the Microsoft AutoUpdate helper `match`; a granted probe reported `stale` after re-signing and `match` again with a fresh 104-byte blob after regrant. Baseline restored. Restore is implemented: `restore_backup` / `ss2 set privacy tcc-restore <path>` accepts only ss2 snapshots, requires the live `user_version` to match, snapshots the current database first, runs SQLite `.restore` under `sudo -n`, then `quick_check` and a `tccd` reload. Live: the 86-row pre-grant snapshot took a 87-row probe grant back to 86 rows with `quick_check = ok` and Xcode's grants intact. Snapshots are pre-write states, so restoring the newest one undoes the last write and can resurrect a row a later write removed — the clean snapshot is the one the grant itself created. Batch verification is now explicit too: `privacy::code_requirement_report()` / `ss2 get privacy tcc-csreq-report` walks every user and system grant once and reports `tcc-csreq-match` / `-stale` / `-unpinned` / `-unknown`, plus a line for each stale or unknown row. Live host: 86 grants → 40 `match`, 2 `stale` (`org.prismlauncher.PrismLauncher` Full Disk Access and `dev.shoji.ShojiCaptureWindow` Screen Recording were re-signed after approval), 3 unpinned and 41 unknown (uninstalled apps and `/nix/store` binaries that no longer exist). The report is opt-in because it runs `csreq` and `codesign` per grant. Every TCC mutation now appends `PRAGMA wal_checkpoint(TRUNCATE)` inside the same `sqlite3` invocation. This host uses the rollback journal, where the pragma is a no-op, but a WAL database now leaves an empty sidecar instead of committed pages; the unit test keeps a live WAL writer open and asserts the truncation, and a live grant/remove probe went 86→87→86. Prompt parity remains open.

Managed / restricted permissions: PS-39's read model follows the appex instead of guessing from a single flag. `privacy::ManagedStatus` combines `CFPreferencesAppValueIsForced` (the exact "configured by a profile" API the appex imports) with `CP_CaspianProfilesAreInstalled`, `CP_ManagedAccessibilityBundleIDs`, `profiles status -type enrollment`, `csr_get_active_config` and `getpwuid`/`dseditgroup` admin state. `ss2 get privacy` prints `managed-sip[-config]`, `mdm-enrolled`, `dep-enrolled`, `caspian-profiles`, `managed-accessibility[:<bundle>]`, `privacy-user`, `user-admin` and `managed-apple-intelligence-report` / `managed-diagnostic-submission` / `managed-siri-server-logging` (`none` when unmanaged). Analytics, Siri logging and Apple Intelligence Report writes are refused when a profile owns the key, and Accessibility grants for a managed bundle are refused, so a blocked write cannot be reported as success. Live host: SIP off (mask `4207`), no MDM/DEP, no Caspian profiles, no managed Accessibility bundles, admin user, all restrictions `none`; a TCC probe still granted and removed (87→86). The Core Foundation array decoder is unit-tested with a synthetic `CFArray`. A live forced-value proof is blocked: Golden Gate's `profiles install` prints "profiles tool no longer supports installs. Use System Settings Profiles to add configuration profiles."

Accessories: PS-33's read store is not a plist — it is `HIDRMDeviceState` on each `IOHIDDevice` in the IORegistry. `privacy::accessories()` reads `ioreg -a -r -l -w 0 -c IOHIDDevice`, collapses the several usage interfaces of one physical device by product/vendor/product/location, and `Accessory::approved` is `state == "Allowed"`. `ss2 get privacy` prints `accessories=<n>` and `accessory:<slug>=on|off`, and Slint shows the rows read-only with transport/state in the hint. Live: four `Allowed` rows (Apple Internal Keyboard / Trackpad, Headset, `als`, `wakehint`). The pane's controls and all disabled reasons were extracted from `InputAccessoriesSettings` and `AccessoryAccess` resources. Writes remain blocked: the decision lives behind the `com.apple.private.accessory-access` XPC service in `accessoryaccessd`, the Swift class has no ObjC selectors, and `hidutil property --get HIDRM_PolicyEnabled` reports `(null)` per registry entry.

Advanced sheet: PS-35's store map is read-only-proven for two controls. The appex names `AutoLogOut.swift`, `PreferencesLock.swift` and `SecureToken.swift`. `loginwindow` reads `com.apple.autologout` `AutoLogOutDelay` in seconds, treats `0` as never and ignores values below 150; the crate mirrors that as `privacy::auto_logout` / `auto_logout_seconds` (`ss2 get privacy auto-logout`, `auto-logout-seconds`). The domain is absent in every scope on this host, so both report off/0. `PreferencesLock` is the authorizationdb rule behind the pane-password toggle: `privacy::preferences_lock` reads the eight `system.preferences*` rights without `sudo` and requires every readable rule to be `class=user` with `authenticate-user=true`. On this host all eight qualify and only `system.preferences.startupdisk` is `shared=false`, so `ss2 get privacy` reports `preferences-lock=on`, `preferences-lock-shared=off`, `preferences-lock-rights=8`. The `class=allow` write needs an administrator password; `SecureToken` needs an entitled ADM helper. `SecureToken.swift` is now read too: `privacy::secure_token` resolves the effective user at runtime, runs `sysadminctl -secureTokenStatus`, and parses the **stderr** line (the tool logs `Secure token is ENABLED/DISABLED` to stderr, so the shared stdout-only helper would miss it). `ss2 get privacy` prints `secure-token=on|off|unknown` and `secure-token-user`, and Slint shows a read-only row; on this host the effective user is ENABLED. The live Advanced sheet could not be captured because the login session stayed locked (`CGSSessionScreenIsLocked = 1`).

System Extensions inventory: PS-34's read side is proven and now covers the pending/restart signals. `/Library/SystemExtensions/db.plist` (world-readable) lists each extension with `identifier`, `teamID`, `bundleVersion`, `categories`, `originPath` and `state`, plus top-level `developerMode`, `rebootRequired` and `extensionPolicies`. The crate's `privacy::system_extensions()` maps `state == "activated_enabled"` to a public `on`, resolves the display name from the staged bundle's `Info.plist`, and derives `pending_approval()` (`activated_waiting_for_user`) and `restart_required()` (`*_on_reboot`) from the state vocabulary decompiled out of `SystemExtensions.framework`'s `Helpers/sysextd`. Absence of `rebootRequired` means no reboot is pending, not "unknown". `ss2 get privacy system-extensions` and `system-extension:<identifier>` print the same rows as `/usr/bin/systemextensionsctl list`, which matched on this host (one network extension, `GlobalProtectExtension`, team `PXPZ95SK77`, `activated_enabled`, `pending=off restart=off`); `system-extensions-pending=0`, `-developer-mode=off`, `-reboot-required=off`, `-policies=0`. Slint shows a read-only **System Software** group with those hints. Golden Gate's Privacy pane has no System Extensions row; approval is a General → Login Items & Extensions action, so `apply_field` returns `Unsupported` and approval/denial mutation and recovery remain open.

Analytics read API parity: PS-27's plist store is now cross-checked against the
API Settings and the daemon actually read. The new read-only `ss2-crread` helper
calls `CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled`
and `CRAutoSubmitPreferenceIsLocked` in `CrashReporterSupport.framework`; this
host reports on/on/unlocked. `privacy::DiagnosticsStatus` prefers those values
for `share_mac_analytics` and `share_with_app_developers`, `ss2 get privacy
analytics-managed` reports the profile lock, and the Slint Share Mac Analytics
hint says the switch is managed when locked. The write path stays on the plist,
which is provably the same store: `ss2 set privacy analytics-share-mac off`
changed `AutoSubmit` to `0` and `CRIsAutoSubmitEnabled` immediately returned
off; restoring on returned it to on. `CRSetIsAutoSubmitEnabled` is not exported
on this OS (`dlsym` returns null), so no notification call is needed or claimed.
Share iCloud Analytics remains account-scoped.

Lockdown Mode live state: PS-32's preference is now cross-checked against
`LockdownModeManager.shared` in the private `LockdownMode` framework. The
read-only `ss2-ldread` helper reports `enabled`, `enabledInAccount`,
`threatNotificationDate` and the result of
`getExemptContactIdentifiersAndHandlesWithError:`; `privacy::LockdownStatus`
parses them, `ss2 get privacy` prefers the manager for `lockdown-mode` and adds
`lockdown-enabled-in-account`, `lockdown-threat-notification-date`,
`lockdown-exemptions` and `lockdown-exemptions-error` (normalized to
`disabled`), and the Slint Lockdown row hints the detail. Live host: off, not
enabled in account, no threat date, exemptions `unavailable` with
`lockdownModeDisabled`. The preference write is unchanged; activation requires
a restart and exempt-contact mutation is entitlement-gated, so neither is
claimed.

Sensitive Content Warning identity: PS-29's row is Screen Time Communication
Safety, but the Privacy & Security row's visibility and label come from the
private `CommunicationSafetySettingsUI` framework. The new read-only
`ss2-cssread` helper asks `NudityDetectionPreferencesHelper` for
`nudityDetectionFeatureEnabled`, `nudityDetectionRowEnabled`,
`nudityDetectionRowLabel`, `nudityDetectionOnOffLabel` and
`nudityDetectionAvailableForBundleID:`. This host reports visible on, label
“Sensitive Content Warning”, state off, and only `com.apple.MobileSMS`
available (Mail, Photos and FaceTime report unavailable), which matches the
Screen Time `communication-safety=off` read. `ss2 get privacy` prints
`sensitive-content-visible`, `sensitive-content-state`,
`sensitive-content-label` and `sensitive-content-available`, and Slint adds the
row to the Security group only when the model enables it (unknown ⇒ shown). The
`classForNudityDetectionSettings` class getters crash an ad-hoc caller, so the
helper does not call them; writes remain the AMFI-restricted Screen Time path.

FileVault detail: PS-31's read side is now structured. `fdesetup status` is not a
boolean — it distinguishes plain `On`/`Off` from `Off, but will be enabled after
the next restart`, `On, but needs to be restarted to finish` and `Off, but needs
to be restarted to finish`, and `-verbose` adds deferred-enablement and
conversion-progress lines. `privacy::FileVaultStatus` parses all five states,
`fdesetup supportsauthrestart`, the deferred user and the progress line; `ss2
get privacy` prints `filevault-state`, `filevault-authenticated-restart`,
`filevault-deferred`, `filevault-deferred-user` and
`filevault-encryption-progress`, and the Slint FileVault row shows the same
detail as a hint. Live host: `on`, authenticated restart `on`, no deferred user,
no conversion running. The FileVault-enabled user list is read as well:
`privacy::filevault_users()` runs root-only `fdesetup list` through
`privileged::output` (`sudo -n`) and parses its `name,uuid` lines. `ss2 get
privacy` prints `filevault-users=<n>` and `filevault-user:<name>=<uuid>`, and
Slint shows the count with every name/GUID. On this host that is three users;
`None` (reported as `unknown` in `ss2`) means passwordless sudo was declined,
not that FileVault has no users. Enable/disable, recovery key/user mutation and
authenticated-restart execution stay open.

Appearance and Wallpaper wave-1 close-out: two remaining wave-1 controls are now
proven end to end. **Liquid Glass Tint Amount** is `NSGlobalDomain
NSGlassTintAmount` (float 0…1); the Settings `AXSlider` commits only through
increment/decrement, and direct `defaults write` is read back immediately. The
crate exposes it as percent tokens `0`…`100` under `liquid-glass-tint-amount`
with a Slint slider; `ss2 set appearance liquid-glass-tint-amount 50` wrote
`0.5`, a Settings relaunch showed `value=0.5`, and the host was restored to `0`.
**Show on all Spaces** OFF was trapped for the first time on Golden Gate:
`AllSpacesAndDisplays` becomes `Type=idle`, and the current Space/display are
materialized under `Spaces`/`Displays` (artifact
`artifacts/re/wallpaper/Index-all-spaces-off.plist`). `set_show_on_all_spaces`
now rebuilds that shape from live `com.apple.spaces` Space UUIDs and
`ManagedDisplayID` — no host UUIDs are hardcoded — and `on` collapses back to
`AllSpacesAndDisplays`.

General hub deep link: `x-apple.systempreferences:com.apple.Passwords-Settings.extension`
opens **AutoFill & Passwords** on Golden Gate (the row is 6th of 14). The pane
chrome is captured (AutoFill Passwords and Passkeys, AutoFill from, Delete After
Use, Set Up Codes In), but the child toggles are still identified-only: the
AX/Computer Use toggle trap returned empty windows, so the next step there is a
Frida/CFPreferences trap rather than a guess.

Gatekeeper "Allow applications from": PS-30's read side is now the same SPI
Settings uses. The appex's `+[SecurityHelper currentlyAllowedAppSource]` asks
`SecAssessmentControl` for `ui-status`, `ui-get-devid` and `ui-get-notarized`
and maps them to App Store (`0`), App Store and notarized applications (`1`,
legacy/internal), App Store & Known Developers (`2`) and Anywhere (`3`);
`AllowedAppSources.text` supplies the labels. The read-only `ss2-gkread` helper
parses those three booleans, `privacy::GatekeeperStatus` prefers it over
`spctl --status --verbose`, and `ss2 get privacy` now prints
`gatekeeper-source`, `gatekeeper-assessments`, `gatekeeper-developer-id` and
`gatekeeper-notarized` (plus the human `gatekeeper` label). Live Settings shows
one popup with the three visible items and the value App Store & Known
Developers; the helper reports on/on/on and the same source. Writes remain
blocked and are now recorded precisely: `SecAssessmentControl` setters return
`-25293` (errKCAuthFailed) even as root, `SPExecutionPolicy
setGatekeeperPolicy:error:` returns `SPErrorDomain 4` for every value, and
`spctl --global-disable` answers “Globally disabling the assessment system needs
to be confirmed in System Settings.” (refusal on stdout, status on stderr). The
crate returns `unsupported`; no write round-trip is claimed.

Agent tooling: the repo now ships an FTS evidence index
(`tools/ss2-rag/`, `docs/rag/README.md`) over `docs/re`, skills and rules, plus
the `local-host-auth`, `ss2-progress-map` and `ss2-repo-rag` skills and
`.cursor` mirrors. Load-hold scripts keep long RE/build sessions from launching
work while the host is already saturated. These are agent aids only; they do
not change the product surface.

Apple Advertising visibility: PS-28's store read/write is proven, and the private
model now explains the row. `ADTrackingTransparency` in `LimitAdTracking.framework`
returns `personalizedAds` (mirrors `com.apple.AdLib
allowApplePersonalizedAdvertising`), `shouldShowPersonalizedAdsToggle`,
`personalizedAdsAvailable`, `personalizedAdsSwitchEnabled` and
`personalizedAdsSwitchDisabledReason`. A read-only `ss2-adread` helper
(`native/adread.rs`) reports all five; `ss2 get privacy` prints
`advertising-personalized`, `advertising-toggle-visible`,
`advertising-available`, `advertising-switch-enabled` and
`advertising-disabled-reason`. This host reports value off, toggle **hidden**,
available on, switch enabled on, reason 0, consent `1/0` (latest/acknowledged),
so Settings shows only the footer; Slint now shows the Personalized Ads row only
when the toggle is visible (unknown ⇒ shown). Crate store write → model read was
proven on/off with the baseline restored to off. Calling `setPersonalizedAds:`
from an ad-hoc process did not commit, so the service write path and the info
sheet stay open; the live Settings capture is still blocked by the locked
session.

Firewall Options: PS-36's per-control reads are proven. `socketfilterfw` has three
wording traps the crate now handles: `--getstealthmode` prints `… is on`/`… is
off` (never `enabled`), `--getblockall` prints `blocking all non-essential
incoming connections` when on and `state set to disabled` when off, and
`--getallowsigned` prints both signed-software lines with no
`--getallowsignedapp` query, so the previous downloaded-signed read was always
off. All four Options writes round-tripped against the OS flag and the baseline
was restored: stealth on/off, block-all on/off, downloaded-signed off/on and
per-app incoming off/on on `/usr/bin/ruby`. `--add`/`--remove` round-tripped with
`/usr/bin/true` (7 → 8 → 7 rules). Public per-app values are `on`/`off`, with
`off` inverted to `--blockapp` at the crate boundary; `ss2 get network
firewall-app-incoming:<path>` reads one rule. The global Firewall toggle also
round-tripped off→on→off through `ss2 set network firewall` and the OS state was
restored immediately. Writes use passwordless `sudo -n` and otherwise return an
explicit root-required error; parity with Settings' authenticated sheet is the
remaining acceptance item.

Apple Intelligence Report gate: ledger splits two cards — **Report Duration** (`verified`: `reportDuration` `off`/`15-minutes`/`7-days`, crate↔Settings) and **Export Activity** (`unimplemented`, red tile). Never treat Duration green as the whole pane done.

Analytics & Improvements gate: two more rows are now owned. `Improve Siri & Dictation` is `Siri Data Sharing Opt-In Status` in `com.apple.assistant.support` (`1` opted in, `2` opted out); `Improve Assistive Voice Features` is `AXSAudioDonationSiriImprovementEnabled` in `com.apple.Accessibility` (`1`/`0`). Stores were located by snapshotting preference mtimes around one AX press on the pane’s stable identifiers. Live proof: pressing each checkbox changed the key and `ss2 get privacy` followed (`on`/`off`), while `ss2 set privacy analytics-share-siri off|on` and `analytics-assistive-voice on|off` changed the raw values and a fresh Settings launch showed the crate-written checkbox state. Baselines restored: Siri on (`1`), Assistive Voice off (`0`). The open pane caches the old value until re-entry, so parity checks must relaunch or re-enter the pane. Share iCloud Analytics is account-scoped and remains open on PS-27.

Runtime acceptance this pass covered Location Services, Background Security Improvements, the Privacy Indicators store and the Siri/Assistive Voice Analytics rows. Touch ID, password and wallpaper paths still need current-build regression proof.

## Updating this dashboard

1. Reconcile current-OS inventory before computing completion. Never use “implemented entries / implemented entries.” Track discovered-but-unimplemented controls too.
2. Update the feature manifest, RE evidence and relevant README row after every slice. Preserve old-build proof as historical evidence. Keep Rust, ss2 and Slint acceptance separate until all pass.
3. Keep section IDs and GitHub issue links aligned with `docs/sections.json`. Reconcile stale `done` flags and closed issues during the current-build audit; do not silently treat historical inventory milestones as feature acceptance.
4. Commit and push **all repository changes after every progress checkpoint**, including status documentation. Verify local HEAD equals the upstream branch and the working tree is clean. If push fails, report unsynced status explicitly; do not force-push away remote work.
5. Close a section only when every discovered applicable control passes the complete contract. Whole-product 100% requires every section, conditional surface, frontend flow and release gate accepted.

## Reverse-engineering tools

Use **GhidraVibe**, the custom macOS Ghidra fork with dyld shared-cache import, inspection and decompilation. Start with `vibe_health`; import current-build images with Apple symbols, then inspect actual functions. An unloaded program or zero-function overlay is not decompilation evidence. Pair static findings with injected host/appex dumps and focused Frida/store traces; follow remote SwiftUI hosts. Hooks remain discovery tools, never the public implementation.

This README audit used GhidraVibe’s local MCP health check successfully; it did not import/decompile every pane or perform live setting mutations. Those tasks remain explicit gates above.

**Author:** [Alex Spaulding](https://github.com/aspauldingcode)

## Read first

| Doc | What |
| --- | --- |
| [docs/ROLE.md](./docs/ROLE.md) | What this project is |
| [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) | Crate vs proto vs C ABI |
| [AGENTS.md](./AGENTS.md) | How agents + MCP work |
| [docs/RE-WORKFLOW.md](./docs/RE-WORKFLOW.md) | GhidraVibe + agent-device + traps |
| [docs/ROADMAP.md](./docs/ROADMAP.md) | Waves to 100% |
| [docs/sections.json](./docs/sections.json) | Machine catalog (GitHub issues track this) |

Implementation sequencing starts with **General** (hub), **Appearance**, **Wallpaper**. Historical completion claims require the acceptance gates above. Wallpaper ports [macos-wallpaper-daemon-rse](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse).

## Iterate

```bash
nix run              # Slint proto
nix run .#slint      # same
nix develop --command cargo run -p system-settings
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
