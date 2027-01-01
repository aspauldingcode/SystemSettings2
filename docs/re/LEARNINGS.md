# Learnings — reverse System Settings to Rust

What this project actually taught. Not a generic RE textbook. Pair with
[`docs/RE-WORKFLOW.md`](../RE-WORKFLOW.md) (the loop) and
[`.cursor/rules/re-mcp.mdc`](../../.cursor/rules/re-mcp.mdc) (the rule).

**Agents:** follow [`.agents/skills/macos-settings-re/SKILL.md`](../../.agents/skills/macos-settings-re/SKILL.md)
(Cursor: `.cursor/skills/macos-settings-re/SKILL.md`) before any further RE.
**Facts-first laws:** [`.cursor/rules/re-facts-first.mdc`](../../.cursor/rules/re-facts-first.mdc)
— no heuristic parity (`du`, path sums, plist folklore). New method, faster path, or
wall + workaround: append that skill (and this essay if needed) before the slice is
done. Same wall must not eat the next agent.

Host: macOS Tahoe 26.5.x, SIP off, arm64e. Product: `system-settings-core`.
Clients: `ss2` + Slint proto. Discovery only in hooks/Frida.

---

## 1. Main takeaways

1. **The product is the store, not the chrome.** Apple Settings is a host
   plus ExtensionKit panes that commit prefs, sqlite, XPC, and agents.
   100% means we write the **same** store Settings writes, then prove both
   directions. Pixel clone / SwiftUI rewrite is out of scope.

2. **Open → snapshot → guess is not reverse engineering.** agent-device AX
   and a Ghidra skim name *candidates*. Inject (arm64e dylib) + Frida + a
   before/after trap name the *commit*. Until that exists, the crate is a
   guess.

3. **Public tokens and store ordinals are different layers.** Clients see
   `on`/`off` and kebab names. Plist ints, `NSInteger`, BiometricKit
   message codes stay inside the section module next to the RE note.
   Guessing a token without a trapped Settings meaning is forbidden.

4. **AMFI splits the process.** Unsigned `ss2` / proto can read many
   stores (`wifi.rs` / `CFPreferences`). BiometricKit, Screen Time,
   ADMUser, Apple Account refuse that process. Then the write lives in an
   entitled **Rust** sidecar (`native/*.rs` + `.entitlements`), not a new
   ObjC/Swift helper mashed onto the UI binary.

5. **Live Settings is the spec.** English comes from loctable / AX, not
   memory. Call order comes from Frida on the appex, not from what we
   wish the API was. Touch ID edges: Settings waits ~400ms after
   `_cancelEnrollmentAndRestart:`, then `extendEnroll:hasUpdated:` — not
   `percentCompleted:`. Implementing the wish cost days; one traced enroll
   named the gap.

6. **A crate-only apply is not done.** Last step of every slice: catalog
   item + `ss2 get`/`set` + Slint rows, same keys and tokens. Then restore
   the host.

7. **This software must run on any Mac.** Login, uid, `$HOME`, Finger /
   Watch UUIDs, resolution are this host. Resolve `ADMUser` / `NSUserName`
   / `getpwuid`. If the user cannot be resolved, error — do not impersonate
   `8amps`. RE notes may record this machine.

---

## 2. Skills this work builds

These are the skills the 100% loop actually trains. They transfer to other
Apple private-framework work; they are not “learn SwiftUI.”

