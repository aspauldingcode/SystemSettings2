# Agent progress ledger

Living map. Update every checkpoint. Historical `sections.json` pct=100 is
**sidebar inventory**, not replacement-ready.

**Host now:** macOS **27.2.1 (26B131)** — Golden Gate. SIP off. Prior RE was
Tahoe 26.5.x; many panes need **re-verify** and new 27.2 keys.

## Session 2027-01-02: versioned Appearance enum option metadata

Starting at clean `45aa2e256a440923359bdab11cc05a89e9dc8b2a`, added a stable C
ABI enumerator for Theme and Accent option IDs/tokens. Rust enum definitions
now own option order and wire values; the existing typed reads use those same
wire mappings, and the linked C client uses the enumerator rather than a
duplicated token switch. Its 12 options match the documented stable v1 list;
buffer-too-small leaves token memory unchanged, unknown fields/indices reject
with the matching error categories. `cargo check --locked --workspace`, the
focused option test, C/CLI runtime parity, 9/9 C contract checks, 9/9 treemap
checks, and generated-data check pass. Existing workspace warnings remain. The
API covers only Appearance theme/accent options and does not change Settings;
no UI or full-registry metadata parity is claimed. See
[Foundation evidence](re/foundation.md#versioned-c-appearance-enum-option-metadata--2027-01-02).

## Session 2027-01-02: compact treemap fallback regression

Starting from clean `299210452945a93c025803d9075cf31ae5959c9b`, fixed the
small-map fallback in `docs/index.html`: `render()` changed the CSS class but
then attempted to reassign `const tiles`, which throws exactly when cramped
tiles should switch to the scrollable all-pane layout. The fallback now
switches its mode and rebuilds every filtered tile at list dimensions before
rendering. Added a deterministic regression check for that transition.
`scripts/test_treemap.py` passes 9/9, `treemap_data.py --check` passes, and
`git diff --check` passes. The existing suite validates source/data invariants,
not a rendered browser session; no local browser runtime is installed. No
settings were changed. Evidence and hashes: [treemap validation](treemap-validation.md#compact-treemap-fallback-regression--2027-01-02).

## Session 2027-01-02: shared typed Appearance enum contract

Starting at clean `077a2c23bfdb1aa85b06fdd081c01e59292eaec2`, consolidated
the two versioned typed Appearance reads behind `ss2_appearance_get_enum_v1`
with stable field IDs for theme and accent. Existing specific symbols delegate
to the shared dispatcher. The independent C client verifies generic and
compatibility results agree, matches both public CLI tokens, and checks an
unknown field returns unsupported without modifying its output. Locked
workspace check, focused Rust test, 8/8 C contract tests and all existing
client checks passed. See
[Foundation evidence](re/foundation.md#shared-appearance-enum-c-contract--2027-01-02).

## Session 2027-01-02: typed Appearance accent read

Starting at clean `15fb18e667ab018d4b1e32c60b86fe45af991f74`, added a
versioned C getter for the existing Rust `AccentColor` enum with explicit
stable values for all nine options. The independent C client maps the value to
the public token and matches `ss2 get appearance accent`; its null-output path
reports invalid argument. Workspace check, all nine mapping assertions, linked
C/CLI harness (525 catalog entries plus General/theme/accent/error/masking),
7/7 C contract tests, and 8/8 treemap checks passed. No preference was written.
See [Foundation evidence](re/foundation.md#typed-appearance-accent-c-read--2027-01-02).

## Session 2027-01-02: typed Appearance theme read

From clean `a1173b2c396d82e5a8ba59fedeed62362c96780e`, added a versioned
read-only C getter mapping the existing Rust `Theme` enum to Light=0, Dark=1,
Auto=2. The independent C fixture maps that value back to the public token and
matches `ss2 get appearance theme`; a null output pointer is rejected with the
typed invalid-argument category. Workspace check, focused mapping test, linked
C client, 6/6 ABI contract checks, 8/8 treemap checks and generated-data check
passed. No preference was written. This proves one typed setting read on this
build, not whole Appearance acceptance or runtime Slint parity. See
[Foundation evidence](re/foundation.md#typed-appearance-theme-c-read--2027-01-02).

## Session 2027-01-02: typed C error categories

Starting from clean `14d0a6b91f78c6f0daf38b2701d165c88c58c046`, added a
versioned `ss2_last_error_code_v1` while preserving the existing string APIs.
The C fixture checks unsupported, read-only, buffer-too-small and cleared
success categories; the Rust mock checks transitions, including backend
`Unsupported`. The linked C client passed with all 525 catalog rows and both
General and Appearance reads matching the CLI. One initial fixture run failed
because a later rejection replaced the error string before its receipt was
checked; assertions were reordered and the full run passed. No host settings
were written. See [Foundation evidence](re/foundation.md#typed-c-error-category--2027-01-02).

## Session 2027-01-02: C client cross-section read parity

Starting from clean `4fb894be5d7a1aa9fa97154c6f0db537bf82617c`, extended the
independent linked C fixture to read `appearance/theme` and compare it exactly
with `ss2 get appearance theme`. It passed on this host along with existing
General model, serial masking, error receipt, and all 525 catalog row parity
checks. The four C ABI contract checks passed. This was read-only and does not
claim two-way Settings acceptance or runtime Slint parity. See
[Foundation evidence](re/foundation.md#c-client-cross-section-read-parity--2027-01-02).

## Session 2027-01-02: typed C catalog enumeration

Starting at clean `b6d656756d8c52752d417e9f2141ebc844afe654`, added versioned
`ss2_catalog_count_v1` / `ss2_catalog_item_v1` descriptors with typed access and
sensitive flags and caller-owned strings. The implementation uses the existing
sidebar-ordered catalog; the linked external C client enumerates 525 entries
and matches the complete CLI catalog byte-for-byte (General's 11 rows also
match). It checks size query, short-buffer nonmutation, copied metadata, and
out-of-range status. Workspace check, focused Rust descriptor test, C contract
tests 4/4, C/CLI runtime harness, treemap tests 8/8, and generated-data check
passed. This is catalog metadata parity only; values/defaults/bounds/capabilities
and runtime Slint parity remain open. No settings stores were written. Evidence
and hashes: [Foundation](re/foundation.md#typed-c-catalog-enumeration--2027-01-02).

## Session 2027-01-02: General C ABI / CLI read parity

A safe standalone C client exposed two source-level gaps: `ss2_get` had no
General catalog pair path, and `ss2 get general <key>` ignored the key filter.
Added General reads through the shared catalog path and made CLI output honor
the filter while retaining its serial reveal gate. The linked C fixture now
matches `ss2 get general model` and confirms both APIs mask serial. `cargo
check --locked --workspace`, three focused C ABI tests, 3/3 static C ABI checks,
8/8 treemap checks, and the macOS client harness passed. No settings store was written. Full typed
registry and runtime Slint parity remain open; see
[`docs/re/foundation.md`](re/foundation.md#general-read-parity-for-an-external-c-client--2027-01-02).

## Session 2027-01-01: C ABI last-error ownership contract

On starting revision `dbae0c7f4eae41f8dee60fe41d33aa8abc8d4834`, source review
confirmed that `ss2_last_error()` exposed a pointer into a global mutable
`CString` after unlocking. Added a compatible `ss2_last_error_copy_v1` caller
buffer API and per-thread error storage without removing legacy symbols.
Focused mock tests cover size negotiation, short-buffer nonmutation, eight
concurrent callers and cross-thread legacy-pointer stability. No live settings
API was called. The locked workspace check passed; focused C ABI tests passed
3/3, C header contract tests 3/3, and the treemap/atlas checks 8/8. A separately
linked C client used only the safe unknown-page rejection and read back its
error through both legacy and copy APIs. Build/test results and SHA-256 evidence are in
[`docs/re/foundation.md`](re/foundation.md#c-abi-error-copy-contract--2027-01-01).
GG-00 remains open pending typed registry and full client API proof; this
checkpoint covers only C error receipt behavior.

## Session 2027-01-01: Wallpaper gallery transfer bounds

Source review found that the gallery's optional `curl -I` content-length request
and asset transfer had no time limit, while download progress could remain
active indefinitely on a stalled request. Added a 20-second connect limit, a
30-second metadata limit, and a 30-minute transfer limit. Child wait errors now
kill/reap the process, remove the partial file, and return an error. Public
tokens and the crate/ss2/Slint surface are unchanged; no network download or
Settings action was run. `cargo check --locked --workspace` passed. The changed
region has no rustfmt 1.98 diff; whole-workspace `cargo fmt --all -- --check`
reports existing formatting differences elsewhere in the repository. See
[Wallpaper download progress](re/wallpaper.md#download-progress-crate--clients-sync).

## Session 2027-01-01: Wallpaper all-Spaces current-source/store check

At source revision `2ec5b10a015b8d4e90a89b8d21104c958638162c`,
`nix develop --command cargo run --locked -p ss2 -- get wallpaper all-spaces`
reported `on` on macOS 27.2.1 (26B131). A read-only parse of Index.plist found
`AllSpacesAndDisplays.Type=individual`, empty `Spaces` and `Displays`, and
present `Desktop` and `Idle` children. This agrees with the shape already
established by the 2026-12-05 Settings trap. It is current-source-to-store
consistency only; no AX comparison or write occurred and Wallpaper remains
partial pending the inline-link hit test and full acceptance.

## Session 2027-01-01: Golden Gate baseline source build

At source revision `d48a557ae61cbd0822d0c70d3e6158258cd46117`, the repository's
Nix development shell reported rustc `1.98.0` on macOS `27.2.1`. A fresh
`nix develop --command cargo check --locked --workspace` passed. It emitted
the existing Slint `close-on-click` / ineffective `padding-top` warnings, two
keyboard dead-code warnings, and the nix-wrapped hook compiler cross-target
warning. This proves the source workspace compiles; it does not prove GUI
launch, helper packaging, or live Settings behavior. No tests, Settings pane,
or host setting were touched. This is the current GG-00 build checkpoint; the
older full-package and entitlement result remains historical evidence.

## Session 2027-01-01: Privacy nested route mapping

Replaced the 31-arm route-anchor switch with a join from the crate's
`group_anchor()` / `nested_page_id()` to the registered proto subpage list.
The registry now also builds the nested shells and hub rows, removing the
second hardcoded page list.
Preserved the explicit `location-system-services` → Location and
`sensitive-content` → Security aliases. This is source mapping only; deep-link
navigation and page content remain unaccepted against live Settings. No host
settings were changed. `cargo check --locked --workspace` passed; existing
Slint deprecation/layout and keyboard dead-code warnings remain.

## Session 2027-01-01: Storage helper timeout and checkpoint build

Source review found `storread_output_with_timeout` returned after its receiver
deadline while a detached thread could keep the XPC helper process alive. It
now retains `Child`, kills and reaps it on timeout or wait error. The existing
workspace, including the partial Storage and Privacy changes, passed
`cargo check --locked --workspace`; Slint emitted `close-on-click` and
`padding-top` warnings, and two keyboard helpers emitted dead-code warnings.
The STM text adapter also retains live service order/membership rather than
inventing placeholder rows; a second workspace check passed after this change.
No tests or host settings were run. Storage remains partial: a live XPC read
and capacity-bar parity still depend on service/appex evidence. See
[Storage evidence](re/storage.md).

## Session 2026-12-30: VoiceOver apply path source audit

Read-only source inspection found the repo's explicit VoiceOver launch path:
`accessibility::apply_field("voiceover", "on")` writes the UA flag and opens
VoiceOver.app. Tightened accessibility boolean inputs to the public `on`/`off`
tokens so malformed values cannot reach a write or launch. This does not show
which external caller may have requested `on`; no host setting or app was
invoked. A repository-wide literal search found no script or CLI command that
requests `voiceover on`; runtime UI events and macOS keyboard shortcuts remain
outside that evidence. See
[Accessibility evidence](re/accessibility.md#voiceover-activation-path-source-audit-2026-12-30).

## Session 2026-12-27: Wallpaper shared-cache import route

The previous missing `GHIDRA_INSTALL_DIR` blocker was resolved with the
existing Ghidra 12.1.2 Nix store package. Setting it to the package's
`lib/ghidra` directory allowed a headless import of WallpaperSettingsUI from
the current dyld shared cache. Its 108-second analysis completed with 934
functions. Narrow procedure searches and the exact key string search found no
handler, while broader `openURL` and
`NSWorkspace` string queries timed out with the service healthy.
The link remains partial pending a call path or live hit test. The updated
route is recorded in the [Wallpaper static evidence](re/wallpaper-26B131-static.md#supported-dsc-import-follow-up-2026-12-27).

## Session 2026-12-21: Wallpaper link headless call-path follow-up

GhidraVibe 5.14.2-headless recovered and loaded the 26B131 Wallpaper appex
arm64e slice. The previous `0x10004b45c` candidate decompiles to generic view
construction without revealing the inline Lock Screen link action. The link's
view dependency, `WallpaperSettingsUI.framework`, is resident in the dyld shared
cache and has no on-disk Mach-O; the GhidraVibe DSC importer found it but failed
because no `GHIDRA_INSTALL_DIR` / Ghidra support tree is configured. The static
action remains unproven and the feature stays partial. No UI or settings state
was changed. See [the static record](re/wallpaper-26B131-static.md#headless-call-path-follow-up-2026-12-21).

## Session 2026-12-20: Appearance percentage boundary regression

A source-path recheck found that Slint sliders publish integer percentages, but
the crate setter and UI paint path treated values from 0 through 1 as normalized
fractions. Consequently the public token `1` meant 100% instead of 1%. The crate
now parses public inputs consistently as percentages, the UI paints the same
contract, and non-finite crate values are rejected. Regression tests first
failed on the old mapping, then passed after the fix: 2 crate tests and 1 Slint
app test. No host setting was changed and this source-level check did not claim
live Settings acceptance. Details: [Appearance evidence](re/appearance.md#percent-token-boundary-regression-2026-12-20).

## Session 2026-12-20: Display Brightness percent boundary

While checking shared Slint slider semantics, the existing Displays source path
showed the same boundary bug: Brightness is a public 0–100 percentage, but the
crate parser interpreted token `1` as normalized 1.0 (100%). A focused crate
test reproduced that failure before the change and passed after the parser was
made consistently percentage-based; non-finite inputs now return an error.
This is a source-level regression check only: no display setting was changed
and no new live Golden Gate acceptance is claimed. Details:
[Displays evidence](re/displays.md#percent-token-boundary-regression-2026-12-20).

## Session 2026-12-15: Wallpaper static recheck

The headless GhidraVibe import of the 26B131 Wallpaper arm64e slice allowed
decompilation of the previously identified sheet candidate at `0x10004b45c`. The inline Lock Screen
Settings link's action remains unproven; its feature stays partial. Binary
hashes and the limits of the scan are in
[the static recheck](re/wallpaper-26B131-static.md).

## Session 2026-12-19: General About API regression recheck

Built clean source commit `4ab2be0ed7fb4188eb4a90ba61359deeafcd7b20` with
`cargo run --locked -p ss2 -- get general`. It reported MacBook Air, Apple M1,
16 GB, macOS Golden Gate 27.2.1 (26B131). Filtered `system_profiler` and
`sysctl` reads confirmed the hardware family, chip, and memory without
capturing the serial number. This is API/source consistency only; no current
About-pane AX comparison was performed and GG #65 remains partial. Details are
in [General evidence](re/general.md#golden-gate-about-api-recheck-2026-12-19).

## Session 2026-12-15: Appearance ledger reconciliation

Reconciled the README dashboard with `appearance.features.json`: the existing
Golden Gate evidence ledger contains 13 verified feature records, including
the Accessibility → Display handoff and Liquid Glass Tint Amount. A read-only
`ss2 get appearance` / `defaults` spot check on macOS 27.2.1 (26B131) confirmed
the recorded current values for the checked keys; it did not change settings
or expand the prior acceptance scope. GG #67 remains partial pending the full
replacement acceptance gates. Details and limits are in
[the Appearance evidence](re/appearance.md#read-only-current-store-spot-check-2026-12-15).

## Session 2026-12-16: General ledger reconciliation

The General feature ledger has 15 `verified` entries and one `partial` entry:
AutoFill & Passwords. The README had marked all 16 verified even though the
ledger records conditional visibility across account and management states as
open. Corrected the dashboard count and row to preserve that gap; no account,
profile, or device-management state was changed or probed. Source evidence is
in [the General catalog](re/general.md) and
[`general.features.json`](re/general.features.json).

## Session 2026-12-27: General headless static recheck

Rechecked the installed Golden Gate `GeneralSettings.appex` build and loaded
the arm64e slice in headless Ghidra. The AutoFill row label remains referenced
from the hub label switch, and managed-badge list refresh strings remain in
the binary. The available analysis did not recover a usable body for the row
visibility path, so conditional visibility across account and management
states is still unproven. Kept `hosted-autofill` partial and made no host
setting changes. Exact artifact digests and limits are in
[the General evidence](re/general.md#golden-gate-headless-static-recheck-2026-12-27).

## Session 2026-12-28: Appearance public token validation

Static review of the Appearance crate found picker and boolean inputs that
silently mapped unrecognized values to valid settings. `apply_field` now
accepts only the named enum values and `on` / `off`; invalid values return an
error before any setter runs. The public tokens already exposed by `ss2` and
Slint are unchanged. This source-only correction adds no Golden Gate Settings
acceptance credit; no build, tests, or host setting changes were made. Details:
[Appearance evidence](re/appearance.md#public-picker-token-validation-2026-12-28).

## Session 2026-12-28: Wallpaper public token validation

Static review found `all-spaces` treated any value other than `on` as `off`,
while invalid placement tokens reached the Fill Screen fallback. The crate
now accepts only `on` / `off` and the documented `fill` / `crop` / `fit` /
`stretch` / `center` tokens; invalid values return before the store setter.
`ss2` and Slint tokens are unchanged. This source-only correction does not
change feature status or add Golden Gate acceptance credit; no build, tests,
or host settings were changed. See [Wallpaper evidence](re/wallpaper.md#public-token-validation-2026-12-28).

### Wallpaper enum token validation follow-up

Static source review found `saver-mode` and `clock-large` also defaulted on
unknown input. The public setter now accepts only `automatic` / `custom` and
`on-saver-and-lock` / `on-lock-screen` / `never`; direct `set_large_clock`
calls follow the same contract. Invalid values return before a store write.
No token changed in `ss2` or Slint, and no build, tests, or host settings were
changed. Evidence remains in [Wallpaper public token validation](re/wallpaper.md#public-token-validation-2026-12-28).

### Wallpaper delay token round-trip follow-up

`ss2` formats non-minute screen-saver delays as `<seconds>s`, while the
crate's apply parser did not accept that getter token and silently used the
20-minute default for malformed input. The apply path now parses the getter's
seconds form, existing minute/hour forms, and `never`, with invalid, negative,
and overflowing values rejected before writes. The legacy parser signature
and Slint option list remain unchanged. No build, tests, or host setting
changes were made. Evidence: [Wallpaper public token validation](re/wallpaper.md#public-token-validation-2026-12-28).

## Session 2026-12-29: Wallpaper clock-weight validation

Static source review found that malformed clock-weight input silently selected
361 and out-of-range values were clamped before the administrator write path.
`apply_field` now rejects nonnumeric and out-of-range inputs and preserves the
documented 0…1000 range. The CLI get format and Slint cycle choices are
unchanged. This source-only correction did not invoke the privileged path or
change Settings; no build or tests were run. Details:
[Wallpaper evidence](re/wallpaper.md#clock-weight-token-validation-2026-12-29).

### Wallpaper gallery token validation

Randomly and Gradient now accept only public `on` / `off` tokens; dynamic
style accepts only `automatic` / `light` / `dark`. The previous setter accepted
boolean aliases or silently fell back to automatic. Public tokens and the
`ss2` / Slint surfaces are unchanged. This source-only correction did not
write wallpaper state or run build/tests. Details are in the
[Wallpaper token record](re/wallpaper.md#public-token-validation-2026-12-28).

### Wallpaper shuffle interval token validation

`set_shuffle_interval` now accepts only the public `SHUFFLE_INTERVAL_TOKENS`
values. Tolerant store-ID and shorthand parsing remains on the read side for
WallpaperAgent state. This keeps the write API aligned with the Slint cycle
and `ss2` public token list; no live state changed and no build/tests were run.
Source baseline and details: [Wallpaper token record](re/wallpaper.md#public-token-validation-2026-12-28).

## Session 2026-12-30: Appearance icon tint options

The icon tint setter previously wrote arbitrary strings although the Slint
control offered a fixed nine-item Settings picker. The crate now owns the
picker list, Slint uses it directly, and invalid values are rejected before a
preference write. Existing option spellings and the store value remain the
same. No build, tests, or host setting changes were made. Details:
[Appearance evidence](re/appearance.md#icon-tint-picker-input-validation-2026-12-30).

## Session 2026-12-19: Appearance store/API regression recheck

From clean source commit `ee6dcbac2898256762079e3eba920c766bf0a0ad`,
`cargo run --locked -p ss2 -- get appearance` read values on macOS 27.2.1
(26B131); paired read-only `defaults` reads matched the same Appearance keys.
No settings were written. This confirms current CLI/store consistency only,
not a new Settings AX or visual-effect acceptance result. GG #67 remains
partial; evidence and exact values are in
[the Appearance recheck](re/appearance.md#read-only-store-regression-recheck-2026-12-19).

## Session 2026-12-19: Wallpaper artifact provenance recheck

On macOS 27.2.1 (26B131), the Wallpaper appex still hashes to the recorded
universal binary SHA-256. Its Info.plist reports bundle version 313.1.14.401,
platform 27.2, build 26B112; the English warning and “Lock Screen Settings…”
CTA remain in `Localizable.loctable`. This confirms artifact identity and
localized copy, not the inline link's action. Headless Ghidra health was
unavailable during this pass, so the remaining live hit test stays open. See
[the static recheck](re/wallpaper-26B131-static.md).

## Session 2026-12-05

### Infra shipped this session

| Item | Path | Notes |
| --- | --- | --- |
| Local password stub | `passwd.file` (gitignored, mode 600) | User pastes password; agents pipe only — never echo |
| Secrets rule | `.cursor/rules/secrets-local.mdc` | Always on |
| Document-everything rule | `.cursor/rules/document-everything.mdc` | Always on |
| Repo RAG rule | `.cursor/rules/ss2-repo-rag.mdc` | Query before guess |
| Auth skill | `.agents/skills/local-host-auth/SKILL.md` | Consume `passwd.file` |
| Progress skill | `.agents/skills/ss2-progress-map/SKILL.md` | Map next slice |
| RAG skill | `.agents/skills/ss2-repo-rag/SKILL.md` | Index/search workflow |
| FTS MCP | `tools/ss2-rag/` + `.cursor/mcp.json` | `ss2-rag` stdio server |
| RAG docs | `docs/rag/README.md` | How to use |

### RE finding — Liquid Glass Tint Amount

| Field | Value |
| --- | --- |
| AX | `AXSlider` **Liquid Glass Tint Amount** |
| Store | **`NSGlassTintAmount`** float 0…1 (`NSGlassBuddyTintAmount` = buddy only) |
| Trap | `increment` 0.0→0.1→0.2; `set_value` no-op; `defaults -float` OK; restored 0 |
| Public | `liquid-glass-tint-amount` percent `0`…`100` |
| Crate / ss2 / Slint | Built + proven (`Kind::Slider`) |
| Status | **verified** — Settings↔crate both ways; baseline restored `0` |

### RE finding — Gatekeeper "Allow applications from" (PS-30)

| Field | Value |
| --- | --- |
| Live AX | One `AXPopUpButton` **Allow applications from**; menu = App Store / App Store & Known Developers / Anywhere |
| Model | Appex `+[SecurityHelper currentlyAllowedAppSource]` → `SecAssessmentControl(ui-status, ui-get-devid, ui-get-notarized)` → `AllowedAppSources.text` |
| Host | on / on / on → `app-store-and-known-developers` (matches popup) |
| Helper | `native/gkread.rs` → `ss2-gkread`; tokens `gatekeeper-*` on `ss2 get privacy` |
| Writes | Gated: `SecAssessmentControl` = -25293, `SPExecutionPolicy` = SPErrorDomain 4, `spctl --global-disable` = “confirmed in System Settings” |
| Status | **read verified**; write blocker recorded, crate returns `unsupported` |

### Host ops notes

- Multiple headless Ghidra @ 48G + orphan Frida helpers caused RAM thrash; kept analysis on `:8089` only.
- `swift scripts/ss2-ax-dump.swift` broken on 27.2 (`-target-arch-variant`); use Computer Use AX / `/usr/bin/swift` carefully.
- `AppearancePreferencesFramework` is DSC-resident; extracted binary at `/tmp/ss2-Appearance-arm64e`.

## Session 2026-12-06

### RE finding — Privacy deep links and decision events (PS-37)

| Field | Value |
| --- | --- |
| URL forms | `x-apple.systempreferences:com.apple.preference.security?Privacy_Camera`; `ss2://privacy?service=<alias|kTCCService*>[&client=<bundle|path>]` |
| Token source | `SecurityPrivacyExtension` `Privacy_*` strings plus `TCCServiceList.plist` `revealElementKeyName`; a token names a Settings group, not always one TCC service |
| Crate | `privacy::route_url -> PrivacyRoute { page, group, service, client, anchor }`; case-insensitive, `_`/`-` tolerant; unknown token errors; unit test covers every `PERMISSION_GROUPS` title |
| Public | `ss2 route <url>` prints `page`, `group`, optional `service`/`client`, `anchor`; Slint selects `field-index` for the group or named client at launch (running-instance delivery not implemented) |
| Settings write path | Appex imports `TCCAccessSetForBundle`, `TCCAccessSetForPath`, `TCCAccessResetForBundle/Path` under `com.apple.private.tcc.manager.access.modify = [kTCCServiceAll]`; it does **not** import `TCCAccessRequest` |
| Ad-hoc probe | `TCCAccessSetForPath(kTCCServiceCamera, /tmp/SS2TccRouteProbe, true)` from an unentitled binary returned `false`; no TCC row and no prompt |
| Return-to-app | `tccd` owns the synchronous `TCCAccessRequest` reply; after a decision it calls `-[TCCDServer publishAccessChangedEvent:forService:client:clientType:authValue:authReason:andKillClient:attributionChain:]` and posts `com.apple.tcc.access.changed` |
| Crate parity | Direct `sudo -n` DB writes bypass that method, so `reload_tccd` posts `com.apple.tcc.access.changed` after `killall tccd`; live grant/deny/remove of Accessibility 86→87→87→86 |
| Wall | Settings' manager entitlement cannot be reproduced ad-hoc (AMFI class); an in-flight prompt reply is tccd-only |

### RE finding — TCC snapshot correctness (PS-38)

| Field | Value |
| --- | --- |
| Old path | `fs::copy` of the live `TCC.db`; callers used `let _ = backup_db(…)`, so a failed snapshot did not stop the mutation |
| New path | `sqlite3 <db> ".timeout 5000" ".backup '<dest>'"` (online backup API) → `PRAGMA integrity_check` must be `ok` → `TccBackup { path, journal_mode, bytes }` |
| Fail-closed | Backup errors propagate; `HOME=/dev/null` refuses the write with the 86-row baseline unchanged |
| Host | system `TCC.db` is `journal_mode = delete` (not WAL); `user_version = 0` |
| Unit proof | `tcc_backup_uses_online_snapshot_under_wal` holds a WAL writer (`wal_autocheckpoint=0`) open and reads the committed row from the snapshot |
| Live proof | grant `kTCCServiceAccessibility:/tmp/SS2BackupProbe` → `TCC.db-1796603062-v0.db` (row absent); remove → `TCC.db-1796603087-v0.db` (row present); both `integrity_check=ok`, baseline restored |
| Public | `ss2 get privacy tcc-backup`, `tcc-backup-integrity`, `tcc-backup-journal-mode` (`privacy::TccBackupStatus`) |
| Status | snapshot verified; restore, code-requirement identity and the WAL checkpoint have since shipped |
| Regression fixed | catalog test sliced `src/main.rs` on a raw byte offset and panicked inside `—`; clamped to a UTF-8 boundary, which exposed `library-name` as a `Kind::Fixed` row for a `Set` key — now `Kind::Text` |

### RE finding — TCC code-requirement identity (PS-38)

| Field | Value |
| --- | --- |
| Store | `access.csreq` (read with `hex(csreq)`) |
| Model | `TccGrant.code_requirement` + `pinned()`; `code_requirement_state(service, client)` → `match`/`stale`/`unpinned`/`unknown` |
| Compare | Decode blob with `csreq -r <blob> -t`, resolve client, read `codesign -d -r-`, normalize whitespace |
| Bug fixed | `codesign` prints implicit/ad-hoc requirements as `# designated => …`; the bare-prefix parser returned `None`, so `csreq_blob` stored NULL. Both prefixes are accepted |
| Host | 83/86 system grants pinned; Xcode + Microsoft AutoUpdate helper `match`; re-signed probe `stale`; fresh grant of the re-signed binary stores 104 bytes and `match`es |
| Public | `ss2 get privacy tcc-csreq`, `tcc-csreq-missing`, `tcc-csreq:<service>:<client>`, `tcc-csreq-report` / `-match` / `-stale` / `-unpinned` / `-unknown` |
| Batch | `privacy::code_requirement_report()` walks both DBs once; report carries per-grant rows and prints each stale/unknown row. Live 86: 40 match, 2 stale, 3 unpinned, 41 unknown |
| Stale live | `org.prismlauncher.PrismLauncher` (Full Disk Access), `dev.shoji.ShojiCaptureWindow` (Screen Recording) — both re-signed after approval |
| Unknown live | Mostly uninstalled apps and removed `/nix/store` clients; path/bundle resolution fails, so `unknown` is reported rather than guessed |
| Status | identity read, single-row and batch verification verified; Settings↔tccd prompt after re-sign and unpinned-row policy open |

### RE finding — TCC snapshot restore (PS-38)

| Field | Value |
| --- | --- |
| Public | `privacy::restore_backup(path)` / `ss2 set privacy tcc-restore <absolute path>` |
| Guards | Canonical path must be inside the ss2 backup dir; snapshot `integrity_check=ok`; snapshot `user_version` == live; safety snapshot first; `.restore` under `sudo -n`; `quick_check` after; `killall tccd` |
| Live proof | clean 86-row snapshot → grant `/tmp/SS2RestoreProbe` (87) → restore pre-grant snapshot → 86, zero `/tmp/SS2*` rows, `quick_check=ok`, Xcode grants intact |
| Trap | Every snapshot is the **pre-write** state, so the newest snapshot undoes the last write and can resurrect a row a later write removed. Restore the snapshot created by the grant, not an older/newer one |
| Status | verified; every mutation now appends `PRAGMA wal_checkpoint(TRUNCATE)` |
| Checkpoint | `with_wal_checkpoint` appends the pragma to the same `sqlite3` mutation. Unit test holds a live WAL writer and asserts a zero-byte `-wal`; live grant/remove probe 86→87→86. On this host the journal is `delete`, so the pragma is a no-op |

### RE finding — managed / restricted environment (PS-39)

| Field | Value |
| --- | --- |
| Appex imports | `_CFPreferencesAppValueIsForced`, `_CP_CaspianProfilesAreInstalled`, `_CP_ManagedAccessibilityBundleIDs`, `_aa_isManagedAppleID` |
| Strings | "This setting has been configured by a profile.", "This setting cannot be changed because of an installed profile.", "Tooltip message when the setting is disabled by a profile" |
| Restriction keys | `com.apple.applicationaccess` `allowDiagnosticSubmission`, `allowSiriServerLogging`, `allowAppleIntelligenceReport` |
| Model | `privacy::ManagedStatus` + `forced_restriction` / `managed_restriction`; `CFPreferencesAppValueIsForced` decides ownership, not value presence |
| Live host | SIP off (mask 4207), MDM off, DEP off, Caspian off, 0 managed Accessibility bundles, admin user, three restrictions `none`; unmanaged TCC probe granted/removed 87→86 |
| Public | `ss2 get privacy managed-sip[-config]`, `mdm-enrolled`, `dep-enrolled`, `caspian-profiles`, `managed-accessibility[:<bundle>]`, `privacy-user`, `user-admin`, `managed-apple-intelligence-report`, `managed-diagnostic-submission`, `managed-siri-server-logging` |
| Guard | profile-owned analytics/Siri/Apple Intelligence writes and managed Accessibility grants return `Unsupported` before a store is touched |
| Wall | `profiles install -path` → "profiles tool no longer supports installs. Use System Settings Profiles to add configuration profiles."; live forced-value proof owed |
| Unit proof | synthetic `CFArray` of `CFString`s decodes; enrollment text parses both ways; unknown restriction tokens do not read a live key |

### RE finding — System Extension states (PS-34)

| Field | Value |
| --- | --- |
| Store | `/Library/SystemExtensions/db.plist` (`extensions[]`, top-level `developerMode`, `rebootRequired`, `extensionPolicies`) |
| State vocabulary | `sysextd` strings: `activated_disabled`, `activated_enabled`, `activated_enabling`, `activated_waiting_for_user`, `activated_waiting_to_upgrade`, `activated_waiting_to_upgrade_on_reboot`, `terminated_waiting_to_uninstall_on_reboot` |
| Crate | `privacy::system_extensions() -> SystemExtensionsStatus`; `SystemExtension::pending_approval()` (`activated_waiting_for_user`) and `restart_required()` (`*_on_reboot`); status `pending()` and `restart_required()` |
| Public | `ss2 get privacy system-extensions`, `system-extensions-pending`, `-developer-mode`, `-reboot-required`, `-policies`, `system-extension:<id>`; Slint System Software rows |
| Live host | 1 extension `GlobalProtectExtension` `activated_enabled`, pending 0, developer mode off, no reboot, 0 policies |
| Trap | Absolute absence of `rebootRequired` means no reboot is pending, not "unknown"; Settings only shows a restart notice when it is true |
| Wall | Approval/denial mutation and uninstall-on-reboot live in Login Items & Extensions; db.plist is read-only inventory |

### RE finding — Accessories state (PS-33)

| Field | Value |
| --- | --- |
| UI strings | `InputAccessoriesSettings` loctable: "ALLOW ACCESSORIES TO CONNECT", "Ask for new input accessories", "Always allow", "Automatically allow when unlocked", "CONNECTED ACCESSORIES", "Approved"/"Not Approved", plus SEP/hardware/password/external-volume/Setup Assistant/boot-arg/global-switch/profile disabled reasons |
| Store | `HIDRMDeviceState` on each `IOHIDDevice` in the IORegistry (`Allowed` = Approved) |
| Crate | `privacy::Accessory` / `accessories()` reads `ioreg -a -r -l -w 0 -c IOHIDDevice`, collapses interfaces by product/vendor/product/location, `approved = state == "Allowed"` |
| Live host | 4 rows: Apple Internal Keyboard / Trackpad (SPI, built-in), Headset (Audio), `als`, `wakehint` — all `Allowed` |
| Public | `ss2 get privacy accessories`, `accessory:<slug>`; Slint read-only Accessories group |
| Write wall | `com.apple.private.accessory-access` XPC service (`accessoryaccessd`); `InputAccessoriesSettings` is Swift-only (no ObjC selectors); `hidutil property --get HIDRM_PolicyEnabled` → `(null)` |
| Needed | external hardware for a non-built-in row; entitled helper or XPC protocol for approval |

### RE finding — Secure Token state (PS-35)

| Field | Value |
| --- | --- |
| Pane | Privacy & Security > Advanced, `Security/Sections/Advanced/SecureToken.swift` |
| Read | `/usr/sbin/sysadminctl -secureTokenStatus <user>` |
| Trap | The answer goes to **stderr** (`Secure token is ENABLED for user …`), not stdout; the shared stdout-only `output()` helper drops it |
| Crate | `privacy::secure_token(user)` / `current_secure_token()`; `parse_secure_token` maps ENABLED/DISABLED and leaves anything else `None` |
| Public | `ss2 get privacy secure-token` (`on`/`off`/`unknown`) and `secure-token-user`; Slint read-only Advanced row |
| Live host | `secure-token=on` for the effective user; `root` is DISABLED (not the pane's subject) |
| Write wall | Secure Token enable/disable is ADM/bootstrap-token gated (`kADMSecureToken*Keys`, `setSecureTokenAuthorizationEnabled:`); an entitled ADM helper is required |

### RE finding — FileVault-enabled users (PS-31)

| Field | Value |
| --- | --- |
| Store | `sudo -n /usr/bin/fdesetup list` → `name,uuid` per line (root-only) |
| Crate | `privacy::filevault_users()` through `privileged::output`; `parse_filevault_users` drops blank/malformed lines |
| Public | `filevault-users=<n>`, `filevault-user:<name>=<uuid>`; Slint FileVault users row shows count + names/GUIDs |
| Live host | 3 users (`alex`, `admin`, `8amps`) with stable GUIDs |
| Trap | `None` (printed `unknown`) means sudo was declined, not that FileVault has no users; never report zero on a read failure |
| Wall | Recovery-key/recovery-user mutation and enable/disable remain privileged disk operations |

## Replacement readiness snapshot

| Layer | State |
| --- | --- |
| Waves 0–9 sidebar inventory | Done (`sections.json`) |
| Golden Gate acceptance | 21/54 sections marked (`store-proven`/`partial`/`get-*`); 5 PS rows P/P/P — see Pages + `sections.json` |
| Queue tip | `docs/re/QUEUE.md` (Gatekeeper read parity landed; many PS partials remain) |
| Gated leftovers | `docs/re/REMAINING.md` |
| Build gate | `docs/re/golden-gate-build.md` (Screen Time write AMFI-blocked) |

### High-priority open (27.2)

1. ~~Prove `NSGlassTintAmount`~~ done (tint-amount).
2. ~~Wallpaper all-spaces OFF/ON~~ done (crate + Index + Settings OFF visual).
3. ~~**AutoFill & Passwords** pane writes~~ — trapped + crate + ss2/Slint (Safari container AutoFill* + DeleteVerificationCodes). Set Up Codes In GET-only.
4. Privacy: ~~advertising visibility/consent~~; ~~background security Splat off/on~~ (AX AutoUpdateSection); FileVault enable path (host already On — never disable).
5. ~~Re-run prove scripts after 27.2~~ — batch PASS 2026-12-06 (`docs/re/golden-gate-prove-2026-12-06.md`); AX both-way still owed for some panes.

## Next agent checklist

- [x] User filled `passwd.file` (2026-12-05; agents may pipe — never echo)
- [x] Trap tint slider → `NSGlassTintAmount` (increment commits; restore 0)
- [x] Implement crate + catalog + ss2 + Slint
- [x] `cargo build -p system-settings-core -p ss2 -j4` + `ss2 get/set` prove
- [x] Crate write → Settings AXSlider `0.5` after relaunch
- [x] `appearance.features.json` → `verified`
- [x] `cargo check -p system-settings -j4` (Slint + tint slider field) OK
- [x] Wallpaper all-spaces OFF Settings→Index trap (+ artifact); restore ON
- [x] Implement crate `set_show_on_all_spaces(false)` + catalog Access::Set + ss2/Slint
- [x] Prove: build + `ss2 set wallpaper all-spaces off|on` (Index 1 space / 1 ManagedDisplayID; Settings AX OFF after crate off; restore on)
- [x] AutoFill deep-link + pane inventory + features.json identified rows
- [x] Store leads → proven: Safari container `AutoFillPasswords` / `AutoFillFromiCloudKeychain`; `DeleteVerificationCodes` both OTP+MobileSMS
- [x] Frontmost Swift AX trap AutoFill master + from + Delete After Use (restore probes)
- [x] Implement `passwords` module + catalog + ss2 + Slint; `defaults write` container path only
- [x] Advertising consent: `ss2-adread acknowledge` + `advertising-acknowledge-consent run` → toggle visible; GET consent-ack/latest/onboarding
- [x] Live Settings: Apple Advertising pane shows **Personalized Ads** after ack (AX); crate on/off ↔ model; unit test + Slint check OK
- [x] Prove passwords crate↔AX after relaunch (master/delete off→0; restore on; Safari keys intact)
- [x] Background Security: ss2 off/on ↔ SplatEnabled ↔ AutoUpdateSection AX
- [x] FileVault On chrome inventory (`FileVault_Toggle=1`, Recovery Key Show); enable path deferred (never FV-off)
- [x] GH Pages sync: pushed `c929cf0` passwords, `b27a865` splat, `d16b44c` FileVault chrome
- [x] GG prove scripts batch + appearance tint / wallpaper all-spaces / ads / passwords GET (`docs/re/golden-gate-prove-2026-12-06.md`)
- [x] Fix `prove-desktop-dock.sh` restore from captured baseline (was hardcoding `autohide=off`)
- [x] Appearance tint crate→AX both-way on GG (bounce + cold relaunch); wallpaper all-spaces store; iCloud Analytics UI trap + AuthKit SET lead in `ss2-aamgmt` (AMFI 137 wall)
- [x] **GG 54/54 marked** — 24 store-proven + 30 get-proven
- [x] Set Up Codes In = LS `otpauth` handler (`passwords`); crate GET/SET + clients synced
- [x] Privacy location Safari client never↔allow on GG; Gatekeeper write still Settings-gated
- [x] `ss2-idms` AuthKit-only helper wired (still AMFI SIGKILL on SET); privacy.features analytics note updated
- [x] Appearance `accessibility-settings-link` nav handoff → verified (Seeing_Display)
- [x] Wallpaper Screen Saver… / Clock Appearance… nav → verified (child stores already trapped in wallpaper.md)
- [x] sleep-timing-warning predicate live both ways (idleTime 1200 hide / 7200 show; restore 1200); Lock Screen Settings CTA = inline StaticText (partial)
- [x] AI Report upward 15m→7d: commit on **Go Back** (604800); **Report Duration** verified; **Export Activity** split as `unimplemented` (red) — never green-wash pane
- [x] Ledger honesty: treemap refuses `verified` notes that admit unfinished work; Advertising About sheets + Wi-Fi enterprise gaps split out
- [x] Meticulous demote: Catalog-only identify stubs → `catalogued`; caps-lock SET → `read`; summarize-previews → `partial`; Lock Screen Settings link → `unimplemented`; Proxies nav notes cleaned
- [x] Location Access Report: Age=0; row absent on Privacy root; Age plist write alone no-ops UI; CHANGE_* alert on LocationAccessReportModel
- [x] `ss2-locaccess` + crate/ss2/Slint `off`/`7-days` wired; GET Age ok; SET AMFI 137 (empty-sign times out)
- [x] RE error log: appex deaths → `Extension process \`…\` exited.` (`scripts/ss2-watch-pid.sh` / `ss2-frida-attach.py`; Privacy **69188**/**3930** backfilled)
- [x] Sharing honesty: was green-washed as SSH-only 100%; expanded ledger to Screen Sharing/VNC, File Sharing, ARD, Internet Sharing, etc. → `partial` / pct 5 (1 GET-proven SSH, rest unimplemented/identified)
- [x] Sharing GET traps: Screen Sharing ↔ `com.apple.screensharing`, File Sharing ↔ `com.apple.smbd`, Remote Login ↔ `com.openssh.sshd` (`launchctl print-disabled`); scutil Computer Name / Local Hostname; ss2 + Slint synced; SET still admin-gated (`partial` / pct 20)
- [x] Sharing Content Caching GET ↔ `AssetCacheManagerUtil` Activated (trap + restore deactivate); pct 25
- [x] Sharing Media Sharing GET ↔ `com.apple.amp.mediasharingd` (guest=`public-sharing-enabled`); Home Sharing needs AA sheet; pct 30
- [x] Sharing Remote Application Scripting GET ↔ `com.apple.AEServer` launchd; pct 35
- [x] Sharing Bluetooth Sharing GET ↔ `IOBluetoothPreferenceGetServicesEnabled`; pct 40
- [x] Sharing Printer Sharing GET ↔ `cupsctl _share_printers`; pct 45
- [x] Sharing Remote Management GET ↔ `RemoteManagement.launchd` (`enabled`/absent); On owns Screen Sharing; restored Off; pct 50
- [x] Sharing Internet Sharing GET ↔ `com.apple.nat` `NAT.Enabled` (need share-to iface before master; Turn On sheet); restore Off; pct 55
- [x] Sharing media nested GET + guests/photos/library SET (plist); internet from/to GET; AMPSharing UI wake still open; pct 60
- [x] Lock Screen Settings CTA: preference URL opens Lock Screen pane; crate `lock-screen-settings run`; attributed-link click still open (partial)
- [x] AMPSharing SPI named: `AMPSPublicSharingPrefs setEnabled:withReply:` in SharingPrefsExtension (Frida); live instance SET still next
- [x] AMPSharing on 26B131: synthetic facade setup constructed guest prefs with `AMPLSharingClient`, then both synthetic probes failed with `PAC_EXCEPTION` on Frida's JS thread. Guest flag stayed `0`. A fresh open without Frida reproduced the blank sheet; host logs show extension request completion and connection teardown, not the cause.
- [x] Media Sharing detail later rendered on 26B131. Native guest on/off entered `AMPSPublicSharingPrefs setEnabled:withReply:` and the library agent logged `setPublicSharingState`; the daemon accepted the library agent as its peer. CLI off changed the flag but not the live sheet. Native off restored baseline.
- [x] Sharing agent admission on 26B131: arm64e listener checks signed `com.apple.amp.library.sharing` before exporting the service. This does not establish a callable writer for `ss2`.
- [x] Guest sharing: removed the plist-only SET. Crate points callers to native Settings, `ss2` rejects writes as report-only, and Slint shows a fixed row. GET remains supported.
- [ ] Guest sharing write parity: no authorized route verified. Require proof both ways before restoring SET.
- [x] Library Name on 26B131: Done called `AMPSSharingPrefs setSharedLibraryName:withReply:` and updated crate GET. CLI plist SET did not change the live field even after a clean Settings relaunch. Original name and Off state restored; removed false-success SET across clients.
- [ ] Library Name write parity: needs a supported service path that agrees with native Settings.
- [ ] Next Sharing candidate: verify the photo sharing write path independently, or inspect Bluetooth receive/browse options when hardware is available.

### RE finding — Automation sender→target grants (PS-22)

| Field | Value |
| --- | --- |
| Store | Per-user `TCC.db` `access` rows with `service = kTCCServiceAppleEvents` |
| Path | Golden Gate moved the user DB into `ProtectedSystem/<container UUID>/Data/Library/Application Support/com.apple.TCC/TCC.db`; `$HOME/Library/Application Support/com.apple.TCC/TCC.db` is gone and `REG.db` still lists it |
| Resolve | Scan `ProtectedSystem` for a `com.apple.TCC/TCC.db` owned by `libc::getuid()`, take the newest mtime; no uid, login or UUID hardcoded |
| Row | `client` = sender bundle id (`client_type 0`) or absolute executable path (`client_type 1`); `indirect_object_identifier` = controlled bundle id (`indirect_object_identifier_type 0`); `csreq` = sender requirement |
| Required blob | `indirect_object_code_identity` must hold the **controlled app's** requirement (`FADE0C00…`). A pair without it is silently dropped: rows=10/calc=1 invisible, blob added → calc=2 visible, no `tccd` restart |
| Appex strings | `createAppDataAuthorizationRecord: No indirect object in record`, `indirectObjectIdentityDict: Missing indirect object`, `Indirect object is not a bundle identifier` |
| Crate | `automation_grant(sender, target, allow)` writes pair + target identity; `reset_automation_grant` sets `auth_value 1`; `remove_automation_grant` deletes; `TccGrant::automation_visible()` mirrors the pane filter |
| Public | `ss2 get privacy` prints `automation:<sender>:<target>=on|off`; `ss2 set privacy <key> on|off|ask|remove`; Slint shows `Sender → Target` |
| Live proof | Settings switch moved Cursor→Preview `2→0` in the DB; `ss2 … on` moved the live switch `0→1`; inserting `Terminal→Calculator`/`Finder` added a tenth group; removing both restored 9 groups / 219 rows |
| Reload | `killall tccd` does not restart Golden Gate's user or system `tccd` (SIGTERM ignored, PIDs unchanged); `launchctl kickstart -k gui/<uid>/com.apple.tccd` does replace the user instance. The Automation pane re-reads committed DB state on load, so no restart is needed there |
| Enforcement | `OpenCode → System Events` off → `osascript` fails `-1743 Not authorized to send Apple events`; on → the same command succeeds. TCC attributes the event to the responsible GUI app, so toggling the `/bin/zsh` row did not change it |

### RE finding — Location System Services read-only detail (PS-26)

| Field | Value |
| --- | --- |
| Sheet | Location Services → System Services: nine toggles plus the Control Center location-icon option |
| Labels / AX | `Alerts & Shortcuts Automations`, `Suggestions & Search`, `Setting time zone`, `System customization`, `Significant locations & routes`, `Find My Mac`, `Home`, `Networking and wireless`, `Mac Analytics`; AX ids are `<label>_Toggle` and `System_Services_CLMenu_Toggle` |
| State store | **Not** `clients.plist` `Authorized`: `locationd` holds the gating map and Settings promotes/demotes bundles through the entitled `CLInternalService -promoteSystemServiceWithBundlePath:` path. Every press raises “Privacy & Security is trying to modify your system settings” |
| Store diagnostic | 16 `isSystemService` entries; no `BundleId`/`BundlePath`/`Executable`, so the name comes from the `p/...` LocationBundle/framework path in the key. `Authorized` true=allow, absent=ask, false=never |
| Crate | `location::SYSTEM_SERVICE_ROWS` (10 rows, kebab slugs, labels, AX ids); `location::system_clients()` for the store rows; `location::system_client_key()` prefixes `location-system-client:` |
| Public | `location-system-services` + `location-system-service:<slug>=settings-only`; `location-system-clients` + `location-system-client:<key>=allow|ask|never`; every write `Unsupported`; Slint shows the 10 Settings rows as fixed |
| Evidence | Appex arm64e thin slice literal pool re-confirms the labels/identifiers; `Suggestions & Search` = CoreParsec display name, `Find My Mac`/`Mac Analytics` = `Localizable.loctable`; host sheet baseline was restored with no `Authorized` diffs |

### RE finding — Device Control and Data Access is the renamed Accessibility category (PS-17)

| Field | Value |
| --- | --- |
| Observed row | Live Privacy base pane draws `Device Control and Data Access` (AX `Device Control and Data Access_Navigator`, alphabetically where Accessibility used to be) |
| Resolution | `Localizable.loctable` key `ACCESSIBILITY` → `Device Control and Data Access`; `ACCESSIBILITY_EMPTY_APP_LIST` still says "Applications that have requested access to control your computer will appear here." |
| Class | `TCCServiceList.plist` entry `{serviceClass: TCCServiceAccessibility}` has no `serviceName`, so the class supplies `ACCESSIBILITY` (the `missing 'serviceName' key` log). `SecurityPrivacyExtension.TCCServiceAccessibility`, source `TCCServiceAccessibility.swift`, `isAppPathManaged(appPath:managedBundleIDs:)` |
| Identity | AX navigator/id and the URL token do **not** change: `Device Control and Data Access_Navigator`, `Privacy_Accessibility`, serviceClass `TCCServiceAccessibility` |
| Services | `kTCCServiceAccessibility` + `kTCCServicePostEvent`; no `SystemPolicyAppData` symbol in `TCCServiceAccessibility.swift` |
| Files & Folders | `PrivacyServicesProvider.swift` adds `SystemPolicyAppDataDetailed` and `FileProviderDomain` beside the five folder services; `FILE_ACCESS_COMBINED_SUMMARY` says "files, folders, and other app data". `kTCCServiceSystemPolicyAppData` now files under Files & Folders with an App Data scope; `FileProviderDomain` stays a lead |
| Crate | Renamed the `PERMISSION_GROUPS` title and `URL_ROUTES` entry; `ss2 route …?Privacy_Accessibility` prints `group=Device Control and Data Access`; Slint uses the same title |
| AX wall | Golden Gate's `System Settings` app element is its own AX child (`AXApplication -> AXApplication`); `kAXWindowsAttribute` returns that same app element and the real window's children are only `[app, AXMenuBar]`, so the pane body is unreachable from the external AX API on this host. Dump tool now starts at windows, guards the self-loop and truncates, but a nested live capture still needs inject/Frida |

**Safety:** never authorize Lockdown Mode, erase/reset, FileVault off, Startup
Disk bless, or other host-breaking sheets — even with `passwd.file`.

**Load:** when overload, auto **wait + wake** via
`scripts/load-hold-until-ready.sh` + `notify_on_output` (`AGENT_LOAD_READY_*`).
Never ask the user to continue after cooldown. Rule: `load-wait.mdc`.
