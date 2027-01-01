---
name: macos-settings-re
description: >
  Reverse a macOS System Settings pane or control to 100% in system-settings-core
  (inject, dump, trap, Frida, entitled Rust helper, ss2 + Slint sync). Use when
  reversing, RE, injecting, dumping views, trapping prefs, attaching Frida,
  opening an appex, implementing get/apply_field, Touch ID / Wallpaper / Wi-Fi /
  Screen Time / users, or claiming a section is done. Also use when the user
  names a Settings English label, a store key, or a nested sheet.
---

# macOS System Settings → Rust

Read this skill **before** catalog, inject, Frida, crate write, or “100%”.
Essay + ceiling: `docs/re/LEARNINGS.md`. Loop: `docs/RE-WORKFLOW.md`.
Inject: `docs/re/views/INJECT-SWIFTUI.md`.

Host: Tahoe 26.5.x, SIP off, arm64e. Product: `system-settings-core`.
Clients: `ss2` + Slint. Hooks/Frida = discovery only.

**Facts-first laws** (always): `.cursor/rules/re-facts-first.mdc`. No `du`/path
heuristic as parity; no `verified` without trap; XPC/daemon data needs inject/trap.
Storage `du` + `optimize-storage` ≠ iCloud was the reference mistake — do not repeat.

## Do first

```
Task Progress:
- [ ] Read this skill (now)
- [ ] vibe_health — say so if HTTP down; do not block
- [ ] Disk catalog (loctable / Info.plist / strings)
- [ ] Inject dump host + appex (follow NSRemoteView)
- [ ] One-control trap + restore
- [ ] Frida only if store or call order still blank
- [ ] Ghidra for IMP/ABI only
- [ ] Implement committed store (helper only if AMFI refuses)
- [ ] Both-way verify (Settings ↔ crate)
- [ ] Sync catalog + ss2 + Slint (same tokens)
- [ ] File docs/re/<id>.md + features.json
- [ ] Restore host baseline
```

Skip a layer only when a cheaper layer already named the store.

Wallpaper: **port** `macos-wallpaper-daemon-rse`. Do not re-RE.

## Non-negotiable

1. Product is the **store**, not Apple chrome. Same commit Settings writes.
2. Open → snapshot → guess is **not** RE. AX + Ghidra name candidates.
   Inject + Frida + before/after trap name the commit.
3. Public edge: `on`/`off` + kebab. Store ints stay in the section module.
4. Prefer crate write (`wifi.rs`). Entitled **Rust** sidecar
   (`native/*.rs` + `.entitlements`) only when AMFI refuses unsigned
   (`4097`, empty identities, `NotPrivileged`). No new `.m`/`.swift`.
5. Live Settings is the spec (loctable English, Frida call order).
6. Crate-only apply is not done. Last step = clients-sync.
7. No host defaults (`8amps`, uid `503`, Finger/Watch UUID, `$HOME`).
   Resolve live user or **error**.
8. **No assumption backends** (`re-facts-first.mdc`). Shell walks and related
   plists are not Settings index/XPC parity. Label fallbacks; reset ledger %.
8. Product Rust never `osascript`. Finish the trace file before product
   patches. One control per trap. Restore probes.

`sections.json` `pct: 100` can be sidebar inventory. Replacement-ready =
dump + trap + crate + both-way AX + clients in sync.

## Fastest order

```
0. vibe_health
1. Disk catalog          5–15 min   stop: label + bundle exist
2. Inject dump           5–15 min   stop: nested tree in artifacts/view-dumps/
3. One-control trap      5–20 min   stop: before/after on one store
4. Frida if blank       15–45 min   stop: named selector + args
5. Ghidra IMP/ABI       as needed   HTTP down → strings / .tbd / Malimite
6. Implement store
7. Both-way verify + restore
8. Sync ss2 + Slint
```

### Commands that work

```text
open x-apple.systempreferences:<bundle>

# Apple Account devices — AuthKit, not AADeviceList
# SS2_AAMGMT_DUMP=1 prints AKRemoteDevice selectors; never bake host names
target/debug/build/system-settings-core-*/out/ss2-aamgmt devices

# Family member Apple Account photos — FAProfilePictureStore, not Images
# SS2_AAMGMT_DUMP=1 prints FAProfilePictureStore selectors
target/debug/build/system-settings-core-*/out/ss2-aamgmt family-photos

# Family home extras — FMFSession location token + checklist count (when present)
# SS2_AAMGMT_DUMP=1 prints FMFSession / FAFamilyViewContext / checklist classes
target/debug/build/system-settings-core-*/out/ss2-aamgmt family-home

# Share iCloud Analytics — AuthKit IDMS (same as PrivacyAnalyticsService)
# GET also via crate Accounts4.sqlite; SET needs this helper (AMFI may SIGKILL)
target/debug/build/system-settings-core-*/out/ss2-aamgmt icloud-analytics
target/debug/build/system-settings-core-*/out/ss2-aamgmt icloud-analytics on|off

# 27.2 AX when swift -target-arch-variant breaks — tiny C ApplicationServices probe
# clang -O2 -framework ApplicationServices -framework CoreFoundation -o /tmp/ss2-ax-slider …
/tmp/ss2-ax-slider "$(pgrep -x 'System Settings' | head -1)"

# arm64e Swift dylib — Rust cdylib is rejected by dyld
bash crates/system-settings-hook/native/build-swiftui-dump.sh
env DYLD_INSERT_LIBRARIES=$PWD/target/debug/libss2_swiftui_dump.dylib \
  SS2_VIEW_DUMP_DIR=$PWD/artifacts/view-dumps \
  SS2_HOOK_LOG=/tmp/ss2-hook.log \
  SS2_VIEW_DUMP_REQUEST=/tmp/ss2-dump.request \
  "/System/Applications/System Settings.app/Contents/MacOS/System Settings" &
echo '<pane>' > /tmp/ss2-dump.request

# Frida: keep stdin open or CLI exits and drops hooks
# Attach the APPEX pid, not only System Settings (NSRemoteView)
# ALWAYS watch the appex — if it dies, LOG (do not silent-continue):
#   Extension process `Privacy & Security(69188)` exited.
scripts/ss2-watch-pid.sh --appex SecurityPrivacyExtension 'Privacy & Security' &
# Prefer wrapper (logs detach/death → artifacts/re-errors.log):
scripts/ss2-frida-attach.py --appex SecurityPrivacyExtension \
  --label 'Privacy & Security' --objc-bridge --script artifacts/frida/<slice>.js
# Raw CLI still needs the watch-pid side process:
sleep 86400 | sudo -n /tmp/ss2-frida-tools/bin/frida -p <appex-pid> \
  -l artifacts/frida/<slice>.js -o /tmp/ss2-re/<slice>.log

# agent-device: open app, then URL. Serial mutate. Confirm bundle id.
# com.apple.systempreferences — not Agent Device Runner

# AX dump / press (no agent-device). Settings must be frontmost first.
# On 27.2, if swift scripts fail (-target-arch-variant), use Computer Use AX instead.
open -a "System Settings"
swift scripts/ss2-ax-dump.swift | rg 'privacyAndSecurity|Location_Services_Toggle|Safari_Toggle'
swift scripts/ss2-ax-press.swift 'AXButton|Location_Services_Toggle'

# Repo evidence RAG before guessing a store
python3 tools/ss2-rag/search.py 'NSGlassTintAmount'
# Admin auth without prompting the user (gitignored)
# PASS=$(awk '!/^[[:space:]]*#/ && NF{print; exit}' passwd.file)

# Location master: authoritative read (CLLocationManager), not the plist
target/debug/build/system-settings-core-*/out/ss2-locread   # prints on|off

# Sharing pane toggles (Screen Sharing / Remote Login / File Sharing):
# GET = launchctl print-disabled — NOT `launchctl print … state=running`
# (on-demand Bonjour listeners idle while Settings shows on).
launchctl print-disabled system | rg 'screensharing|sshd|smbd'
# Trap: flip AX checkbox → admin sheet → diff
# /var/db/com.apple.xpc.launchd/disabled.plist (false=on, true=off).
# Auth sheet without echoing secret:
# /tmp/ss2-ax-auth <System Settings pid> passwd.file
ss2 get sharing

# Gatekeeper "Allow applications from": same SPI Settings reads
target/debug/build/system-settings-core-*/out/ss2-gkread   # assessments/devid/notarized/source
target/debug/build/system-settings-core-*/out/ss2-locaccess status|set 7|off
# Location Access Report — CLLocationAccessRecorder; public off|7-days

# locationd store: write, then restart locationd *then* cfprefsd
sudo -n killall locationd; sleep 0.7; sudo -n killall cfprefsd

# cstring xref when GhidraVibe get_xrefs_to says "No references found"
# (resolves __TEXT and the universal-binary slice; read-only)
scripts/macho_xref.py \
  /System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex/Contents/MacOS/SecurityPrivacyExtension \
  "Require an administrator password to unlock each System Settings pane"

# Advanced pane-password store: authorizationdb, readable without sudo
for r in system.preferences system.preferences.energysaver \
  system.preferences.network system.preferences.printing \
  system.preferences.sharing system.preferences.softwareupdate \
  system.preferences.startupdisk system.preferences.timemachine; do
  printf '%s ' "$r"
  security -q authorizationdb read "$r" | \
    /usr/bin/plutil -extract class raw -o - - 2>/dev/null
done
```