| Skill | What it looks like here |
| --- | --- |
| **Disk catalog before code** | `Sidebar.plist`, appex `Info.plist`, `Localizable.loctable`, `strings`, hosted bundles. Every control has a Settings English label before it has a Rust key. |
| **Store hunting** | CFPreferences / ByHost / `Index.plist` / sqlite / XPC / `notify_post` / agents. The UI is a rumor; the write is the fact. |
| **In-process observation** | arm64e `DYLD_INSERT_LIBRARIES` into System Settings **and** the ExtensionKit appex when the host tree stops at `NSRemoteView`. Recursive SwiftUI/NSView dump. |
| **Selective dynamic hooks** | Frida method-only on the live pid. Hook setters, `create*Operation`, delegate IMPs. **Not** XPC/notify shotgun on an appex (that crash is documented). |
| **ABI / IMP literacy** | `objc_msgSend` encodings. `setUserID:` is `unsigned int` (`I`), not `NSNumber`. `statusMessage:client:` is `(unsigned, Q)` (`v@:IQ`). Wrong encoding = crash or silent garbage (uid 503 boxed → BiometricKit error 1). |
| **Type confusion at the boundary** | `availableDevices` returns `BKDeviceDescriptor`, not `BKDeviceTouchID`. Wrap with `deviceWithDescriptor:error:`. Passing the descriptor is “unrecognized selector” / nil op. |
| **Callback vs runloop timing** | Starting extend enroll *inside* `finishedWithIdentity:` leaves Mesa busy. Settings cancels, waits ~400ms, then `_startExtendEnrollOperation`. Ignore fail/interrupt from that cancel. |
| **Privilege topology** | Prefer crate store. Helper only when the daemon checks the caller (4097, empty identities, `NotPrivileged`). One entitlement set per sidecar. |
| **Two-way proof** | Settings flip → crate `get`. Crate `apply_field` → Settings AX/dump. Restore probe flips. |
| **Client sync as a completion condition** | Three surfaces, one vocabulary. Leftover proto `Fixed` / raw store `1` means the slice is still open. |
| **Host hygiene** | Finger 1, login password, Watch off, Dock, Stage Manager — restore or do not touch. Probe extras get deleted. |
| **Flake/source hygiene** | Nix flakes copy **git-tracked** files. Untracked `src/single_instance.rs` → `mod` in tracked `main.rs` → E0583. `git add` before `nix run`. Helper filesets must name every `.rs`. |
| **Headless Ghidra project routing** | A DSC image imported successfully with `analyze=false`, but the bridge returned `loaded=false` because headless `GET /open_program` is GUI-only and its fallback looked in the currently active project | `POST /open_project` with the returned `project_gpr`, then `POST /load_program_from_project` with `/<program>` on `127.0.0.1:8089`. This remains headless. Full OSUpdate auto-analysis exceeded five minutes on this host; stop the stuck job, use imported strings and narrow store/policy queries, and keep call-site claims unproven until decompile/runtime evidence exists. |

---

## 3. Fastest workflow on this Mac

Order is the optimization. Skip a layer only when the cheaper one already
named the store.

```
0. vibe_health          # Ghidra HTTP up or say so
1. Disk catalog         # loctable + Info.plist + strings  (minutes)
2. Inject dump          # host + appex, every nested sheet   (minutes)
3. One-control trap     # prefs / plist / sqlite / log      (minutes)
4. Frida if store blank # method-only, persist stdin        (one session)
5. Ghidra for IMP/ABI   # encodings, not the first tool     (as needed)
6. Implement store      # Rust, public tokens, helper if AMFI
7. Both-way verify      # Settings ↔ crate, then restore
8. Sync ss2 + Slint     # last, not later
```

### Time box (one control)

| Step | Typical | Stop if |
| --- | --- | --- |
| Catalog | 5–15 min | Label + bundle + search terms exist |
| Inject dump of that sheet | 5–15 min | Nested tree is in `artifacts/view-dumps/` |
| Trap | 5–20 min | Before/after on one file or one XPC |
| Frida | 15–45 min | Named selector + args, not a 2k-line hook |
| Ghidra | only for encoding / mystery IMP | `vibe_health` refused → strings/`.tbd` |
| Implement + clients | 20–60 min | `ss2 get` prints the same token proto shows |

Wallpaper is the exception: **port** `macos-wallpaper-daemon-rse`. Do not
re-RE that pane from zero.

### Command shape that actually works here

```text
# Settings + pane
open x-apple.systempreferences:<bundle>

# Inject (arm64e Swift dylib — Rust cdylib is rejected)
DYLD_INSERT_LIBRARIES=…/libss2_swiftui_dump.dylib System Settings
echo '<pane>' > /tmp/ss2-dump.request

# Frida: keep stdin open or the CLI exits and drops hooks
sleep 86400 | sudo -n /tmp/ss2-frida-tools/bin/frida -p <appex-pid> \
  -l artifacts/frida/<slice>.js -o /tmp/ss2-re/<slice>.log

# agent-device: serial mutate, one session
open System Settings --url x-apple.systempreferences:…
snapshot -i
# user or one press — never parallel mutate
```

Frida on **System Settings** misses ExtensionKit bodies. Attach the
**appex** (`Touch ID & Password`, Wi-Fi, …). Re-resolve pid after Settings
relaunch; Frida detach can kill the extension.

---

## 4. What works best (ranked)

What earned its keep on Tahoe 26.5, this repo:

1. **Loctable / AX English first.** The password sheet for delete is
   `Enter the password for “%@” to remove this fingerprint.` — already in
   `Localizable.loctable`. Inventing copy wastes a slice and breaks
   Settings parity.

2. **Inject dump of the nested sheet.** Home AX is the sidebar. The
   option tree lives behind `NSRemoteView` / a sheet. Dump after every
   Enter / Add / …

3. **Narrow Frida, persist the session, log to a file.** Method list
   (`createExtendEnroll…`, `setIdentity:`, `startWithError:`,
   `extendEnroll:hasUpdated:`). Extra hooks capped. No XPC interpose on
   the appex unless a prior session proved it safe.

4. **One live user session as the spec.** Watching one real Add
   Fingerprint beat another week of guessing edges. Do not implement
   mid-trace; finish the log, then patch.

