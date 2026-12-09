# Outer loop queue

Sidebar inventory for waves 0–9 is catalogued. **Replacement work is not
done.** See [`REMAINING.md`](./REMAINING.md). Current slice: Privacy category
identity (PS-17 / PS-14). Golden Gate's Privacy pane draws the Accessibility
category as **Device Control and Data Access**: `Localizable.loctable` key
`ACCESSIBILITY` carries that title, `TCCServiceList.plist` maps the row to
`{serviceClass: TCCServiceAccessibility}` without a `serviceName`, and the class
supplies the key (`SecurityPrivacyExtension.TCCServiceAccessibility`,
`TCCServiceAccessibility.swift`). The AX navigator and URL token are unchanged
(`Device Control and Data Access_Navigator`, `Privacy_Accessibility`), so the
crate group and `ss2 route` now use the live title while the services stay
`kTCCServiceAccessibility` + `kTCCServicePostEvent`. Separately,
`PrivacyServicesProvider.swift` lists `SystemPolicyAppDataDetailed` and
`FileProviderDomain` beside the five folder services, matching
`FILE_ACCESS_COMBINED_SUMMARY` ("files, folders, and other app data"), so
`kTCCServiceSystemPolicyAppData` now files under Files & Folders with an
**App Data** scope; `FileProviderDomain` stays a lead. The external AX dump
tool was fixed to start from windows, guard the
`AXApplication -> AXApplication` self-loop and truncate its output, but the host
still exposes no usable pane window, so a nested live capture remains blocked on
inject/Frida. Prior slice: Location System Services read-only detail (PS-26). The sheet is nine toggles plus the Control
Center location-icon option; the crate carries all ten with Settings
English labels and AX identifiers (`location::SYSTEM_SERVICE_ROWS`) and `ss2`
prints `location-system-services=10` plus one
`location-system-service:<slug>=settings-only` row each; Slint renders the
same fixed group. The sheet's state is **not** the per-client `Authorized`
flag: `locationd` holds the gating map and promotes bundles through the
entitled `CLInternalService -promoteSystemServiceWithBundlePath:` path, and
every press raises the administrator password sheet, so writes stay
`Unsupported`. The 16 `isSystemService` store entries remain a diagnostic
(`location-system-clients` / `location-system-client:<key>`), never the sheet
state. Earlier: Automation
target grants (PS-22). Automation rows are sender→target pairs in the per-user
TCC database; Golden Gate keeps that database in
`ProtectedSystem/<uuid>/Data/Library/Application Support/com.apple.TCC/TCC.db`
and the crate resolves the container owned by `getuid()` instead of the retired
`$HOME` path. The pair is `client` (sender: bundle id or absolute path) plus
`indirect_object_identifier` (controlled bundle id, type 0), and Golden Gate
also requires the controlled app's requirement in
`indirect_object_code_identity`; without that blob the privacy appex silently
drops the pair even though the `access` row exists. `automation_grant`,
`reset_automation_grant` and `remove_automation_grant` write `auth_value`
2/1/delete, `TccGrant::automation_visible` mirrors the pane filter, and `ss2`
prints `automation:<sender>:<target>` with `on`/`off`/`ask`/`remove`; Slint
shows `Sender → Target`. Live two-way: a Settings switch wrote 0 and `ss2`
wrote 2 back into the live switch; inserting `Terminal → Calculator`/`Finder`
added a tenth group and removing both restored 9 groups / 219 rows.
`killall tccd` is a no-op on Golden Gate and is not needed for the pane.
Enforcement is proven: OpenCode → System Events off made `osascript` fail
`-1743`, and on made the same command succeed.
Prior slice: Privacy URL routing and the
decision event (PS-37). `privacy::route_url` resolves Apple
`Privacy_*` links and `ss2://privacy?...` to `PrivacyRoute { page, group,
service, client, anchor }`, accepting case and `_`/`-` variants and erroring on
an unknown token; a unit test proves every permission group has a route.
`ss2 route <url>` prints it and Slint selects the group or named client row.
Settings itself writes through the entitled
`TCCAccessSetForPath`/`TCCAccessResetForPath` manager API; the same call from an
ad-hoc probe returned `false` without writing, and a synchronous prompt reply
stays inside `tccd`'s `TCCAccessRequest`. A direct database write now posts
`com.apple.tcc.access.changed` after the `tccd` reload, matching the notify name
`tccd` publishes. Earlier slice: TCC snapshot correctness (PS-38). Backups now go through SQLite's online backup API
(`.timeout` + `.backup`) instead of `fs::copy`, the snapshot must pass
`PRAGMA integrity_check`, and a failed snapshot aborts the write instead of
being ignored. A unit test holds a live WAL writer open; a live grant/remove
round-trip produced pre-write and pre-removal snapshots with
`integrity_check = ok` on this host's rollback-journal (`delete`) database, and
`HOME=/dev/null` refused the write. `ss2 get privacy` reports
`tcc-backup`, `tcc-backup-integrity` and `tcc-backup-journal-mode`. The same
slice now reads code-requirement identity: `TccGrant.code_requirement` carries
`access.csreq`, and `code_requirement_state` decodes it and compares it with
the client's current `codesign -d -r-` (`match`/`stale`/`unpinned`/`unknown`).
`codesign`'s ad-hoc `# designated =>` prefix is parsed now, so those clients no
longer store a NULL blob. Host: 83/86 grants pinned, Xcode/helper `match`, a
re-signed probe `stale`, regrant `match`. Restore is implemented too:
`restore_backup` / `ss2 set privacy tcc-restore <path>` accepts only ss2
snapshots, requires a matching `user_version`, snapshots the live database
first, runs `.restore` under `sudo -n`, then `quick_check` and a `tccd` reload;
a live 86-row pre-grant snapshot took a 87-row probe grant back to 86 with
Xcode's grants intact. Batch verification is explicit:
`privacy::code_requirement_report()` / `ss2 get privacy tcc-csreq-report`
walks every user and system grant once and reports match/stale/unpinned/
unknown plus each exceptional row. Live 86: 40 match, 2 stale
(`org.prismlauncher.PrismLauncher`, `dev.shoji.ShojiCaptureWindow`), 3
unpinned, 41 unknown (mostly uninstalled clients). Every mutation also appends
`PRAGMA wal_checkpoint(TRUNCATE)` in the same `sqlite3` call; the unit test
holds a live WAL writer and asserts a zero-byte sidecar, and a live grant/remove
probe went 86→87→86. Current slice now also covers PS-39: `privacy::ManagedStatus`
reads `CFPreferencesAppValueIsForced` (`com.apple.applicationaccess`),
`CP_CaspianProfilesAreInstalled`, `CP_ManagedAccessibilityBundleIDs`,
`profiles status -type enrollment`, SIP and admin membership; `ss2 get privacy`
exposes `managed-*`, `mdm-enrolled`, `dep-enrolled`, `caspian-profiles`,
`managed-accessibility`, `privacy-user` and `user-admin`, and writes for a
profile-owned control or a managed Accessibility bundle return `Unsupported`.
Live host has no profile (all `none`) and an unmanaged TCC probe still
granted/removed. A live forced-value proof is blocked because Golden Gate's
`profiles install` only directs to System Settings. Accessories read is also in:
`privacy::accessories()` reads `HIDRMDeviceState` from
`ioreg -a -r -l -w 0 -c IOHIDDevice`, collapses usage interfaces and exposes
`accessory:<slug>` on/off (`Allowed` = Approved). Live host: four built-in
`Allowed` rows; approval/denial stays blocked behind the
`com.apple.private.accessory-access` XPC service in `accessoryaccessd`.
System Extensions now expose the pending/restart signals too:
`SystemExtensionsStatus` reads the db's `developerMode`, `rebootRequired` and
`extensionPolicies`, and maps `state` with the sysextd vocabulary
(`activated_waiting_for_user` = pending approval, `*_on_reboot` = restart
required). Live: one enabled GlobalProtect extension, 0 pending, developer mode
off, no reboot. Approval mutation still belongs to Login Items & Extensions.
Prior slice: Gatekeeper
"Allow applications from" read parity (PS-30). Settings' popup reads
`SecAssessmentControl` (`ui-status`, `ui-get-devid`, `ui-get-notarized`);
the read-only `ss2-gkread` helper now reports the same three booleans and
`privacy::GatekeeperStatus` maps them to App Store / App Store & Known
Developers / Anywhere (plus the appex's App Store and notarized applications
state). Live host: App Store & Known Developers. Every write is
authorization-gated on Golden Gate (`errKCAuthFailed`, `SPErrorDomain 4`, or
"confirmed in System Settings"), so the crate returns `unsupported` and no
write is claimed. Prior slice: Analytics read API parity (PS-27), where the
plist is the store but Settings and the daemon read `CrashReporterSupport`.
A read-only `ss2-crread` helper calls `CRIsAutoSubmitEnabled`,
`CRIsThirdPartyApplicationDataSubmissionEnabled` and
`CRAutoSubmitPreferenceIsLocked`; `privacy::DiagnosticsStatus` prefers those
values and `ss2 get privacy analytics-managed` exposes the profile lock, with a
Slint hint when the switch is managed. A crate plist write is immediately
observed by `CRIsAutoSubmitEnabled` (proven off then restored on), so
`CRSetIsAutoSubmitEnabled` is not needed and is not exported on this OS. Share
iCloud Analytics stays account-scoped. Earlier slices: Lockdown Mode live state
(PS-32); Sensitive Content Warning row (PS-29); FileVault state + root `fdesetup list` users (PS-31);
Apple Advertising visibility (PS-28); Firewall global + Options round-trips
(PS-36); Advanced auto-logout, pane-password and Secure Token reads (PS-35);
TCC schema guard
(PS-38) and `auth_value` classification (PS-37).