Re-resolve appex pid after Settings relaunch. First Frida attach can
recycle the extension.

## Ledger honesty (Pages / treemap)

`state=verified` = **whole** Settings control done. Never bury
“Export Activity remains unimplemented” (or any sibling gap) under a green
card. Split a sibling feature with `state=unimplemented` (red) or demote the
parent to `partial` / `read` / `catalogued`.

Forbidden under `verified` notes (build fails): unimplemented, handoff surface,
still open, Catalog-only, Wave crate waits, does not persist, GET identity,
did not expose/appear, crate gap, AMFI blocks claim, …

Catalog-only sidebar stubs → `catalogued`. GET-only walls → `read`. Visible
Settings actions with no crate path → `unimplemented` (red). Atlas shows
unimplemented explicitly.

## What works best (use this ranking)

1. Loctable / AX English first. Do not invent copy.
2. Inject dump of the **nested** sheet (home AX is the sidebar).
3. Narrow Frida, persist session, log to file. Method-only. No XPC/notify
   interpose on an appex unless a prior session proved it safe. **If the
   appex dies** (`script has been destroyed`, pid gone, Settings toast
   “Extension process … exited”), **log it** to stderr +
   `artifacts/re-errors.log` in the form
   `Extension process \`Privacy & Security(<pid>)\` exited.` then relaunch
   before the next probe. Silent continue after an appex kill is forbidden.
4. One live user session as spec for stateful sheets (enroll, pairing).
5. Trap + restore. Host baseline is part of the method.
6. Entitled Rust twin when AMFI says no. `objc_rt` + `rustc` + codesign.
7. Ghidra as partner, not opener. `LAPolicy` immediates, IMP encodings.
8. agent-device for drive/verify only.

**Do not start with:** Ghidra-only ship; AX-only plausible plist; broad
`log stream`; hook every `BK*`; proto chrome before crate token;
`osascript` on the product path.

## Failure table