5. **Traps that restore.** Flip one control, diff one store, put it back.
   Host baseline is part of the method.

6. **Entitled Rust twin when AMFI says no.** Same classes, `objc_rt`,
   `rustc` + `codesign`/`ldid`. Prefer no helper.

7. **Ghidra as partner, not opener.** Great for IMP encodings and
   `LAPolicy` immediates (`0x3ef`). Analysis HTTP dies; Semeru/OpenJ9
   script exists. If HTTP is down, do not block the slice — strings /
   Frida continue.

8. **agent-device for drive/verify.** Required partner. Insufficient
   alone. URL `open --relaunch` can fail; open the app then the URL.
   Snapshot can land on Agent Device Runner — confirm `com.apple.systempreferences`.

What **does not** earn its keep as a first move:

- Ghidra-only “found a setter, ship it”
- AX-only “I clicked it, crate writes a plausible plist”
- Broad `log stream` predicates that fail argv quoting and drown the trace
- Hooking every `BK*` method (HID deferral noise hides the enroll IMP)
- Implementing proto chrome before the crate token exists
- `osascript` on the product path (RE-only against live Settings)

---

## 5. Failure modes we keep paying for

| Symptom | Actual cause | Fix |
| --- | --- | --- |
| Helper crash on first finger-on | Wrong IMP encoding (`v@:@@` vs `v@:IQ`) | Type the encoding from `nm` / live hook, not from the selector words |
| `startWithError` BiometricKit 1 | `setUserID:` got an `NSNumber` | `unsigned int` / `getuid()` |
| createEnroll nil | Descriptor treated as device | `touchIDDevice` or `deviceWithDescriptor:error:` |
| Edges UI, sensor deaf | Extend started in finish callback, or cancel fail killed the loop, or `statusMessage` / `extendEnroll:hasUpdated:` ignored | Cancel → 400ms → extend; ignore center-op cancel fail; implement those IMPs |
| Edges never finish / no name sheet | Waited for extend `finishedWithIdentity:` / `percentCompleted:` — those do **not** fire. Settings: 6× `extendEnroll:hasUpdated:` YES → cancel → `_finishEnrollmentPhaseTwo` | Count hasUpdated YES; at 6 cancel + phase `name`. Ignore fail/interrupt after `done`. Cap-at-95 forever is the bug |
| `nix run` E0583 | Untracked `mod` file | `git add` before flake copy |
| Second proto window fights enroll | No single-instance | flock + pid path; `ss2` CLI stays unlocked |
| Remove Fingerprint toggles unlock off | List shrinks under the same click | Defer refresh; **and** require login password (Settings does) |
| Empty identity list | Strip unsigned the helper | `dontStrip`; resign after fixup |
| Frida “ready” then nothing | CLI stdin EOF | `sleep 86400 \| frida …` or `--eternalize` + `send()` |
| Dump stops at remote view | Host-only inject | Follow into the appex |

---

## 6. What we can improve

Near-term, high leverage:

1. **Frida session kit.** One wrapper: resolve appex pid, keep stdin,
   `-o` log, `--eternalize` fallback, refuse XPC/notify by default.
   Today every slice re-learns “CLI exits.”

2. **Selector encoding table.** Generate `v@:IQ` / `v20@0:8I16` from
   live `class_getInstanceMethod` and fail the helper at register time if
   our IMP does not match. Touch ID burned two encodings.

3. **Dump + trap checklist per feature.** `features.json` already has
   `state: identified → trapped → crate → slint → verified`. Enforce
   “no crate write without a trap artifact path.”

4. **Restore script.** Host baseline (Finger 1, Watch off, Dock, …) as a
   crate/ss2 recipe so probes cannot leave the machine worse.

5. **Ghidra import of BKUI / private frameworks** into the Vibe DB so
   `extendEnroll:hasUpdated:` is a decompile, not a guessed `v@:@c`.

6. **Flake fileset for proto `src/`.** Same trick as `ss2Helpers`: name
   new `.rs` files so an untracked module cannot break `nix run`.

7. **agent-device Settings profile.** Open bundle URL, wait for
   `com.apple.systempreferences`, not the runner window. Serial-only
   documented in the session name.

8. **Stop mid-slice context switches.** Edges RE paused for delete-auth
   mid-Frida. The log was luckily complete. Default: finish the trace
   file, then change product code.

---

## 6b. Storage / `du` — assumption backend (do not repeat)

**What went wrong:** General → Storage shipped with `diskutil` header (ok for
volume line) plus **timed `du` scans** for category GB, Slint bar, and `ss2 get`
as if Settings used filesystem walks. Recommendations mixed **unrelated plists**
(e.g. `com.apple.bird` `optimize-storage` treated like Store in iCloud). Ledger
marked done while live Settings serves **`com.apple.StorageManagement.Service`**
(STM XPC, extensions, `isFullySized`).