Analytics & Improvements
owns Siri (`com.apple.assistant.support`) and Assistive Voice
(`com.apple.Accessibility`) alongside the crash-reporter flags; iCloud Analytics
stays account-scoped. Privacy Indicators (PS-42) store is implemented and
proven; its Settings switch is hardware-gated on an external display. Function Keys app list still has no
mapping plist (`com.apple.controlstrip` / Keyboard-Settings.extension empty).
Modifier Keys stay GET (IOHID does not persist). Private Relay /
Hide My Email stay GET (`networkserviceproxy` NSKeyedArchiver blobs).
Entitlement/admin/password applies stay GET.

Feature checklists: `docs/re/<id>.features.json` (`kind: read` ≠ proven write).

| Wave | Id | Title | Issue | Features | Appex |
| --- | --- | --- | --- | --- | --- |
| 2 | `battery` | Battery | #9 | 11 (100%) | yes |
| 2 | `bluetooth` | Bluetooth | #6 | 13 (100%) | yes |
| 2 | `network` | Network | #7 | 9 (100%) | yes |
| 2 | `vpn` | VPN | #8 | 6 (100%) | yes |
| 2 | `wifi` | Wi-Fi | #5 | 101 (100%) | yes |
| 3 | `focus` | Focus | #12 | 6 (100%) | yes |
| 3 | `notifications` | Notifications | #10 | 8 (100%) | yes |
| 3 | `screen-time` | Screen Time | #13 | 8 (100%) | yes |
| 3 | `sound` | Sound | #11 | 13 (100%) | yes |
| 4 | `accessibility` | Accessibility | #18 | 6 (100%) | yes |
| 4 | `desktop-dock` | Desktop & Dock | #14 | 10 Dock writes proven; pane body still open | yes |
| 4 | `displays` | Displays | #15 | 4 (100%) | yes |
| 4 | `menu-bar` | Menu Bar | #16 | 5 (100%) | yes |
| 4 | `privacy` | Privacy & Security | #20 | 8 (100%) | yes |
| 4 | `siri` | Apple Intelligence & Siri | #19 | home SET + Suggestions; shortcut write / delete-history GET | yes |
| 4 | `spotlight` | Spotlight | #17 | 2 (100%) | yes |
| 5 | `lock-screen` | Lock Screen | #21 | idle+display-off write; require-password GET | yes |
| 5 | `touch-id` | Touch ID & Password | #22 | 3 (100%) | yes |
| 5 | `users-groups` | Users & Groups | #23 | 3 (100%) | yes |
| 6 | `apple-account` | Apple Account | #24 | 2 (100%) | yes |
| 6 | `family` | Family | #25 | 1 (100%) | yes |
| 6 | `game-center` | Game Center | #28 | 1 (100%) | yes |
| 6 | `internet-accounts` | Internet Accounts | #27 | 1 (100%) | yes |
| 6 | `passwords` | Passwords | #26 | 1 (100%) | yes |
| 6 | `wallet` | Wallet & Apple Pay | #29 | 1 (100%) | yes |
| 7 | `cds-dvds` | CDs & DVDs | #35 | 1 (100%) | yes |
| 7 | `game-controllers` | Game Controllers | #34 | 1 (100%) | yes |
| 7 | `headphones` | Headphones | #30 | 1 (100%) | yes |
| 7 | `keyboard` | Keyboard | #31 | 3 (100%) | yes |
| 7 | `mouse` | Mouse | #32 | 3 (100%) | yes |
| 7 | `printers` | Printers & Scanners | #36 | 2 (100%) | yes |
| 7 | `trackpad` | Trackpad | #33 | 18 (100%) | yes |
| 8 | `about` | About | #37 | 5 (100%) | yes |
| 8 | `airdrop-handoff` | AirDrop & Handoff | #40 | 2 (100%) | yes |
| 8 | `coverage` | AppleCare & Warranty | #42 | 1 (100%) | yes |
| 8 | `date-time` | Date & Time | #44 | 2 (100%) | yes |
| 8 | `language-region` | Language & Region | #43 | 2 (100%) | yes |
| 8 | `login-items` | Login Items & Extensions | #41 | 2 (100%) | yes |
| 8 | `profiles` | Device Management | #49 | 1 (100%) | yes |
| 8 | `sharing` | Sharing | #45 | 2 (100%) | yes |
| 8 | `software-update` | Software Update | #38 | 2 (100%) | yes |
| 8 | `startup-disk` | Startup Disk | #48 | 2 (100%) | yes |
| 8 | `storage` | Storage | #39 | 3 (100%) | yes |
| 8 | `time-machine` | Time Machine | #46 | 2 (100%) | yes |
| 8 | `transfer-reset` | Transfer or Reset | #47 | 1 (100%) | yes |
| 9 | `class-progress` | Class Progress | #52 | 1 (100%) | yes |
| 9 | `classroom` | Classroom | #51 | 1 (100%) | yes |
| 9 | `follow-up` | Follow-up | #50 | 1 (100%) | yes |
| 9 | `home` | Home | #53 | 2 (100%) | yes |