| Symptom | Cause | Fix |
| --- | --- | --- |
| Sharing Screen Sharing / SSH GET says off while Settings shows on | Used `launchctl print … state=running` / pid — on-demand listeners idle | `launchctl print-disabled system` / `disabled.plist` (`false`=on, `true`=off). Labels: `com.apple.screensharing`, `com.openssh.sshd`, `com.apple.smbd`, `com.apple.AEServer` |
| Remote Management On/Off store unknown | kickstart -q silent; RemoteManagement.plist sparse | `/Library/Application Support/Apple/Remote Desktop/RemoteManagement.launchd` text `enabled` when On, **absent** when Off. Cross-check `ADMARDConfig.isARDOn`. On owns Screen Sharing UI |
| Internet Sharing master checkbox disabled / no NAT write | Need ≥1 “To devices using” iface checked first; then Turn On confirm sheet | Trap `/Library/Preferences/SystemConfiguration/com.apple.nat.plist` → `NAT.Enabled` + `SharingDevices`. Restore Off after probe (network impact) |
| Media Sharing guest SET writes plist but the live sheet stays unchanged | On 26B131, the native path sends the change through the library agent; a plist-only write did not reproduce that behavior | Keep GET from `public-sharing-enabled`. Reject plist-only SET across the crate, CLI and Slint. Use native Settings until an authorized write is proven against both daemon and Settings state |
| Library Name changes in the field but not in `ss2 get` | On 26B131, field `confirm` did not commit this edit; sheet **Done** called `AMPSSharingPrefs setSharedLibraryName:withReply:` | With sharing Off, set the field then click Done and compare the store. A CLI-only plist edit still did not reach the field after a full Settings relaunch; keep the CLI and Slint row read-only |
| Media detail shows only Help + Done; `ObjC.choose` finds no prefs instances | `SharingPrefsExtension` can load the classes without creating the view; cause of the blank remote view unknown | Dismiss with Done. Check host and extension logs before another retry. Attach by fresh local PID (`-p`, not `-U`); the extension may exit while the sheet stays open |
| Synthetic AMPSharing calls disconnect Frida before setter/reply | On 26B131, matching `.ips` reports show `PAC_EXCEPTION` on `gum-js-loop` at `objc_msgSend` inside AMPSharing; a normal open without Frida also showed the blank sheet | Separate the two failures. When the sheet renders, dismiss the informational alert and use `scripts/ss2-sharing-guests-observe.js` on the fresh extension PID. The real toggle calls `setEnabled:withReply:` and `AMPLibraryAgent` logs `setPublicSharingState`; the daemon sees the library agent, not the extension, as its peer |
| Library-agent listener disassembly shows `bad cfstring ref` and unnamed calls | On 26B131, `otool -tvV` does not annotate that CFString or the selector stub | Resolve the CFString's data pointer via `otool -s __DATA_CONST __cfstring` and its text from `__TEXT,__cstring`; use `llvm-objdump --macho --disassemble --section=__objc_stubs` for selectors. This identified `valueForEntitlement:` checking `com.apple.amp.library.sharing` before the listener exports the interface |
| BT Sharing receive popup ≠ `IOBluetoothPreferenceGetOBEXFileHandling` | UI “Ask What to Do” left Get at prior int; Set(n) persists but sheet may ignore until unknown notify | Trap with master On + Done; Frida Settings path before shipping kebab map. Do not invent enum from Set alone |
| Lock Screen Settings CTA has no AXButton / click miss | Inline attributed link inside warning StaticText | Target URL = `x-apple.systempreferences:com.apple.Lock-Screen-Settings.extension` (LockScreen.appex). Crate `open` that URL. Close sheets before open. Attributed hit-test separate |
| Catalog says 100% after an OS upgrade, but setters remain withheld | Inventory milestones and GET-only/identify rows were marked verified; old-build proof was treated as current | Preserve historical proof, record current OS/build, inventory missing controls before calculating percentages, and track Rust, Slint and current-build bidirectional acceptance separately in README |
| Crash on first event | Wrong IMP (`v@:@@` vs `v@:IQ`) | Encoding from live method, not selector words |
| BiometricKit error 1 | `setUserID:` got `NSNumber` | `unsigned int` / `getuid()` |
| createEnroll nil | Descriptor as device | `touchIDDevice` or `deviceWithDescriptor:error:` |
| Edges / op B deaf | Started inside finish cb | Cancel → ~400ms → start; ignore cancel fail |
| Edges never finish / no name sheet | Waited for extend `finishedWithIdentity:` / `percentCompleted:` — those do **not** fire. Settings: 6× `extendEnroll:hasUpdated:` YES → cancel → `_finishEnrollmentPhaseTwo` | Count hasUpdated YES; at 6 cancel + phase `name`. Ignore fail/interrupt after `done`. Cap-at-95 forever is the bug |
| Edges glyph flashes “done” | `phase=edges` published with place’s `percent=100` for ~400ms; rim shader treats 100 as every ring lit | Zero percent in the same status write as the phase flip. Rim: inner rings stay at rest until `name` |
| Proto sidebar ≠ Settings | Flat catalog dump; Passwords / About / Software Update as top-level; no plist groups | `Sidebar124.plist` groups; `shown()` hides hardware-absent; General `hosted_bundles` only as Enter children. No third-party catch-all (Wawona) |
| Apple Account hub labels wrong | Used AppleIDSettings `NAVIGATION_*` (`Name, Phone, Email` / `Password & Security`) | Live pane is AppleAccountUI `SPYGLASS_SPECIFIER_*`: Personal Information, Sign-In & Security, Payment & Shipping. iCloud nested = iCloudSettings `TITLE_SAVED_TO_ICLOUD` + dataclass toggles |
| Apple Account devices hardcoded | MobileMeAccounts / informationcache have no device name list | `AADeviceList` + `AAAccountManager` (delegate, `refreshDeviceList`). `initWithAccountManager:` / `initWithAccount:` throw if the manager is not AIDA (`objectForKeyedSubscript:` on NSArray). Never bake this host's device names |
| Apple Account photo missing | No photo in informationcache / MobileMeAccounts | `~/Library/Caches/AAProfilePicture_<AccountUUID>.png`. UUID = live `MobileMeAccounts` `AccountUUID`. Login `dscl Picture` is fallback only. Never bake this host's UUID |
| Apple Account photo is 8-ball / login pic | `~/Library/Caches/AAProfilePicture_<UUID>.png` is Setup Assistant's copy of the **local** user picture. Live Settings writes the iCloud photo into the AppleIDSettings container | `~/Library/Containers/com.apple.systempreferences.AppleIDSettings/Data/Library/Caches/com.apple.systempreferences.AppleIDSettings/AAProfilePicture_<AccountUUID>.png`. Never `dscl Picture` / JPEGPhoto. Never SetupAssistant or `~/Library/Caches` root |
| Family member photo missing / same as login | CircleCache has no image blob. `FamilyCircle/Images` + `getMemberPhoto` are Address Book / login 8-ball | Settings Family uses **`FAProfilePictureStore`**. `initWithFamilyCircle:` then `fetchProfileImagesWithCompletion:` (spin main runloop) then `profilePictureForFamilyMember:pictureDiameter:` (CGFloat `d`). Returns **NSData** (not NSImage). `is-me` GET still AppleIDSettings container. Others: helper `ss2-aamgmt family-photos` → `FamilyCircle/ss2-member-photos/<altDSID>.png`. Public `member-picture:<altDSID>`. Never Images / leftover-assign / `dscl` |
| Family photos are 8-ball / local login pic | `FamilyCircle/Images/<altDSID>` and `familycircled` `getMemberPhoto` are `fallbackToLocalAddressBook:YES`. `AAUIProfilePictureStore` class is **missing**. `fetchFamilyPhoto…` completion is empty from the helper | Do not use Images or getMemberPhoto. `FAProfilePictureStore` is the live Settings class (AppleIDSettings string `sharedProfilePictureStoreForAccount:` is a different store). Reject bytes equal to `~/Library/Caches/AAProfilePicture_*.png`, SetupAssistant, or `FamilyCircle/Images/*`. Prefetch must `wait_timeout` + runloop spin — semaphore-only on main deadlocks |
| Apple Account devices empty / -4404 / -7042 | `AADeviceList` still `AppleAccount.Error -4404` after AIDA init. AuthKit `-7042` = `AKDeviceListRequestContext` missing `setAltDSID:`. Default helper TTL 3s can miss the first AuthKit fetch | `AKAppleIDAuthenticationController deviceListWithContext:error:` + context `setAltDSID:` from `ACAccount` `accountPropertyForKey:altDSID`. Result is `AKDeviceListResponse.deviceList` of `AKRemoteDevice` (`name`, `model`, `serialNumber`). Do **not** `valueForKey:` — `NSUnknownKeyException`. Skip `AADeviceList` unless AuthKit empty. `helper_devices` uses a 15s timeout |
| Apple Account device subtitle is product type | `AKRemoteDevice.model` is `MacBookAir10,1` / `Mac14,2` / `iPhone15,2`. SIMachineAttributes is stale (no Apple Silicon `Mac14,*`). SystemProfiler CPU Names is **this Mac's serial only** | `general::marketing_family`: classic prefix (`MacBookAir`/`iPhone`/`Watch`) then CoreTypes `com.apple.device-model-code` → `com.apple.macbookair-*`. `Mac14,2` → MacBook Air. Do not bake `hw.model` |
| Family present=off on a Family Mac | Guessed “no second Apple ID” | `FamilyCircle/CircleCache.plist` `is-member-of-family` + `family-members`. Role kebab: organizer/adult/child |
| Sweep stalls; `agent-device snapshot` hangs or fresh session says `DEVICE_IN_USE` | A killed sweep left its session (`ss2-gt`, `ss2-goldengate`) owning the macOS device; `session list` can still print empty | `agent-device close --session <owner>` (read the name from the error), kill leftover `RunnerTests/testCommand` + `AgentDeviceRunnerUITests-Runner`, then reopen. Give snapshots `--timeout 20000` so a wedged pane fails fast |
| `agent-device snapshot` returns only `Agent Device Runner` while System Settings is open; direct AX returns only the app node | An orphaned session-owned `AgentDeviceRunner` still owns the host event loop, or System Settings is backgrounded during an extension transition | Close only the task-owned session, inspect its runner PID/command, terminate only its orphaned runner, then activate/open the Settings URL and poll the native `AXUIElement` tree without repeating a row press. `scripts/ax-nav.py` is navigation-only; use `SecurityAgent` detection and stop if an auth sheet appears. |
| Sweep hangs past the timeout anyway | `subprocess.run(timeout=)` kills only the Python child; `agent-device` and its runner survive and hold the pipe | Start the child with `Popen(start_new_session=True)` and `os.killpg(os.getpgid(pid), SIGKILL)` on `TimeoutExpired`. Desktop & Dock reproduced this on Golden Gate |
| `agent-device snapshot` prints the previous pane after `open <url>` | Golden Gate paints the old extension first and the selected sidebar cell is often absent | Poll the snapshot 3–4 times without re-opening; accept only when a pane-specific content marker appears. `[selected]` alone is not a Golden Gate routing signal |
| GhidraVibe MCP namespaces missing but `:8089` healthy | Client discovery failed; analysis engine still runs | The engine answers plain GET: `/mcp/schema` lists every route; `/load_program` (POST JSON `{"file":…}`), `/decompile_function?address=0x…&program=<name>`, `/read_memory?address=0x…&length=N&program=<name>`, `/get_xrefs_to`, `/list_functions`. Thin the fat binary first (`lipo -thin arm64e`) or it imports as x86; pass `program=<loaded name>` to every call. Map a symbol with `nm -n` on the thin slice, then decompile by virtual address (base `0x100000000`). `create_function` first when the address is mid-function |
| `ss2-stmgmt` exits **137** (SIGKILL); no output; `lldb` says “process exited with status -1” | Golden Gate AMFI treats `com.apple.private.screen-time` as restricted. Ad-hoc dies at exec; Developer ID execs but is killed on the first `STManagementState` call. Not a build/sign bug | Screen Time **writes** need an Apple-granted entitlement (or `amfi_get_out_of_my_way=1` + reboot). Without the entitlement the helper runs and the XPC returns `ScreenTimeSettingsServiceClientError 0` — clean denial, not success. Reads (`ss2 get screen-time`) still work; do not claim write parity. Other private entitlements (BiometricKit, accounts) still run ad-hoc |
| `ss2-aamgmt` / `ss2-idms` icloud-analytics → **137** | Share iCloud Analytics SET is AuthKit `setConfigurationInfo:forIdentifier:forAltDSID:`. Thin `ss2-idms` (AuthKit-only + altDSID argv) still SIGKILL on ad-hoc 27.2.1; bare → 139 | GET via Accounts4.sqlite. SET = `ss2-idms icloud-analytics <altDSID> on\|off`. Do **not** SQL-only UPDATE. Claim SET only after helper survives AMFI + AX flips |
| AutoFill **Set Up Codes In** looks plist-empty | Not a prefs key — LaunchServices default handler for `otpauth` / `apple-otpauth` / `otpauth-migration` | `LSCopyDefaultHandlerForURLScheme` → bundle (`com.apple.Passwords` → public `passwords`). SET = `LSSetDefaultHandlerForURLScheme` on all three schemes. AX menu lists only installed handlers |
| Location Services treated as TCC | `TCCServiceList.plist` names it, so assumed a `kTCCServiceLocation` grant | It is **`locationd`**: `/var/db/locationd/clients.plist` per-client tri-state `Authorized` (true Allow / key absent Ask / false Never) + ByHost `LocationServicesEnabled`. Public `location:<bundle>` and `location-enabled`; do not fake a TCC row |
| Location master write looks applied, reads back off | Wrote ByHost plist and restarted only `locationd`; it started from a stale `cfprefsd` cache | Write plists → `killall locationd` → ~700 ms → `killall cfprefsd`. Verify with `ss2-locread` (`CLLocationManager.locationServicesEnabled`), never the plist alone |
| Location master toggle in Settings prompts for a password | Settings gates the master switch behind administrator authorization (“Enter your password to continue with Privacy & Security.”). Per-app switches do not | Crate write is non-interactive (`sudo -n`); return an explicit error when the effective state does not change. Do not claim parity without passwordless sudo |
| Background Security Improvements assumed to be `autoUpdateEnabled` / TCC | Appex strings named `com.apple.SoftwareUpdate` + `autoUpdateEnabled`, so the first pass looked for that key. Neither user nor system domain has it | Store is **`SplatEnabled`** in `/Library/Preferences/com.apple.SoftwareUpdate.plist` (system/any-user domain). Controller is `SUOSUSplatController` in `OSUpdate.framework` (`autoUpdateEnabled`, `autoUpdateManaged`, `setAutoUpdate:completion:`). `CFPreferencesCopyAppValue` on the user domain does **not** merge the system value: read with `defaults read /Library/Preferences/com.apple.SoftwareUpdate SplatEnabled`. Write with `sudo -n defaults write … -bool` then `killall cfprefsd`. Enabling is unauthenticated; disabling raises `SecurityAgent` (“…is trying to modify your Privacy & Security settings”) |
| `AXUIElementPerformAction(kAXPressAction)` on a confirmation sheet returns **-25205** | The sheet is a `ViewBridge` remote view. The button is in the host AX tree and `AXEnabled=true`, but the proxy refuses the action | Post a real click at the button’s `AXPosition + AXSize/2` (`CGEvent` mouse down/up). The click closes the sheet and raises the real `SecurityAgent` prompt. Dump `SecurityAgent`’s AX tree to read the authorization text; `AXPress` on the *Settings* tree will never show it |
| Settings toggle stays unchanged after a coordinate click | Assumed the click failed because the switch did not move | The click opened a **`SecurityAgent`** password sheet (separate process); the app sheet closes while authorization is pending. `pgrep -x SecurityAgent` / `ss2-ax-dump <SecurityAgent pid>` before concluding the action was lost |
| Privacy Indicators store “missing” from every plist | Grepped user/system prefs after reading only the appex symbols and found nothing | It is **`NSGlobalDomain` `SuppressPrivacyIndicatorOnExternalDisplays`**, written through SkyLight (`SLSSetSuppressPrivacyIndicatorOnExternalDisplays`) and flushed by WindowServer. Read the SPI, not a stale plist; `SLSAllowPrivacyIndicatorSuppression` gates the row (false on a built-in-display-only Mac, so no AX row exists to compare). The Settings switch is the inverse of the key |
| `swift script.swift arg` sees compiler flags as operands | A probe without `--` looked like it had an argument and silently performed a write | Pass operands after `--` and slice from the last `--`; otherwise a “read-only” Swift probe can mutate the store and invalidate the test |
| Analytics toggle store unknown after reading the appex | The pane links `CoreAnalytics` but neither `defaults find` nor `fs_usage` filtered to `cfprefsd` named the file | Press the row’s **AX identifier** (`Improve_Siri_Dictation_Toggle`, `Improve_Assistive_Voices_Features_Toggle`) with a generic AX script, snapshot `~/Library/Preferences` mtimes with `find -newer` before/after, then diff the one changed plist. Siri = `com.apple.assistant.support` `Siri Data Sharing Opt-In Status` (`1` on, `2` off); Assistive Voice = `com.apple.Accessibility` `AXSAudioDonationSiriImprovementEnabled` (`1`/`0`). Both are user domains, so no entitlement |
| Crate writes a Settings toggle but the open pane still shows the old value | The extension caches the checkbox value for the life of its process; a plist/CFPreferences write does not push into it | Quit and relaunch System Settings (or leave and re-enter the pane) before calling a two-way proof failed. A direct write plus relaunch did update both Analytics rows; an open pane did not |
| Apple Intelligence Report treated as report-only because the appex links `AppleIntelligenceReporting` | Symbol pass found `allowAppleIntelligenceReport` / `ReportDurationUIState` but no obvious plist, so the first pass called it a handoff surface | The writable control is the **Report Duration** popup. Select a duration, then `find ~/Library/Preferences -name '*.plist' -mmin -2`: the store is **`com.apple.AppleIntelligenceReport` `reportDuration`** in seconds (`0` off, `900` 15 minutes, `604800` 7 days), plus a cosmetic `lastChanged` stamp. A crate write to `reportDuration` followed by a relaunch renders the matching popup value |
| Screen Saver sleep-timing warning never appears / assumed needs `pmset` | Warning compares IOPM Display Sleep Timer (sec) vs ByHost `idleTime`; home delay often already shorter than displaysleep | Prove with **Screen Saver… delay popup only** (not `pmset`): pick delay > displaysleep → Warning AX appears; restore home delay. "Lock Screen Settings" is inline StaticText CTA inside the warning, not a separate AXButton |
| Apple Intelligence Report popup shows `7 days` but plist stays `900` | `ReportDurationUIState` updates `userPresentedValue` on pick; `committedValue`/plist write happens on **leave nested page** (Go Back), not on pick. `_presentChangeDurationReportAlert` is Location Access Report only | After upward pick, dismiss the page then read `reportDuration`. Or crate-write `7-days` + relaunch. Do not wait for a missing confirmation sheet |
| Location Access Report missing from Privacy root / Age write ignored | Row gated on recorder state; `LocationAccessRecordsAge` plist is a mirror. `defaults write` Age alone does not create the AX row | `ss2-locaccess set <days>` / `off` → `CLLocationAccessRecorder setLocationAccessRecordAsActiveForDays:completionHandler:` (`com.apple.private.locationaccessstore.administer`). Public tokens `off`/`7-days`. Change-duration alert (`LOCATION_ACCESS_REPORT_CHANGE_*`) only after report is on |
| `ss2-locaccess` with administer ent → **137**; without ent SET times out | Same AMFI class as `ss2-idms`: ad-hoc + `com.apple.private.locationaccessstore.administer` dies at exec; bare/empty-sign runs `status` (`interval=0`) but `setLocationAccessRecordAsActiveForDays:` never completes | Keep helper + crate wiring. GET via Age plist. Claim SET only after AMFI/Apple-signed survival + Age/AX flip. Frida 17 needs `frida_tools/bridges/objc.js` (`var ObjC=bridge`); `ObjC.Block` into arm64e SecurityPrivacyExtension crashes — prefer native helper for SET proof |
| Frida `script has been destroyed` / Settings “Extension process \`Privacy & Security(<pid>)\` exited.” | Probe (often `ObjC.Block` / null completion / bad IMP) killed the appex; agent continued without logging | **Log the exit** (`scripts/ss2-watch-pid.sh` or `ss2-frida-attach.py` → `artifacts/re-errors.log`). Relaunch Settings URL, re-resolve pid, do not claim store proof from a dead process. Example: Privacy & Security **69188** / **3930** died during locaccess Frida SET (2026-12-06) |
| Settings popup shows the new choice but the plist did not change | SwiftUI updates the control before the appex commits; increasing the AI Report duration appears to need its change-duration confirmation path | Treat the visual popup value as **not** a write. Prove with `defaults read`, not AX. Crate → Settings is reliable; Settings → crate is proven by the confirmed Off sheet (`0`) and the 15-minute selection (`900`) |
| System Services toggle press returns 0 but the checkbox stays `0` and `clients.plist` does not change | The write is behind the administrator authorization sheet (“Privacy & Security is trying to modify your system settings”); AX press succeeds, the sheet waits for a password. The row state also is **not** the per-client `Authorized` flag: `Authorized` (and `Authorized + Registered`) on a single `isSystemService` client left its row off, while `locationd` carries `promoteSystemServiceWithBundlePath:` + `isBundlePathRegisteredSystemService:` for this sheet | Treat System Services writes as **user-required**. Do not report success or retry; record the blocker and ask the user. Do not infer the row state from `clients.plist`; the promotion/gating path is the store. Never imitate approval by editing `Authorized` or killing `locationd`, which changes grants outside Settings |
| Pressing “the first checkbox” in a sheet flips per-app grants behind it | An AX walk from the application includes the pane **behind** the modal sheet, so app-list toggles come first in traversal order | Scope the walk to the `AXSheet` element (or match the sheet’s identifiers). Take a `clients.plist` copy first; restore it and `killall locationd` if a probe mutates grants |
| A SwiftUI `Toggle` reads `AXValue = "0"` in both visual states | The System Services sheet toggles keep a constant AX value whether drawn on (blue) or off; the 2026-12-04 “toggles stay 0” conclusion was this artefact | Read such toggles from a screenshot (`screencapture -x -R x,y,w,h`), not AX. Confirm visually before claiming a control state |
| On-disk `clients.plist` edit disappears after `killall locationd` | A clean SIGTERM shutdown rewrites the file from live memory | Edit, then `sudo killall -9 locationd` (SIGKILL) before relaunching the app; verify the key still reads back before trusting the probe |
| A TCC write assumes an access-table shape that changed | TCC `access` has gained columns over releases (`auth_reason`, `auth_version`, `csreq`, `indirect_object_identifier`, `one_time_reprompt_eligible`, `reminder_count`); an INSERT that names only the old columns can fail or silently skip a schema guard | Before writing, read `PRAGMA user_version` and `PRAGMA table_info(access)`, require `service`, `client`, `client_type`, `auth_value`, and put the version in the backup name. Validate against the live db with `sudo -n sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "pragma user_version; pragma table_info(access);"` |
| A TCC backup looks fine but a mutation still races `tccd`; a failed snapshot does not stop the write | `fs::copy` can capture a torn page set and ignores `-wal`/`-shm`; the callers used `let _ = backup_db(…)` so a backup error was swallowed | Take the snapshot with SQLite's online backup API: `sqlite3 <db> ".timeout 5000" ".backup '<dest>'"`. Then open the dest and require `PRAGMA integrity_check` = `ok` (drop it and return an error otherwise). Propagate backup failure with `?` so the mutation cannot outrun its snapshot. Golden Gate's TCC.db is `journal_mode = delete`, but the recipe is journal-agnostic; prove with a live WAL writer (`wal_autocheckpoint=0`) and a grant/remove round-trip that prefixes each state |
| A committed TCC write leaves a growing `-wal` sidecar | The mutation commits but no connection checkpoints, so a WAL database keeps the pages | Append `PRAGMA wal_checkpoint(TRUNCATE)` to the **same** `sqlite3` invocation as the mutation (autocommit runs it after the write). Treat checkpoint failure as non-fatal: a competing reader can return busy, SQLite will checkpoint later, and the commit is already durable. Prove with a live writer (`wal_autocheckpoint=0`) and assert `-wal` is zero bytes while both rows survive; on a rollback-journal host the pragma is a no-op |
| A TCC grant looks valid but the app cannot use it, or `csreq_blob` returns NULL for an ad-hoc binary | `access.csreq` pins the grant to the code `tccd` approved; a re-signed client's stored blob goes stale. `codesign -d -r-` prints an implicit/ad-hoc requirement as `# designated => …`, and a parser that only accepts `designated => ` silently drops it | Read `hex(csreq)` and decode the blob with `csreq -r <blob> -t`; compare the whitespace-normalized text with `codesign -d -r-` (`match`/`stale`/`unpinned`/`unknown`). Accept the optional `# ` prefix when parsing `codesign` output. Prove: grant a copy of `/bin/echo`, `codesign -f -s -` it, expect `stale`; regrant and expect `match` with a non-NULL blob. Remove the probe row after |
| A restored TCC snapshot resurrects a row you just deleted, or brings back an earlier probe | Every snapshot is the **pre-write** state of the operation that made it, so the newest snapshot undoes the last write and may contain a row a later write removed | Pick the snapshot that captures the state you actually want (the grant/removal's own snapshot is the state before that operation). Restore with `sqlite3 <live> ".restore '<snap>'"` under `sudo -n`, keep a safety snapshot of the current db first, require matching `user_version`, then `pragma quick_check` and `killall tccd`. `ss2 set privacy tcc-restore <path>` implements these guards and accepts only ss2 snapshots |
| Need to prove a "configured by a profile" toggle, but `sudo profiles install -path x.mobileconfig` fails | Golden Gate removed headless profile installation: "profiles tool no longer supports installs. Use System Settings Profiles to add configuration profiles." | Do not fake a profile by writing `/Library/Managed Preferences`. Read the same signals the appex imports: `CFPreferencesAppValueIsForced` (not value presence) on `com.apple.applicationaccess` for `allowDiagnosticSubmission` / `allowSiriServerLogging` / `allowAppleIntelligenceReport`, `CP_CaspianProfilesAreInstalled`, `CP_ManagedAccessibilityBundleIDs` (dlopen ConfigurationProfiles), `profiles status -type enrollment`, `csr_get_active_config`, `getpwuid` + `dseditgroup -o checkmember … admin`. Prove the CFArray decode with a synthetic `CFArrayCreateMutable` + `CFStringCreateWithCString` unit test; record the live forced-value proof as owed |
| `sysadminctl -secureTokenStatus <user>` returns exit 0 but the shared `output()` helper sees empty text | The answer is logged to **stderr**, not stdout | Run `Command::new("/usr/sbin/sysadminctl")` directly and combine `stderr` + `stdout`; parse `Secure token is ENABLED` / `DISABLED`, and resolve the user with `current_user_name()` rather than hardcoding. Root is a different subject from the Advanced pane's current user |
| A system-extension state is guessed from one observed row | `db.plist` only showed `activated_enabled`; assuming `enabled`/`pending` from a substring invents states | Decompile the vocabulary out of `SystemExtensions.framework/Versions/A/Helpers/sysextd` with `strings … | grep -E '^(activated|terminated)_[a-z_]+$'`. Real set: `activated_disabled`, `activated_enabled`, `activated_enabling`, `activated_waiting_for_user`, `activated_waiting_to_upgrade`, `activated_waiting_to_upgrade_on_reboot`, `terminated_waiting_to_uninstall_on_reboot`. Map `activated_waiting_for_user` to pending approval and `*_on_reboot` to restart required. Top-level `rebootRequired` is absent when false, not unknown |
| `fdesetup list` (FileVault users) prints nothing or a root error | The command is root-only; a plain run is not an empty user list | Call it as `sudo -n /usr/bin/fdesetup list` through `privileged::output` and parse `name,uuid` lines. Report `None`/`unknown` when passwordless sudo is declined; only an actual successful empty output means no FileVault users. Do not use the result to mutate recovery keys |
| A Privacy deep link opens the pane but you cannot tell which group it named | Settings' Apple URL is not a TCC service: a `Privacy_*` token can name a group (`Privacy_FilesAndFolders`, `Privacy_SystemServices`) or a non-TCC row (`Privacy_Analytics`, `Privacy_Advertising`), and `Privacy_Automation` has no alias in the old service table | Extract the token set with `strings SecurityPrivacyExtension | grep -oE 'Privacy_[A-Za-z0-9_]+'` and cross-check `TCCServiceList.plist` `revealElementKeyName`. Resolve to `{group, service?, client?, anchor}` and match Settings group titles, not just services; accept `_`/`-`/case variants and error on unknown tokens. `ss2 route <url>` is the reference. Apple URLs carry no client; only `ss2://privacy?…&client=` does |
| A TCC write "works" but Settings or the requesting app does not react, or you try `TCCAccessSetForPath` from an ad-hoc helper | Settings does not write the database; the appex calls `TCCAccessSetForBundle`/`TCCAccessSetForPath`/`TCCAccessResetFor*` behind `com.apple.private.tcc.manager.access.modify = [kTCCServiceAll]`. The same call from an unentitled process returns `false` without a prompt or row (probe 2026-12-07). Return-to-app after a prompt is `tccd`'s synchronous `TCCAccessRequest` reply, which a Settings write cannot answer | Keep the `sudo -n` database path, but after `killall tccd` post `com.apple.tcc.access.changed` (`crate::notify::post`) — the notify name `tccd` publishes in `-[TCCDServer publishAccessChangedEvent:…]`. Do not claim prompt control or add an ad-hoc `TCCAccessSet` helper; the entitlement is AMFI-restricted like the Screen Time one |
| The Automation row exists in `TCC.db` but Settings never lists the sender→target pair | Automation is not one row per app: `client` is the sender and `indirect_object_identifier` is the controlled bundle id. The privacy appex builds the row's indirect-object identity from `indirect_object_code_identity`; with it `NULL` the pair is silently dropped even though `access` has the row. Strings: `createAppDataAuthorizationRecord: No indirect object in record`, `indirectObjectIdentityDict: Missing indirect object` | Write the **controlled app's own** requirement blob (`FADE0C00…`, same `csreq_blob` encoder as the sender) into `indirect_object_code_identity`, not the sender's. Prove by counting the target row in the open pane: absent with `NULL`, present after filling the blob, removable by setting it back to `NULL`, with no `tccd` restart. Sender is `client_type 0` for bundles and `1` for absolute paths; target is type `0`. Enforce it from the **responsible app's** row: turning `ai.opencode.desktop → com.apple.systemevents` off made `osascript` fail `-1743`, while toggling `/bin/zsh` did nothing because TCC credits the GUI parent, not the shell |
| The per-user `TCC.db` is missing at `$HOME/Library/Application Support/com.apple.TCC/TCC.db` | Golden Gate moved it into a per-user `ProtectedSystem/<container UUID>/Data/Library/Application Support/com.apple.TCC/TCC.db`; the old path is gone and `REG.db` still lists it, so a path-only reader sees an empty user domain | Scan `/private/var/containers/Data/ProtectedSystem/*/Data/Library/Application Support/com.apple.TCC/TCC.db`, keep entries owned by `libc::getuid()`, take the newest mtime. Never derive the UUID or hardcode a login; a root process cannot substitute its own DB |
| `killall tccd` reports success but `tccd` keeps the old state | Both `gui/<uid>/com.apple.tccd` and `system/com.apple.tccd.system` ignore SIGTERM on Golden Gate; PIDs survive for 25+ minutes | Do not rely on `killall` to reload TCC. The Automation pane re-reads committed rows on load, so quit/reopen Settings is enough there. If a real daemon restart is needed, use `launchctl kickstart -k gui/<uid>/com.apple.tccd` (and `system/com.apple.tccd.system` for `/Library` writes), resolving the uid at runtime |
| Accessories pane has no plist store and `InputAccessoriesSettings.shared` answers no ObjC selectors | Swift-only framework; the decision is not a preference | Read `HIDRMDeviceState` from `ioreg -a -r -l -w 0 -c IOHIDDevice` (`Allowed` = Approved) and collapse usage interfaces by product/vendor/product/location. Writes go through the entitlement-gated `com.apple.private.accessory-access` XPC service (`accessoryaccessd`), so do not claim approval. `hidutil property --get HIDRM_PolicyEnabled` is per-registry and may be `(null)` |
| A TCC-derived "pending" count equals the denial count | `auth_value != 2` conflates a recorded deny (`0`), an undecided preflight (`1`) and a limited grant (`3`); a host with 47 system denials reported `pending=47` | Classify `access.auth_value`: `0` denied, `1` undetermined, `2` allowed, `3` limited. Treat only `1` as a pending request; count `0` and `3` separately. Verify with `sqlite3 TCC.db "select auth_value, count(*) from access group by auth_value"` (system db needs `sudo -n`) |
| System Extensions look entitlement-gated, or the Privacy pane has no row for them | PS-34 leads name `SystemExtensions.framework` / `systemextensionsd`, but Golden Gate’s Privacy pane omits the row; approval is a **General → Login Items & Extensions** action | The read side needs no entitlement: parse the world-readable `/Library/SystemExtensions/db.plist` `extensions[]` (`identifier`, `teamID`, `bundleVersion.CFBundleShortVersionString`, `categories`, `originPath`, `state`). `state == "activated_enabled"` is public `on`. Cross-check with `/usr/bin/systemextensionsctl list`; the display name is the staged bundle’s `Contents/Info.plist` `CFBundleDisplayName`. Do not write `db.plist` — approval goes through `systemextensionsd` |
| `ax-nav.py` / Swift AX dump recurses `AXApplication → AXApplication` forever | On macOS 26 `AXUIElementCreateApplication(pid)` can report itself as `AXFocusedWindow` / the only `AXWindows` element while the pane is loading or after killing its helper | Seed the walk from `AXWindows` and retry for ~8 s; quit and relaunch Settings if the content group stays empty. `scripts/ax-nav.py` now resolves `AXFocusedWindow` → `AXMainWindow` → first `AXWindows` element and only starts the walk when a window exists |
| Swift AX dump burns its 25k node budget on `AXApplication` self-recursion (Golden Gate 27.2) | `AXUIElementCreateApplication(pid)` returns an `AXApplication` whose `AXWindows` element is the **same application element**; its children are only `[AXApplication, AXMenuBar]`, so the real pane body is not in the external AX tree on this host | `scripts/ss2-ax-dump.swift` now starts at `AXWindows`, guards `depth > 0 && role == AXApplication`, truncates the output file first, and is compiled with `xcrun swiftc -O` (Swiftly `swift` rejects `-target-arch-variant`). Even then the pane body is unreachable → use the inject dylib or Frida for a nested live capture; do not read an empty pane dump as "no rows" |
| AX dump empty / only `AXWindows` | Settings was not frontmost; a background app reports no children | `open -a "System Settings"` first, then dump. Traverse `AXWindows` / `AXChildrenInNavigationOrder` / `AXContents`. `ss2-ax-dump.swift` does this; `ss2-ax-press.swift 'AXButton|id'` presses by role + id/desc |
| `swift scripts/ss2-ax-dump.swift` dies with `unknown argument: '-target-arch-variant'` on 27.2 | Toolchain / driver flag mismatch when invoking the repo Swift scripts under some PATH orders | Prefer Cursor **Computer Use** `computer_app_state` / `computer_set_value` on System Settings, or `/usr/bin/swift` / Xcode toolchain explicitly. Do not block the slice on the broken script |
| Liquid Glass tint slider store blank after Ghidra-only pass | Model setters (`setTintAmount` / `commitTintAmount`) found; commit key not named | Live store **`NSGlassTintAmount`** float. Public `liquid-glass-tint-amount` percent 0…100 |
| Wallpaper all-spaces OFF left `Unsupported` / guessed host display UUID | Assumed full `snapshotAllSpaces` (~90 UUIDs) or baked `37D8832A-…` | Settings OFF trap fills **live** Space + display UUIDs (`com.apple.spaces` ManagedDisplayID / type-0 space uuid). Rebuild Index: `AllSpacesAndDisplays.Type=idle`+Idle; `Spaces`/`Displays` with Desktop+Idle; `set_show_on_all_spaces(false)`. Error if UUID resolve fails — never hardcode |
| AutoFill & Passwords toggles: Computer Use click / AX miss | Settings window occluded; `AXWindows` nil for host + Computer Use; clicks no-op | Activate System Settings first (`NSRunningApplication.activate` / quit+reopen URL). Frontmost Swift AX press works. Stores: Safari **container** `AutoFillPasswords` + `AutoFillFromiCloudKeychain`; Delete After Use = `DeleteVerificationCodes` on `com.apple.onetimepasscodes` + `com.apple.MobileSMS` (async). Never rewrite Safari container plist with `plist` crate — use `/usr/bin/defaults write <container-path>`. AuthenticationServices API strings are the model, not the commit file. |
| Frida attach timeout / hang on Settings + `PasswordsSettingsExtension` | Frida 16 and **17.18.0** both `TransportError: timeout was reached` / stuck Attaching on this Golden Gate session; System Events AX windows=0 while Computer Use still screenshots | Do not burn load on attach loops. Use **lldb** (already works for `memory read` on appex) with `breakpoint set --name CFPreferencesSetAppValue` + continue, or fix AX (frontmost Space / TCC) so Computer Use `computer_app_state` works. Screenshot≠AX. |
| Apple Advertising toggle missing while AdLib plist writable | `shouldShowPersonalizedAdsToggle=0` when `acknowledgedVersionForPersonalizedAds` < `latestVersionForPersonalizedAdsConsent` (`shouldPresentPersonalizedAdsOnboarding=1`) | Call `setAcknowledgedVersionForPersonalizedAds:` (Settings sheet dismiss). Crate: `ss2-adread acknowledge` / `ss2 set privacy advertising-acknowledge-consent run`. Then Personalized Ads row appears. |
| Computer Use AX empty / scroll no-op on Privacy | Settings window occluded or not frontmost; sidebar-only AX | `NSRunningApplication.activate` then Swift AX walk. Search text alone may not filter; find `AXButton` **Apple Advertising** and `AXPress`. Occluded Computer Use ≠ no AX. |
| Settings AX / chrome looks MD3 / wrong fonts / hard RE | Ammonia injects **`libShojiAqua.dylib`** (MD3 Expressive) into Settings **appexes** even when host `System Settings` is blacklisted | Before RE: `lsof -p <appex-pid> \| rg ShojiAqua`. Blacklist appex exec names in `/private/var/ammonia/core/tweaks/libShojiAqua.dylib.blacklist` (`FamilySettings`, `AppleIDSettings`, `PasswordsSettingsExtension`, `Appearance`, `Wallpaper`, …). Quit Settings + kill appexes. Host-only blacklist is not enough. |
| `computer_set_value` on Liquid Glass Tint Amount leaves prefs at 0 | SwiftUI slider ignores AX value write; preview≠commit | Use AX **`increment`/`decrement`** (0.1 steps) or a real drag. Confirm with `defaults read -g NSGlassTintAmount` |
| Host thrash / shells `Aborted`; load ≫ cores | Several headless Ghidra @ 48G + orphan `frida-helper`s | Keep **one** analysis port (`:8089`). `kill -9` duplicate `--port 809x` JVMs. `sudo -n pkill frida-helper` when leftovers. Cap cargo `-j$((ncpu/2))`. Pause RE until free pages recover |
| Auth sheet / `sudo` needs password mid-RE | Interactive prompt | Repo-root gitignored **`passwd.file`** (first non-comment line). Pipe via `local-host-auth` skill — never echo, never ask user again, never commit |
| SwiftUI dump has no English labels | Only class names / frames printed | `SS2SwiftUIDump.swift` prints `axlabel` / `axvalue` / `tip`; use them for Settings English, not guessed copy |
| Frida ready, no hits | stdin EOF | `sleep 86400 \| frida` or `--eternalize` |
| GhidraVibe `dyld_import_image` succeeds but returns `loaded=false` / `open_program` says GUI-only | Imported program is in a separate headless project; the compatibility bridge's fallback still targets the active project | Keep it headless: `POST /open_project` to `http://127.0.0.1:8089` with `{"path":"<project_gpr>"}`, then `POST /load_program_from_project` with `{"path":"/<program>"}`. Import with `analyze=false` first. If full DSC auto-analysis stalls, stop that headless job and use the imported string inventory plus the specific live store/policy query; leave call-site claims open until decompilation or runtime evidence exists. |
| Dump stops at remote | Host-only inject | Follow into appex |
| REA Ghidra provider reports a missing `GHIDRA_INSTALL_DIR` while `vibe_health` is green | REA's configured engine path can be stale even though the local GhidraVibe service is healthy | Keep analysis headless: launch `ghidra-vibe-mcp-headless --port 8090 --file <thin-Mach-O>`, then point the local `ghidra-mcp` stdio host at it with `GHIDRA_MCP_URL=http://127.0.0.1:8090`. A Swift-heavy `POST /run_analysis` may outlast a 180-second client timeout; check server health and function listings before treating that timeout as an analysis failure. |
| A linked private framework has no executable at its on-disk framework path and is resident in the dyld shared cache; `ghidra-vibe-dyld import` reports `Cannot locate Ghidra support/ (set GHIDRA_INSTALL_DIR)` | The framework Mach-O is absent from the filesystem and the CLI importer needs the existing Ghidra package's support directory | Check `/nix/store` for a local `ghidra-*` package with `lib/ghidra/support/analyzeHeadless`, then set `GHIDRA_INSTALL_DIR` to that package's `lib/ghidra` directory for `ghidra-vibe-dyld import --image <framework>`. Follow with `POST /open_project` and `/load_program_from_project` on the headless service. Cache import can take time. Leave code-path claims open if symbols and analysis do not identify the behavior. |
| `nix run` E0583 | Untracked `mod` file | `git add` before flake copy |
| Empty identities | Strip unsigned helper | `dontStrip`; resign |
| Remove click flips other row | List shrink + same tap | Defer refresh; match Settings auth |
| Proto unlock / Watch toggle: `needs login-password` | Crate demanded AUTH / `on,password`. Window setter hosts `handlePasswordIfNecessary` (username + password). Empty `data` is BiometricKit error 1 | Public `on`/`off`. Helper `evaluatePolicy:0x3ef` **with UI** (Touch ID HUD) → `externalizedContext` → `setUnlockEnabled/setApplePayEnabled`. Not proto `auth`. Watch ON: `toggleAutoUnlockState:…inWindow:`. Do not enable Watch in tests |
| Accent chrome lags / not instant | Wrote `AppleAccentColor` + `AppleColorPreferencesChangedNotification` only. AppKit keeps `globalCachedAccentColor` until `NSColorSetUserAccentColor` | `NSColorSetUserAccentColor(NSUserAccentColor, YES)` (`void (i64, u8)`). Graphite `-1`, Multicolor `-3` (or `-2` if `NSUserAccentHasHardwareColor`). Then Variant string + `AppleAquaColorVariantChanged` + `NSSystemColorPreferencesChangedNotification` + ColorPreferences. Prefs-only is not enough |
| Proto rows look center-aligned | Slint `HorizontalLayout { alignment: center }` **disables stretch**. Label + value pack in the middle | Field + sidebar rows: `alignment: stretch`. Label `horizontal-alignment: left` + stretch 1. Value `horizontal-alignment: right`. Keep hub photo `center` |
| VPN / Wi-Fi / Bluetooth proto is a dump | `live()` every crate key + catalog `subsection` (`radio`/`status`/`session`) as group headers. Counts, bundle IDs, dBm, 5 rows × known SSID | Home = Settings English only. VPN: config name + connect `on`/`off`, `Add VPN Configuration…`. Wi-Fi: power, current SSID, `Details…`, Other Networks / Personal Hotspots names, Ask to join, `Advanced…`. Bluetooth: power, Discoverable, My Devices names, `Advanced…`. Nested pages own Details / Advanced. No provider / interface / count rows on home |
| Family proto is members-only | Treated CircleCache `family-members` as the whole pane. Live home also has Add Member…, Recommended, Subscriptions, Purchase Sharing, Location Sharing | FamilyCircleUI `Localizable.loctable` `en`. Members: `FAMILY_MEMBER_ME_MARKER_FORMAT` `%@ (You)` + `member-display-label`. Add Member… = `family-meta-info.show-add-member-button` (invite XPC withheld). Subscriptions = `SubscriptionFamilyCache.subscriptionLabel.en`. Purchase Sharing = `family-share-payment-enabled` / `PURCHASE_SHARING_SETUP`. Recommended count is `FamilyCircleUI.FamilyChecklistStore` (Swift; `class_copyMethodList` empty). Location GET is FindMyLocate (`FindMyLocateSession` `cachedFriendsSharingLocationsWithMe`, `isFromGroup:`). `FMFSession.sharedInstance` is a **class** method (check meta). `FriendCacheData.data` is encrypted. Ranking JSON is config only. FamilySettings entitlements: `findmylocate.*` + `familycircle.sharing` |

| General → Storage category sizes ≠ Settings; `ss2-storread` XPC 4097 or SIGKILL 137 | Live data is `com.apple.StorageManagement.Service` (`STMServiceProtocol` → `startMonitoringWithCompletionHandler:` → `sendSidebarItems:`). Client needs appex entitlement **`com.apple.storage-data`**; ad-hoc helper with it is AMFI-killed; mach-only gets NSCocoaErrorDomain **4097**. `resetAndSendSidebarItems` is server-internal, not XPC. `com.apple.bird` `optimize-storage` is Optimize Storage, not Store in iCloud | RE ledger `docs/re/storage.md`. `native/storread.rs` when entitled. Host inject AX `CategoryRow-*` → `scripts/storage-capture-inject.sh` picks newest dump **with** rows (STM can lag). Crate `categories-source`; `inject-snapshot` = dev verify only; default not `du`; prefetch inject file before 12s storread. Product still needs appex/service hook or Apple entitlement. Not 100% on snapshot/`du` alone |
| `invalid_runtime_symbol_definitions` → build stops at `native/objc_rt.rs` `open` on rustc 1.100+ | Declared libSystem `open` as a fixed 3-argument fn; std links the real **variadic** prototype and rustc now denies the mismatch | Declare `pub fn open(path: *const c_char, oflag: c_int, ...) -> c_int;` in `objc_rt.rs` and pass `mode` at the call site. All five helpers + `cargo check --workspace` then build; no behavior change |
| `nix build .#ss2-helpers` green, but `codesign -d` says **no signature** and entitlements are "invalid … OS will ignore" | nixpkgs `ldid` cannot sign on current macOS (`ldid.cpp:852 _assert(): false`, exit 1). Nix `runHook postFixup` does not fail the build, so unsigned helpers ship silently | Sign with `/usr/bin/codesign --force --sign - --timestamp=none --entitlements <ents>` in `postFixup` / `ss2-sign`, and add `codesign -d --entitlements :- <bin> \| grep -q com.apple.private` as a hard guard. Verify with `codesign -d --entitlements :-` after any Nix build |
| GhidraVibe `get_xrefs_to` returns "No references found" for a cstring | Ghidra reports the string about 0x4000 below the `otool`/file-offset address, and a universal appex has one copy per slice; scanning the fat file finds the x86_64 copy first | Resolve the active `__TEXT` vmaddr from `otool -l`, then scan `otool -tvV` for `adrp`+`add` pairs landing on the string. `scripts/macho_xref.py <binary> "<string>"` does this and reports the annotated literal pool. Treat its hits as call-site leads, not behavior proof |
| Headless Ghidra logs `ArrayIndexOutOfBoundsException` from `InternalResultListener` on SIGINT after successful analysis and decompiles | A decompiler switch-analysis task can still be finishing while the program is closing | Preserve the successful `/run_analysis` response and completed decompile results. The shutdown stack alone does not invalidate those results; if the exception occurs during a requested analysis/decompile, leave that claim open |
| A localized SwiftUI button xref lands in a large view builder with no useful names | The localized key is only the button label; Swift closures and presentation modifiers are separate call targets | Decompile the containing builder, follow the button action closure to the controller's presentation flag, then follow the attached `.sheet` / `.popover` content closure to its view entrypoint. This proves the static presentation type and entrypoint, not live visibility or rendered content |
| Screen Saver timing warning is mistaken for a writable setting | The Wallpaper view model's display-sleep input comes from `IOPMCopyPMPreferences()` → `AC Power` → `Display Sleep Timer`, in minutes, then converts to seconds (fallback 1200) | Treat it as read-only warning context. Record the warning predicate only when its view path is proven; never change host power settings as part of this probe |
| The Advanced pane-password toggle is not in any plist | It is not a preference domain: `PreferencesLock.swift` uses `authorizationdb` rights. `com.apple.preference.security` does not exist, so a `defaults read` search finds nothing | Read `system.preferences` plus the seven `.energysaver`/`.network`/`.printing`/`.sharing`/`.softwareupdate`/`.startupdisk`/`.timemachine` rights with `security -q authorizationdb read`. `class=user` + `authenticate-user=true` + `group=admin` means a password is required; `shared=false` makes that pane ask separately. Turning it off writes `class=allow` and needs an administrator password |
| A `.tbd` symbol is assumed callable at runtime (`CRSetIsAutoSubmitEnabled`) | The SDK `.tbd` lists it, but `dlsym` returns NULL on this OS. Do not conclude the feature is unimplementable: the read side (`CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled`, `CRAutoSubmitPreferenceIsLocked`) is exported, and a direct store write is observed by it | Probe with `dlopen("/System/Library/PrivateFrameworks/CrashReporterSupport.framework/CrashReporterSupport")` + `dlsym`. Use the read API for authoritative state/managed lock, keep the plist write, and prove the write with a read-after-write. `ss2-crread` is the reference helper |
| Lockdown Mode reads only the preference and misses account/threat/exemption state | `com.apple.LockdownMode Enabled` is the store, but the live row is `LockdownModeManager.shared` in `LockdownMode.framework`: `enabled`, `enabledInAccount`, `threatNotificationDate`, `getExemptContactIdentifiersAndHandlesWithError:`. While the mode is off the exemption query returns `LockdownMode.LockdownModeManagerError.lockdownModeDisabled` instead of data | Load the framework, send `shared` to `LockdownModeManager`, then read the four properties. Normalize the disabled error to `disabled`; do not enable the mode just to read exemptions (activation needs a restart and contact mutation is entitlement-gated). `ss2-ldread` is the reference helper |
| Gatekeeper reads disagree with `spctl --status --verbose`, and every setter seems to succeed but changes nothing | `spctl` only exposes assessments + Developer ID; the Settings popup reads `SecAssessmentControl` and the appex has four internal states. Golden Gate authorization-gates every write path | Read `ui-status`, `ui-get-devid`, `ui-get-notarized` through a helper (`ss2-gkread`): status off → Anywhere, devid on → App Store & Known Developers, notarized on → App Store and notarized applications, else App Store. Writes: `ui-*` setters return `-25293` even as root, `SPExecutionPolicy setGatekeeperPolicy:error:` returns `SPErrorDomain 4`, unprivileged `spctl --global-enable` returns `Operation not permitted`, and `spctl --global-disable` says “confirmed in System Settings” (refusal on **stdout**, status on stderr). Record as user-required and return `unsupported`; do not loop |
| A Privacy row is present in Settings but absent from your read model (Sensitive Content Warning) | The row is not TCC and not the Screen Time DB alone. Settings asks `NudityDetectionPreferencesHelper` in `CommunicationSafetySettingsUI.framework` for `nudityDetectionFeatureEnabled`, `nudityDetectionRowEnabled`, `nudityDetectionRowLabel`, `nudityDetectionOnOffLabel` and `nudityDetectionAvailableForBundleID:`. Calling the Swift `classForNudityDetectionSettings` class getters from an ad-hoc process segfaults | Send the class methods to the class object with `objc_msgSend` through `objc_rt` (`class_responds` first), parse the localized On/Off label, and gate the Slint row on feature && row. Skip `classForNudityDetectionSettings`/`classForNudityAppDetectionSettings`; `ss2-cssread` is the reference helper |
| `fdesetup status` is treated as a boolean | It is a state machine. `FileVault is Off, but will be enabled after the next restart.` and `On, but needs to be restarted to finish.` are not plain off/on, and `.contains("on")` misreads transitional lines. `-verbose` adds `Deferred enablement appears to be active for user '<name>'.` and `Encryption/Decryption in progress: Percent completed = …`; `fdesetup supportsauthrestart` is a separate query | Parse the status prefix in order (On-pending-restart, On, Off-pending-enable, Off-pending-revert, Off), keep the raw progress/deferred lines, and ask `supportsauthrestart` separately. `fdesetup list` (recovery users) and the recovery-key queries need root — do not sudo for a read. `privacy::FileVaultStatus` is the reference parser |
| An advertising/privacy toggle is absent from Settings even though its plist key exists | The row is gated by a private model, not by the plist value. For Apple Advertising, `ADTrackingTransparency` in `LimitAdTracking.framework` returns `shouldShowPersonalizedAdsToggle=NO` while `personalizedAdsAvailable=YES` and `personalizedAdsSwitchEnabled=YES`; the local model also reports consent `latest=1 / acknowledged=0` | Probe the model, do not infer from the plist: dlopen `LimitAdTracking`, `alloc`/`init` `ADTrackingTransparency`, then send `personalizedAds`, `shouldShowPersonalizedAdsToggle`, `personalizedAdsAvailable`, `personalizedAdsSwitchEnabled`, `personalizedAdsSwitchDisabledReason`, `latestVersionForPersonalizedAdsConsent`, `acknowledgedVersionForPersonalizedAds`. A direct plist write **is** seen by `personalizedAds`, but `setPersonalizedAds:` from an ad-hoc process did not commit (service/entitlement path). Wrap the read in a helper (`native/adread.rs`) when product code needs it |
| Firewall Options toggles read as permanently off even after `socketfilterfw --set… on` | `--getstealthmode` answers `Firewall stealth mode is on` / `… is off` (never `enabled`), `--getblockall` answers `Firewall is blocking all non-essential incoming connections.` when on, and there is **no** `--getallowsignedapp` query — it prints usage and the old second flag always read off | Parse each flag's real wording: stealth `ends_with(" is on")`, block-all `contains("blocking all")` or `contains("state set to enabled")`, and take both built-in/downloaded signed flags from the two lines of one `--getallowsigned` call. Prove with a reversible `ss2 set network …` → `socketfilterfw --get…` round-trip. Per-app state is `--getappblocked <path>` (`Blocked`/`Allowed`) or the `Allow/Block incoming connections` line from `--listapps`; writes are `--blockapp`/`--unblockapp`. `sudo -n` worked for every firewall write on this host, but keep the root-required error when it is not cached. **A `--setblockall on` probe also flipped the global firewall on, and `--setblockall off` did not flip it back** — snapshot `--getglobalstate` first and restore `--setglobalstate off` explicitly |
| Advanced → auto-logout value disagrees with Settings | Read `AutoLogOutDelay` as a bool (`!= 0`); `loginwindow`'s `-[ScreenSaverDaemon _readAutoLogoutPrefs:]` logs `_prefSecondsTilAutoLogOut < 150, ignoring`, so `1…149` seconds is off | Store is `com.apple.autologout` `AutoLogOutDelay` in **seconds**; `0` = never; treat `< 150` as off. Read it with `defaults read com.apple.autologout AutoLogOutDelay` in user, `-currentHost` and `/Library/Preferences` scopes before claiming a store. `PreferencesLock` is an `SFAuthorization` right and `SecureToken` is ADM `kADMSecureToken*` — neither is a plist |
| Settings launches but the AX dump is only `AXApplication→AXApplication` and `System Settings` owns 0 windows | The login session is locked; Settings builds no scene, so every live view/sheet capture is empty | Check `CGSSessionScreenIsLocked` in `CGSessionCopyCurrentDictionary` **before** a live pass. While locked, do static appex work (`strings`, `otool -tvV`, loctable, GhidraVibe) and defer AX/screenshot parity until the user unlocks |
| REA `open_binary` rejects the installed GhidraVibe fork as missing `support/analyzeHeadless` | The generic Ghidra provider validates the fork as an upstream Ghidra installation; its expected layout and native decompiler are absent even though GhidraVibe's own headless service works | Use `ghidra-vibe-mcp-headless --port 8090 --file <arm64e-slice>`, check `/health`, POST `/run_analysis`, then connect `/Users/8amps/GhidraVibe/result-mcp/bin/ghidra-mcp` over stdio with `GHIDRA_MCP_URL=http://127.0.0.1:8090`. This remains fully headless; do not substitute GUI Ghidra or assume the generic REA provider is the fork's MCP |
| `swift scripts/ss2-ax-dump.swift` fails with `unknown argument: -target-arch-variant` and missing Foundation names | `swift` resolves to the Swiftly-managed toolchain, which cannot consume the Xcode driver flags on this host | Run the macOS AX helpers with `xcrun swift scripts/ss2-ax-dump.swift …` and `xcrun swift scripts/ss2-ax-press.swift …` so the installed Xcode toolchain compiles them against the current SDK |
| Golden Gate `ss2 get appearance scroll-click` reports `next-page` after Settings selects the spot-click radio | `AppleScrollerPagingBehavior` changed from CFNumber to CFBoolean for a Settings-originated write; `defaults read` prints `1` for either type | Keep the historical integer path and fall back to `prefs::get_bool` for this key; verify `defaults read-type` as well as its numeric rendering, then restore the prior value |
| GhidraVibe `search_strings` on an imported DSC framework does not return within 20–30 seconds, although `/health` is green | A whole-program string scan can stall while the engine stays healthy; a timeout does not mean the string is absent | Start with `/search_functions?name_pattern=<narrow-name>` and decompile candidate addresses through `/decompile_function?address=0x…`. This found Appearance Tint Amount preview/commit methods. For WallpaperSettingsUI, procedure searches finished but `openURL` and `NSWorkspace` string queries timed out after 20 seconds. Keep the call path unresolved when narrow searches return no candidate. |

Type encodings. `availableDevices` → `BKDeviceDescriptor`, wrap it.
Do not start Mesa op B inside op A’s finish callback.

## Playbook — one control

1. **Name** from loctable / live AX (Settings English).
2. **Dump** the sheet (inject; follow appex).
3. **Trap** one flip; restore.
4. **Frida** only if trap missed store or call order.
5. **Map** store ordinal → kebab / `on`/`off` in the section module.
6. **Implement** crate `get` / `apply_field`. Helper only if AMFI refuses.
7. **Prove** Settings → crate and crate → Settings.
8. **Sync** catalog + `ss2` + Slint. Same tokens.
9. **File** `docs/re/<id>.md` + `features.json` (`verified` after 7–8).
10. **Restore** host baseline.

Do not skip 3 or 8. Do not mark verified because proto opened.

## Clients last

| Surface | Must |
| --- | --- |
| Crate | `get` / `apply_field` / catalog. Public `on`/`off` + kebab |
| `ss2` | Same keys + tokens on get/set + usage |
| Slint | Same rows, Settings English labels, crate tokens as `value` |

## Tools

| Tool | Use | Do not |
| --- | --- | --- |
| Inject dylib | View tree + prefs listen | Product apply |
| Frida | Mystery setters, ops, IMP proof | XPC spray; product path |
| agent-device | Drive / verify AX | Sole observation channel |
| GhidraVibe | IMP, immediates, decompile | Block slice if HTTP down |
| `ss2` / Slint | Public surface | Invent keys; format `Enabled` / `1` |
| `native/*.rs` | AMFI-gated classes | New Settings `.m`/`.swift` |

MCP: `user-agent-device`, `user-ghidra-vibe` (`vibe_health` first),
`user-ghidra`, inject scripts under `crates/system-settings-hook/native/`.

## Touch ID (pattern)

Live enroll on the **appex**: `createEnroll` → `setUserID:` uid → place
`percentCompleted` → `finishedWithIdentity:` →
`_cancelEnrollmentAndRestart:` → ~400ms → `_startExtendEnrollOperation`
→ `setCredentialSet:` + `setIdentity:` (no uid) →
`extendEnroll:hasUpdated:` + `statusMessage` 63/64/73/74/90.
**Edges end:** 6× `hasUpdated:` YES → Settings **cancels** extend →
`_finishEnrollmentPhaseTwo`. No extend `finishedWithIdentity:`. Helper
must count updates and finish; do not wait for percent 100 on the op.

Delete requires login password (`verifyPassword:`). Settings copy:
`Enter the password for “%@” to remove this fingerprint.`

Do not delete Finger 1. Do not change login password. Do not turn Watch
on. Delete extra probe prints with password after.

## Host / flake

- Finger 1, Watch **off** — restore or do not touch.
- Login/admin password for RE: **`passwd.file`** (gitignored). Never bake
  into product. Skill `local-host-auth`.
- Host OS for current work: **27.2.1 (26B131)** Golden Gate. Re-verify
  Tahoe traps; new keys (e.g. `NSGlassTintAmount`) are in-scope.
- One Ghidra headless analysis server under memory pressure.
- Nix flakes copy **git-tracked** files. Stage new `src/*.rs` before
  `nix run`. Helper filesets must name every `native/*.rs`.
- Sign Nix-built helpers with `/usr/bin/codesign` (ad-hoc), never nixpkgs
  `ldid` on current macOS; guard `postFixup` with a `codesign -d` entitlements
  check so an unsigned helper cannot pass the build.
- No Cursor attribution on commits.
- Progress ledger: `docs/AGENT-PROGRESS.md`. Repo RAG: `tools/ss2-rag/`.

## Living skill — write back this session

This file is the wall log. Next agent reads it first.

When this session learns a **new method**, a **faster/safer path**, or
hits a wall and finds a route **around or through** it: update **this
file** before the slice is done. Do not wait for the user to ask. Do
not leave the workaround only in chat.

Canonical path: `.agents/skills/macos-settings-re/SKILL.md`
(Cursor/Claude `SKILL.md` are symlinks). Essay: `docs/re/LEARNINGS.md`.

| Learned | Write |
| --- | --- |
| Symptom → cause → fix | **Failure table** (one row) |
| Faster / safer order | **Fastest order** or **What works best** |
| Command that actually works | **Commands that work** |
| Host / flake / AMFI / IMP landmine | **Host / flake** or failure table |
| Longer why / ceiling / ranking change | `docs/re/LEARNINGS.md` |

Rules: append or tighten. Do not erase a still-true row. Keep this
file under 500 lines; move story to LEARNINGS. One wall → one row
another agent can act on (symptom, cause, fix).

## More

- Full essay: [learnings.md](learnings.md) (same as `docs/re/LEARNINGS.md`)
- Rules: `.cursor/rules/re-skill.mdc`, `re-mcp.mdc`, `clients-sync.mdc`,
  `readability.mdc`, `entitled-rust-helpers.mdc`, `no-host-assumptions.mdc`