**Why it fails:** Settings shows **indexed / service-sized** rows (Documents
612 GB while AX still says “Calculating…” on others). That data is not “sum these
folders.” Apple’s path is appex → `STMServiceProtocol` → sidebar items — not `du`.

**Law (encoded in `re-facts-first.mdc`):**

1. Trap mechanism (XPC class, mach name, key) **before** crate engine.
2. Heuristic only as **`approximate-fallback`** in features.json + honest %.
3. No conflating two UI recommendations onto one trapped key without two traps.
4. UI that “looks done” with wrong numbers is **worse** than `calculating…` / `run`.

**Corrective pattern:** `docs/re/storage.md`, reset `sections.json` %, `ss2-storread`
as discovery; product read waits on entitlement/inject parity.

---

## 7. How much further can the RE process go?

**Not 10×.** The remaining waste is not “more tools.” It is (a) guessing
before a trap, (b) losing Frida sessions, (c) encoding bugs, (d) shipping
crate without clients, (e) re-RE of already-ported panes.

Realistic ceiling on this host:

| If we… | Gain |
| --- | --- |
| Always catalog + inject dump before crate | Cuts the “wrong store” rewrites (the expensive ones) |
| Persist Frida + method-only scripts per pane | Second control on the same pane is minutes, not a new attach story |
| IMP encoding check at helper boot | Eliminates a class of crash-on-first-event bugs |
| Treat live Settings once-through as mandatory for stateful sheets (enroll, pairing) | One session replaces a week of callback fiction |
| Port known RSE (wallpaper) instead of redo | Already the rule; keep it |
| Parallelize **independent** catalog/Ghidra of the *next* pane while implementing the current store | Overlap, not a shorter critical path |

What will **not** get much faster:

- AMFI / SEP / Mesa. There is no plist for a fingerprint template.
- Nested VoiceOver / Screen Time trees. The option count *is* the work.
- Privileged writes that need a signed twin. The sidecar is the cost.
- Ghidra analysis HTTP. When it is down, Frida + strings already win.

A pane with a CFPreferences key is already near the floor (Appearance).
A pane with an entitled operation graph (Touch ID enroll) has a floor of
“one complete live session + ABI-correct helper.” That floor is correct.

---

## 8. Playbook — one control

Copy this. Do not skip 3 or 8.

1. **Name it** from loctable / live AX (Settings English).
2. **Dump** the sheet that contains it (inject; follow appex).
3. **Trap** one flip; restore.
4. **Frida** only if the trap did not name the store or the call order.
5. **Map** store ordinal → public kebab / `on`/`off` in the section module.
6. **Implement** crate `get` / `apply_field`. Helper only if AMFI refuses.
7. **Prove** Settings → crate and crate → Settings.
8. **Sync** catalog + `ss2` + Slint. Same tokens.
9. **File** `docs/re/<id>.md` + `features.json` (`verified` only after 7–8).
10. **Restore** host baseline.

---

## 9. Tool map (this repo)

| Tool | Use | Do not |
| --- | --- | --- |
| Inject dylib | View tree + prefs listen | Product apply |
| Frida | Mystery setters, enroll ops, IMP proof | XPC spray on appex; product path |
| agent-device | Drive / verify AX | Sole observation channel |
| GhidraVibe | IMP, policy immediates, decompile | Block the slice if HTTP is down |
| `ss2` | Same public surface as crate | Invent CLI-only keys |
| Slint proto | Bind crate tokens | Format `Enabled` / store `1` |
| Entitled `native/*.rs` | AMFI-gated Settings classes | New `.m`/`.swift` Settings helper |
| Nix flake | Reproducible wrap + helpers | Assume untracked sources exist |

---

## 10. What “100%” still means

From `FEATURES.md` and `REMAINING.md`: `sections.json` `pct: 100` can be
**sidebar inventory**. Replacement-ready is inject dump + trap + crate
write + Settings AX both ways + clients in sync. Help blurbs and Cancel
are not features unless they persist a store.

Do not mark a slice verified because the proto opened.

---

## 11. Touch ID (worked example)

This slice is why the ranking above exists.

- Catalog + loctable named every sheet title (place, edges, name, delete
  password) before the helper was honest.
- Ghidra/strings named `LAPolicy` `0x3ef` and `externalizedContext`.
- Frida on the **appex** (not the host) named edges: cancel → 400ms →
  `createExtendEnroll…` + `setCredentialSet:` + `setIdentity:` (no uid) →
  `extendEnroll:hasUpdated:` + `statusMessage` 63/64/73/74/90.
- Wrong IMPs (`setUserID:` boxed, `statusMessage:` as objects) looked like
  “Mesa deaf.” They were ABI bugs.
- Delete without `verifyPassword:` was crate/proto privilege, not Settings.
  Settings requires the login password sheet. The crate must too.
- Unlock / Apple Pay / Watch toggles are **not** enroll/delete. Settings
  still wraps unlock/Apple Pay in `handlePasswordIfNecessary` on a pane
  window. That sheet is username + password. Proto click is `on`/`off`;
  the helper writes `setUnlockEnabled:forUserId:data:` (empty data when
  no password) plus `setUserRecordTouchIDUnlockEnabled:`. Requiring proto
  `auth` / `on,password` printed `needs login-password` on a boolean.
  Watch ON can use `toggleAutoUnlockState:…inWindow:`. Enroll and Remove
  still need the login password. Do not enable Watch in tests.
- Clients were not done until `ss2` and the proto used the same
  `delete-fingerprint` password rule and enroll phases.

One live enroll log (`/tmp/ss2-re/tid-edges-frida.log`) closed more
questions than static RE of BKUI.

---

## 12. Keep

- SIP detect in the crate; inject only when off.
- Discovery hooks; apply = Apple’s store.
- No host defaults in product code.
- No Cursor attribution on commits.
- Restore after every probe.
- Caveman in chat; **normal English in code, commits, and this file.**
- Living skill: every new wall/workaround lands in
  `.agents/skills/macos-settings-re/SKILL.md` the same session.

---

## 13. Apple Account hub English

AppleIDSettings `NAVIGATION_*` is stale (`Name, Phone, Email` /
`Password & Security`). Live Tahoe spyglass is AppleAccountUI
`SPYGLASS_SPECIFIER_*`: Personal Information, Sign-In & Security,
Payment & Shipping. iCloud nested copy is iCloudSettings
(`TITLE_SAVED_TO_ICLOUD`, `PRIVATE_RELAY`). Device names are not in
MobileMeAccounts. Hub photo is the AppleIDSettings container
`AAProfilePicture_<AccountUUID>.png` (UUID from
`MobileMeAccounts` `AccountUUID`). `~/Library/Caches/AAProfilePicture_*.png`
is Setup Assistant's local user picture — not the iCloud photo.
`AADeviceList` still returns `AppleAccount.Error
-4404`. Live list is AuthKit: `AKDeviceListRequestContext.setAltDSID:`
(from `ACAccount` `altDSID`) then
`AKAppleIDAuthenticationController deviceListWithContext:error:`.
Payload is `AKDeviceListResponse.deviceList` (`AKRemoteDevice` name +
`model` product type + `serialNumber`). `valueForKey:` on
`AKRemoteDevice` throws. Public subtitle is the Settings family name
(`MacBook Air`, `iPhone`), not the product type: prefix table plus
CoreTypes `com.apple.device-model-code` (`Mac14,2` →
`com.apple.macbookair-13-2022`). SIMachineAttributes is too old for
Apple Silicon ids. Family members live in
`FamilyCircle/CircleCache.plist`. Member photos are not in that
plist. `FamilyCircle/Images/<altDSID>` and `familycircled`
`getMemberPhoto` are the local Address Book picture (8-ball on this
host) when Settings fetched with `fallbackToLocalAddressBook:YES`.
`AAUIProfilePictureStore` is missing in the helper. `fetchFamilyPhoto…`
returns empty. Live Family photos are **`FAProfilePictureStore`**
(`initWithFamilyCircle:` + `fetchProfileImagesWithCompletion:` +
`profilePictureForFamilyMember:pictureDiameter:`). Return is NSData.
Prefetch completion needs a main-thread runloop spin. Signed-in
member GET still uses the AppleIDSettings container picture.
Never bake this host's list.

---

## 14. Proto home ≠ crate dump

Slint `HorizontalLayout { alignment: center }` disables stretch, so
label + value pack in the middle of the row. Settings lists are
label-start / value-end. Use `alignment: stretch`.

A crate `get` that prints every store key is not the Settings home
page. VPN home is configuration names + Connect + Add VPN
Configuration… — not `providers=1` / GlobalProtect bundle IDs /
on-demand dumps. Wi-Fi home is power, current SSID, Details…, Other
Networks, Personal Hotspots, Ask to join, Advanced…. Bluetooth home
is power, Discoverable, My Devices, Advanced…. Details / Advanced /
Known Networks belong on nested pages. Catalog `subsection`
(`radio` / `status` / `session`) is engine taxonomy, not Settings
English — proto groups must use `row()` with live labels.

---

## 15. Family home is FamilyCircleUI, not members-only

`docs/sections.json` `pct: 100` for Family was sidebar inventory.
Live Tahoe home (`FamilySettings.appex` + FamilyCircleUI loctable)
is members + Add Member… + Recommended + Subscriptions + Purchase
Sharing + Location Sharing.

CircleCache `family-members` is the list only. `family-meta-info`
owns Add Member enabled and `family-share-payment-enabled`.
Subscriptions subtitle is already in `com.apple.FamilyCircle`
`SubscriptionFamilyCache.subscriptionLabel.en`. Recommended “N
active items” is `FAMILY_CHECKLIST_ITEMS_LEFT_NEW` evaluated by
FamilyCircleUI against checklist item types in
`FamilyChecklistRankingConfigCache.json` (ranking, not live count).
Location “Sharing with all family” is FMF (`FMFSession`), not
CircleCache. `~/Library/Caches/com.apple.findmy.fmfcore/FriendCacheData.data`
is `signature` + `encryptedData`. Member title is
`FAMILY_MEMBER_ME_MARKER_FORMAT` (`%@ (You)`), not first+last.
Invite / purchase / location writes are XPC — GET only this pass.

---

## 16. Background Security Improvements is a Software Update flag

The appex strings said `com.apple.SoftwareUpdate` and `autoUpdateEnabled`,
so the first pass looked for that key in the user and system domains. It is
not there. The persisted flag is **`SplatEnabled`** in
`/Library/Preferences/com.apple.SoftwareUpdate.plist`, and the controller is
`SUOSUSplatController` in the dyld-shared-cache `OSUpdate.framework`
(`autoUpdateEnabled`, `autoUpdateManaged`, `setAutoUpdate:completion:`).

`CFPreferencesCopyAppValue` on `com.apple.SoftwareUpdate` does not merge the
any-user `/Library/Preferences` value, so read the system domain explicitly:
`defaults read /Library/Preferences/com.apple.SoftwareUpdate SplatEnabled`.
Write with `sudo -n defaults write … -bool` and `killall cfprefsd`; a pane
relaunch then shows the change. Enabling is unauthenticated. Disabling raises
`DisableAutoUpdateConfirmationAlert`, then `SecurityAgent` (“Background
Security Improvements is trying to modify your Privacy & Security settings.”).

AX lesson: the confirmation sheet is a `ViewBridge` remote view. Its
`Turn Off` button is in the host AX tree with `AXEnabled=true`, but
`AXUIElementPerformAction(kAXPressAction)` returns `-25205`. A real
`CGEvent` click at the button center works and raises `SecurityAgent`. The
Settings sheet closes while authorization is pending, so the switch staying
put is not proof the action was lost — check `pgrep -x SecurityAgent` and dump
that process’s AX tree.

---

## 17. Privacy Indicators is a SkyLight flag behind a hardware gate

`SecurityPrivacyExtension` links `SLSAllowPrivacyIndicatorSuppression`,
`SLSGetSuppressPrivacyIndicatorOnExternalDisplays` and
`SLSSetSuppressPrivacyIndicatorOnExternalDisplays`. The first pass searched
preference plists for a matching key and concluded “no local store”. The key
is real, but it is `SuppressPrivacyIndicatorOnExternalDisplays` in
`NSGlobalDomain`, and WindowServer only flushes it after the SPI writes. A
stale plist read makes it look absent.

Appex disassembly shows the pane's switch is the inverse of the flag: the
getter is followed by `eor w0, w0, #1`, and the setter stores `1 & ~switch`.
So `on` in the public API means “show the indicators” and maps to
`Suppress… = false`.

The pane hides the row entirely when `SLSAllowPrivacyIndicatorSuppression`
returns false. On a Mac with only the built-in display that is false, so there
is no AX row to toggle; this is hardware capability, not user state. Prove the
store through the SPI on such a host, and defer switch parity to a Mac with an
external display.

Tool trap: `swift probe.swift value` passes compiler flags in
`CommandLine.arguments`, so an argument-less probe can still look like it has
an operand and write. Slice operands only after the last `--`; a “read-only”
probe that quietly calls the setter destroys the two-way proof.

---

## 18. A runner snapshot can hide the real Settings accessibility tree

During the Privacy inventory, `agent-device snapshot` reported the
`Agent Device Runner` window even though System Settings was running. The
session's runner process remained orphaned after the task-owned session was
closed. After identifying that exact PID and stopping only that runner, native
`AXUIElement` enumeration exposed the real Settings tree and `AXPress` on a
named navigation row opened its detail view. A Settings extension transition
can briefly return only the application node, so re-read the tree without
repeating the action. The new inventory script stops if `SecurityAgent`
appears and redacts account/application names and grant-state values from
persisted snapshots.

---

## 19. Find a Settings toggle store by pressing its AX identifier, then diffing mtimes

The Analytics & Improvements pane links `CoreAnalytics`, but neither
`defaults find` nor an `fs_usage` stream filtered to `cfprefsd` named the file
behind "Improve Siri & Dictation" or "Improve Assistive Voice Features". A
whole-disk trace was too noisy to read.

The faster path is to treat the checkbox as the probe. The appex exposes stable
identifiers (`Improve_Siri_Dictation_Toggle`,
`Improve_Assistive_Voices_Features_Toggle`), so a generic AX press by
identifier can flip exactly one control. Take an mtime marker with
`touch /tmp/marker`, press, wait a few seconds, then
`find ~/Library/Preferences /Library/Preferences -name "*.plist" -newer /tmp/marker`.
One file changes per press:

- Siri → `com.apple.assistant.support`, `Siri Data Sharing Opt-In Status`
  (integer `1` = opted in, `2` = opted out).
- Assistive Voice → `com.apple.Accessibility`,
  `AXSAudioDonationSiriImprovementEnabled` (`1`/`0`).

Both are user-domain app prefs, so the crate writes them with
`CFPreferencesSetAppValue` and needs no helper or entitlement.

The extension caches both values for the life of its process. Writing the plist
from the crate updates the store immediately, but an already-open pane keeps
showing the old checkbox. Quit and relaunch System Settings (or leave and
re-enter the pane) before deciding a two-way proof failed; the fresh launch read
the crate-written state for both rows, and pressing each checkbox then wrote the
same raw values the crate reads.

---

## 20. Apple Intelligence Report is a local preference, not a report-only surface

The `SecurityPrivacyExtension` links `AppleIntelligenceReporting` and exposes
`allowAppleIntelligenceReport` / `ReportDurationUIState`, but a symbol pass alone
does not name a store. The pane itself is small: one **Report Duration** popup
(`15 minutes`, `7 days`, `Off`) and a read-only **Export Activity** button.

Selecting a duration and comparing `~/Library/Preferences` mtimes locates
`com.apple.AppleIntelligenceReport.plist`. It holds two keys:

- `reportDuration` — integer seconds: `0` off, `900` 15 minutes, `604800`
  7 days.
- `lastChanged` — a `YYYY-MM-DD HH:MM:SS ±HHMM` stamp written alongside the
  change.

Writing `reportDuration` with `defaults` or the crate and relaunching Settings
renders the matching popup value, so the crate owns the store. The confirmed
"Turn off Apple Intelligence Report?" sheet writes `0`; selecting `15 minutes`
writes `900`.

Two traps:

1. The popup can show `7 days` while `reportDuration` is still `900`. The
   appex appears to need its change-duration confirmation path when extending
   retention. Never use the popup's visual state as the write proof; read the
   plist.
2. `AXUIElementCreateApplication` can report the application itself as its
   focused window on macOS 26, which makes a naive AX walk recurse
   `AXApplication → AXApplication`. Seed from `AXWindows` and retry; if the
   content group stays empty, quit and relaunch Settings.

---

## 21. System Services is the second location gate, and it needs the user

The Location Services pane's **System Services** row opens a sheet with nine
toggles plus a Control Center location-icon option. Every toggle has a stable AX
identifier (`Setting time zone_Toggle`, `Mac Analytics_Toggle`, …), and every
one of them raises the administrator sheet:

> Privacy & Security is trying to modify your system settings. Enter your
> password to continue with Privacy & Security.

The AX press returns success and the checkbox does not move; `clients.plist`
does not change. This is the same authorization class as the master Location
Services switch, not a per-app grant, so a non-interactive crate write cannot
reproduce it. Treat System Services writes as user-required.

The read side is still free: the sheet is generated from `clients.plist` entries
with `isSystemService = true`, which the crate already parses.

Probe hazard: a naive AX walk from the application reaches the pane **behind**
the sheet first, so "the first checkbox" can be a real app row. Scope to the
`AXSheet` element, and copy `clients.plist` before probing. Restoring the copy
and restarting `locationd` returns all 77 entries to their original
`Authorized` values.

## 22. System Services sheet: AXValue lies and `clients.plist` is not its store

Golden Gate 27.2.1's Privacy → Location Services → **Details…** sheet draws nine
SwiftUI toggles that all report `AXValue = "0"` whether they are blue (on) or
grey (off). The earlier pass that concluded "every toggle stays 0 after a press"
was reading that constant; the screenshots from the same host show all nine on.
Rule: for a SwiftUI `Toggle` in this sheet, `AXValue` is not evidence — capture
the sheet and look.

The store also is not the flag the pane's per-app list uses. Setting
`Authorized = true` on `CarbonAnalytics.bundle` alone, on `TimeZone.bundle`
alone, and on `TimeZone.bundle` with `Registered = true` all left their rows
off; the values persisted through the `locationd` restart, so the write landed.
`locationd` names the real path: `CLInternalService
-promoteSystemServiceWithBundlePath:replyBlock:`,
`isBundlePathRegisteredSystemService:`, `performFullSystemServiceSetup`, and a
"SystemService gating harvester … in isClientAuthorizedMap" path. The appex
holds `SystemService` values with a `bundles: [String]` field; the sheet asks
`locationd` about promoted bundles rather than reading `clients.plist`.

Two probe traps worth keeping:

- a **clean** `killall locationd` rewrites `clients.plist` from memory and
  silently drops an on-disk edit; use `killall -9 locationd`, then read the key
  back before trusting the probe.
- one observation where setting `Authorized` on all 16 `isSystemService` clients
  made every row draw on is **not** reproducible per row, so treat it as an
  artefact of the bulk edit, not as the mapping.

Writes remain user-gated by the administrator sheet. Do not ship a crate write
that edits `Authorized` and calls it System Services parity.

## AutoFill Safari container prefs (2026-12-06)

Settings AutoFill toggles commit `AutoFillPasswords` / `AutoFillFromiCloudKeychain`
in the **Safari container** plist, not `~/Library/Preferences/com.apple.Safari.plist`.
`defaults write com.apple.Safari` from an unsigned process hits the wrong file.

Mutate with `/usr/bin/defaults write <container-path> <key> -bool …` only.
Rewriting the whole container plist via the Rust `plist` crate (XML) produced
non-Apple date fractions and wiped sibling keys; Safari relaunch reseeded ~85 keys.
Delete After Use = `DeleteVerificationCodes` on `com.apple.onetimepasscodes` and
`com.apple.MobileSMS` (async prefs).

## Pages mobile + ShojiAqua Settings appexes (2026-12-06)

Treemap `docs/index.html`: phones force List layout (full-width taps);
Map/List toggle on desktop. Atlas mobile: one column, 52px feature rows.

Ammonia: host `System Settings` was already on `libShojiAqua` blacklist, but
ExtensionKit panes (`FamilySettings`, `AppleIDSettings`, …) still loaded MD3.
Appended Settings appex exec names to that blacklist; quit+reopen Settings
verified Passwords/Family appexes clean.

## Share iCloud Analytics SET (2026-12-06)

Settings UI writes through `AKAppleIDAuthenticationController.setConfigurationInfo:forIdentifier:forAltDSID:`
(`com.apple.idms.config.privacy.icloud.data`), not a local plist. Accounts4.sqlite
is a mirror. `ss2-aamgmt icloud-analytics` implements that path; crate SET execs it.
On Golden Gate 27.2.1 ad-hoc helper often dies SIGKILL (137) on that command while
`status`/`devices` and lighter privacy readers still run — same class of AMFI wall
as Screen Time writes. Do not SQL-only UPDATE and claim SET.

## ss2-idms AuthKit-only still SIGKILL (2026-12-06)

Split Share iCloud Analytics SET into `ss2-idms` (AuthKit ents only; altDSID
from Accounts4.sqlite via crate). Avoids ACAccountStore entitlement mix that
killed `ss2-aamgmt icloud-analytics`. Ad-hoc `ss2-idms` still exits 137 on
`setConfigurationInfo:…` (bare 139). Architecture correct; AMFI blocks claim.

## Screen Saver sleep-timing warning predicate (2026-12-06)

Wallpaper.appex `ScreenSaverWarningView` shows when
`0 < IOPM Display Sleep Timer (sec) < ByHost idleTime`. Prove by flipping only
the Screen Saver delay popup (not `pmset`): After 20 min (1200) + displaysleep
60 min → hidden; After 2 hours (7200) → warning AX appears with Lock Screen
Settings inline CTA; restore 1200. Never flip power prefs to force the banner.

## Apple Intelligence Report upward duration (2026-12-06)

AX pick `15 minutes` → `7 days` updates `userPresentedValue` only. Store
stays `900` until the nested page is dismissed (**Go Back** / leave) — then
`reportDuration=604800`. No sheet. `_presentChangeDurationReportAlert` belongs
to **Location Access Report**, not AI Report. Open-popup AX ≠ store proof.

## Location Access Report SET (2026-12-06)

`LocationAccessRecordsAge` in `com.apple.locationaccessstored` is a mirror.
Age=`0` hides the Privacy root row; `defaults write` Age=`7` does **not**
surface it. Settings calls
`CLLocationAccessRecorder.setLocationAccessRecordAsActiveForDays:completionHandler:`
(`v32@0:8q16@?24`; ent `com.apple.private.locationaccessstore.administer` + mach
`com.apple.locationaccessstored.registration` on SecurityPrivacyExtension).
Product: `ss2-locaccess` + tokens `off`/`7-days`. Ad-hoc + administer →
SIGKILL 137; empty ad-hoc `status` works (`interval=0`) but SET times out.
Frida 17 needs `frida_tools/bridges/objc.js`; `ObjC.Block` into this arm64e
appex destroys the script **and kills the extension** — log
`Extension process \`Privacy & Security(<pid>)\` exited.` (pids **3930**,
**69188** on 2026-12-06). Use `scripts/ss2-watch-pid.sh` /
`scripts/ss2-frida-attach.py` → `artifacts/re-errors.log`. Do not silent-
continue after an appex death. GET claimed; SET AMFI-walled like `ss2-idms`.
