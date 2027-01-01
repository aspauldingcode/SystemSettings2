# Privacy & Security — RE notes

Host: macOS Golden Gate 27.2.1 (26B131). `com.apple.settings.PrivacySecurity.extension`.

## Stores

- User TCC: `~/Library/Application Support/com.apple.TCC/TCC.db` `access`
  (`service`, `client`, `client_type` 0=bundle/1=path, `auth_value` 2=allow).
- System TCC: `/Library/Application Support/com.apple.TCC/TCC.db` for Full
  Disk Access, Screen Recording, Accessibility, input monitoring.
- Gatekeeper: `spctl --status` / `--assess` / `--add`; quarantine is
  `com.apple.quarantine` (Settings' Open Anyway).

## Schema guard (2026-12-04)

`reset_client`, `remove_client` and `set_grant` run `ensure_schema` before any
backup or write:

1. `PRAGMA user_version` (recorded in the backup filename as `-v<n>`).
2. `PRAGMA table_info(access)`; `service`, `client`, `client_type` and
   `auth_value` must exist.

A missing column returns `unsupported TCC schema: access is missing …` instead of
issuing SQL against a changed table. Golden Gate 27.2.1's system database is
`user_version = 0` and has all four columns (plus `auth_reason`,
`auth_version`, `csreq`, `policy_id`, `indirect_object_identifier`,
`flags`, `last_modified`, `pid`, `boot_uuid`, `last_reminded`,
`one_time_reprompt_eligible`, `reminder_count`).

### Consistent snapshots (2026-12-06)

Backups used `fs::copy`, which can capture a torn page set while `tccd` writes
and ignores a `-wal`/`-shm` sidecar. `privacy::backup_db` now:

1. Runs `sqlite3 <db> ".timeout 5000" ".backup '<dest>'"` — SQLite's online
   backup API takes a transaction-consistent snapshot in any journal mode.
2. Opens the snapshot and requires `PRAGMA integrity_check` to return `ok`;
   otherwise the snapshot is deleted and the write is refused.
3. Records the snapshot's `PRAGMA journal_mode` and size in `TccBackup`.

Every grant/deny/reset/remove now propagates a backup failure (`?`) instead of
ignoring it, so a write cannot outrun its snapshot. Golden Gate's system
`TCC.db` is `journal_mode = delete` (rollback journal, not WAL); the unit test
`tcc_backup_uses_online_snapshot_under_wal` holds a live WAL writer open and
proves the snapshot still contains the committed row.

Live round-trip: granting `kTCCServiceAccessibility` to `/tmp/SS2BackupProbe`
produced `TCC.db-1796603062-v0.db` (probe row absent: pre-write state),
removing it produced `TCC.db-1796603087-v0.db` (probe row present:
pre-removal state). Both snapshots report `integrity_check = ok` and
`journal_mode = delete`; the system grant count returned to its 86-row
baseline. With `HOME=/dev/null` the same grant fails with an I/O error before
touching the database (row count unchanged), proving the fail-closed path.

`ss2 get privacy` exposes the newest snapshot: `tcc-backup`,
`tcc-backup-integrity`, `tcc-backup-journal-mode`
(`privacy::TccBackupStatus`).

Every grant/deny/reset/remove now appends `PRAGMA wal_checkpoint(TRUNCATE)` to
the same `sqlite3` invocation that commits the row (`with_wal_checkpoint`).
On Golden Gate the database is rollback-journal, so the pragma is a harmless
no-op; on a WAL database it keeps the committed pages out of `-wal` instead of
waiting for `tccd` to checkpoint them. A checkpoint that cannot run (for
example a competing reader) must not fail the mutation — SQLite checkpoints
later and the commit is durable. The unit test
`mutation_checkpoint_truncates_wal_sidecar` keeps a WAL writer open, applies a
mutation through `with_wal_checkpoint`, and asserts the sidecar is zero bytes
while both rows remain. Live probe: grant then remove
`/tmp/SS2CheckpointProbe` moved the system grant count 86→87→86.

### Restore (2026-12-06)

`privacy::restore_backup(path)` / `ss2 set privacy tcc-restore <absolute path>`
restores a snapshot with these guards:

1. The path must canonicalize inside `~/Library/Application Support/ss2/tcc-backups`,
   so an arbitrary SQLite file cannot become the permission store.
2. The snapshot must pass `PRAGMA integrity_check` and its `user_version` must
   equal the live database's.
3. A safety snapshot of the live database is taken before `.restore`.
4. The live database must pass `PRAGMA quick_check` afterwards; a failure names
   the safety snapshot to undo with. `tccd` reloads.

Every snapshot is the **pre-write** state of the operation that created it, so
restoring the newest snapshot undoes the last write — it can also bring back a
row that a later write removed. During the live proof, restoring the newest
snapshot resurrected an earlier `/tmp/SS2CsreqProbe` row; the clean 86-row
snapshot was the one created by the grant itself.

Live round-trip: a clean 86-row snapshot, grant
`kTCCServiceAccessibility:/tmp/SS2RestoreProbe` (live 87, new pre-grant
snapshot 86), then `ss2 set privacy tcc-restore <pre-grant snapshot>` returned
the live database to 86 rows with zero `/tmp/SS2*` rows, `quick_check = ok`,
Xcode's grants intact, and a safety snapshot of the 87-row state kept for undo.

`.restore` is a SQLite dot-command under `sudo -n`; a host without passwordless
sudo reports the root-required error instead of claiming success.

### Code-requirement identity (2026-12-06)

`access.csreq` is how `tccd` pins a grant to the code it approved. `load_db`
now reads `hex(csreq)` and `TccGrant` carries `code_requirement:
Option<Vec<u8>>`; `TccGrant::pinned()` is true only for a non-empty blob. A row
with no `csreq` matches any binary or bundle with that identifier, which is why
Settings records one for every real grant.

`privacy::code_requirement_state(service, client)` compares the stored blob
with the client's current signature:

1. Decode the stored blob with `csreq -r <blob> -t` (requirement text).
2. Resolve the client (bundle id via LaunchServices, or the stored path) and
   read `codesign -d -r-` (`designated => …`).
3. Normalize whitespace and compare → `match` / `stale` / `unpinned` /
   `unknown`.

`codesign` prints an implicit/ad-hoc requirement as `# designated => …`; the
old parser required the bare prefix, so `csreq_blob` silently returned `None`
for those clients and stored a NULL requirement. Both prefixes are accepted
now, and an ad-hoc probe stores a 104-byte blob instead of NULL.

Host: 83 of 86 system grants are pinned; the three unpinned rows are
`kTCCServiceDeveloperTool|com.apple.Terminal`,
`kTCCServiceSystemPolicyAllFiles|/usr/local/bin/hider` and
`kTCCServiceScreenCapture|…/capture_window`. Live checks: Xcode and the
Microsoft AutoUpdate helper decode to the same requirement as their signatures
(`match`). A probe path was granted, re-signed ad-hoc, and reported `stale`
(its `cdhash` requirement changed); removing and re-granting the re-signed
binary stored a fresh blob and reported `match`. Probe row and file were
removed, restoring the 86-row baseline.

`ss2 get privacy` prints `tcc-csreq` (pinned count), `tcc-csreq-missing`
(unpinned count) and `tcc-csreq:<service>:<client>` for one row.
`privacy::code_requirement_report()` verifies every user and system grant in
one pass and returns `CodeRequirementReport { matched, stale, unpinned,
unknown, rows }`; `ss2 get privacy tcc-csreq-report` prints the four counts
plus one `tcc-csreq-stale:<service>:<client>` or
`tcc-csreq-unknown:<service>:<client>` line per exceptional row. The report is
opt-in — `ss2 get privacy` does not run it — because it executes `csreq` and
`codesign` for every grant. Live host: 86 grants → 40 match, 2 stale
(`org.prismlauncher.PrismLauncher` Full Disk Access and
`dev.shoji.ShojiCaptureWindow` Screen Recording were re-signed after approval),
3 unpinned and 41 unknown. Most unknowns are clients that no longer exist
(uninstalled apps, removed `/nix/store` binaries); `unknown` is the honest
answer when the client path cannot be resolved. The Settings↔`tccd` prompt
after a re-sign, and a policy for unpinned rows, remain open.

### Automation target grants (PS-22, Golden Gate 27.2.1)

Automation is the only privacy group whose row is a **pair**: the requesting app
(`access.client`) plus the controlled app
(`access.indirect_object_identifier`). Golden Gate 27.2.1 stores the pair like
this in the per-user database:

| Column | Value |
| --- | --- |
| `service` | `kTCCServiceAppleEvents` |
| `client` | sender bundle id, or absolute executable path for shells/CLIs |
| `client_type` | `0` bundle id, `1` absolute path |
| `auth_value` | `2` On, `0` Off (`1` prompt/unset) |
| `indirect_object_identifier_type` | `0` (bundle identifier) |
| `indirect_object_identifier` | target bundle id, e.g. `com.apple.finder` |
| `indirect_object_code_identity` | **target app's** requirement blob (`FADE0C00…`) |
| `csreq` | **sender** requirement blob |
| `flags` | `NULL` for a Settings-written pair |

`indirect_object_code_identity` is mandatory. The privacy appex builds the
row's indirect-object identity from it; a row with the pair but a `NULL`
identity is silently dropped. The appex strings name the failure paths
(`createAppDataAuthorizationRecord: No indirect object in record`,
`indirectObjectIdentityDict: Missing indirect object`,
`Indirect object is not a bundle identifier`). Proven live: a row
`Cursor → Calculator` was invisible until the blob was filled, then appeared;
deleting the blob removed it from the pane again without a `tccd` restart.

Store location: Golden Gate moved the per-user TCC database out of
`$HOME/Library/Application Support/com.apple.TCC/TCC.db` (that path no longer
exists; `REG.db` still lists it) into a per-user
`ProtectedSystem/<container UUID>/Data/Library/Application Support/com.apple.TCC/TCC.db`.
The UUID is not derivable, so the crate scans `ProtectedSystem` for the
database owned by `getuid()` and takes the most recently modified match. A root
run cannot claim a user's database, and no host login is hardcoded.

`killall tccd` does **not** restart Golden Gate's `tccd` (both the user and
system instances ignore SIGTERM; their PIDs survive). It is not needed for the
Automation pane: the appex reads committed database state when the pane loads,
so closing and reopening Settings is enough. The crate keeps the existing
reload/notify for the older restart path.

Live proof (host baseline: 219 access rows, 26 AppleEvents pairs, 9 groups):

- Settings → crate: pressed Cursor's `Preview` switch `1 → 0`; the per-user
  database changed `auth_value 2 → 0` for
  `(com.todesktop.230313mzl4w4u92, com.apple.Preview)`.
- Crate → Settings: `ss2 set privacy automation:…:com.apple.Preview on` moved
  the live switch `0 → 1` and wrote `auth_value = 2`; no relaunch.
- Insert: `automation:com.apple.Terminal:com.apple.calculator on` created the
  pair with a 48-byte sender `csreq` and a 48-byte target identity, and added a
  tenth group to the pane. `automation:com.apple.Terminal:com.apple.finder on`
  repeated it (Finder rows `1 → 2`). Removing both returned the pane to nine
  groups and the database to 219 rows.
- `ss2 get privacy` now prints one `automation:<sender>:<target>=on|off` line
  per pair the pane can render; `ss2 set privacy <automation key> on|off|ask|remove`
  writes, resets to prompt (`auth_value = 1`) or deletes the pair. The crate's
  `ask`/`remove` tokens are extensions: the pane itself only toggles.
- Enforcement: with `ai.opencode.desktop → com.apple.systemevents` set `off` by
  the crate, `osascript -e 'tell application "System Events" to get name of
  first process'` failed `-1743 Not authorized to send Apple events to System
  Events`; setting the same pair `on` made the identical command succeed. This
  proves an out-of-band write controls real AppleEvent delivery, not just the
  pane. Toggling `/bin/zsh` did **not** affect the same command: TCC attributes
  the event to the responsible GUI app, so test the responsible app's pair, not
  the shell that launched the script.

The 219-row baseline above is the count during the probe. The database now
holds 220 rows because a `kTCCServiceBluetoothAlways`/`com.apple.Terminal` row
appeared at 22:22 on 2026-12-07, after the AppleEvents work; it is unrelated to
these probes and was left in place. `Cursor → Preview` is back at `auth_value 2`
(its `last_modified` records the two real toggles). Reload is
`launchctl kickstart -k gui/<uid>/com.apple.tccd`; the uid is resolved at
runtime and `killall tccd` is only a fallback for hosts that honor SIGTERM.

### Managed / restricted environment (2026-12-06)

PS-39. Settings locks a privacy control for independent reasons, so the crate
keeps them apart instead of guessing from one flag:

| Signal | Source Settings uses | Crate |
| --- | --- | --- |
| Profile forces a value | `CFPreferencesAppValueIsForced` + `CFPreferencesCopyAppValue` on `com.apple.applicationaccess` (`allowDiagnosticSubmission`, `allowSiriServerLogging`, `allowAppleIntelligenceReport`) | `privacy::forced_restriction(key)` / `managed_restriction(token)` |
| Machine managed | `CP_CaspianProfilesAreInstalled()` (the appex's `areCaspianProfilesInstalled`) | `ManagedStatus::caspian_profiles` |
| Accessibility app locked | `CP_ManagedAccessibilityBundleIDs()` (the appex passes it to `isAppPathManaged(appPath:managedBundleIDs:)`) | `ManagedStatus::managed_accessibility`, `privacy::accessibility_client_managed` |
| Enrolled | `profiles status -type enrollment` (`MDM enrollment:`, `Enrolled via DEP:`) | `ManagedStatus::{mdm_enrolled,dep_enrolled}` |
| SIP | `csr_get_active_config` | `ManagedStatus::{sip_enabled,sip_config}` |
| Admin user | `getpwuid(getuid())` + `dseditgroup -o checkmember … admin` | `ManagedStatus::{user,user_admin}` |

The appex strings confirm the UI contract: "This setting has been configured by
a profile.", "This setting cannot be changed because of an installed profile.",
and "Tooltip message when the setting is disabled by a profile". The imports
`_CFPreferencesAppValueIsForced`, `_CP_CaspianProfilesAreInstalled` and
`_CP_ManagedAccessibilityBundleIDs` are the same three signals.

`ss2 get privacy` exposes `managed-sip`, `managed-sip-config`, `mdm-enrolled`,
`dep-enrolled`, `caspian-profiles`, `managed-accessibility`,
`managed-accessibility:<bundle>`, `privacy-user`, `user-admin`,
`managed-apple-intelligence-report`, `managed-diagnostic-submission` and
`managed-siri-server-logging`. Managed tokens print `on`/`off`, or `none` when
no profile owns the key.

Writes are refused before they touch a store when a profile owns the control:
`analytics-share-mac` / `analytics-share-developers`
(`managed-diagnostic-submission`), `analytics-share-siri`
(`managed-siri-server-logging`), `apple-intelligence-report`
(`managed-apple-intelligence-report`), and every Accessibility grant/revoke for
a bundle in `CP_ManagedAccessibilityBundleIDs`. That is the PS-39 "never report
a blocked write as success" rule at the crate boundary.

Live host (Golden Gate 27.2.1): SIP off with mask `4207`, no MDM, no DEP, no
Caspian profiles, no managed Accessibility bundles, current user is an admin,
and all three restrictions `none`. A `system-grants` probe still granted and
removed `/tmp/SS2ManagedProbe` (87 → 86), so the guard does not block an
unmanaged host. The `CFArray` decoder is unit-tested with a synthetic Core
Foundation array, and enrollment parsing is unit-tested both ways.

Wall: `profiles install -path` now prints "profiles tool no longer supports
installs. Use System Settings Profiles to add configuration profiles.", so a
managed value cannot be created headlessly. The managed branch is implemented
and unit-tested, but a live profile proof (forced value + disabled Settings
toggle) is still owed; `docs/re/QUEUE.md` records that.

### Accessories (2026-12-06)

PS-33. The pane ships in `InputAccessoriesSettings.framework`; its English
strings name the actual controls and the blocked states:

- "ALLOW ACCESSORIES TO CONNECT", "Ask for new accessories", "Always allow",
  "Automatically allow when unlocked", "Ask for new input accessories".
- "CONNECTED ACCESSORIES", "Approved", "Not Approved", "Wired Accessories".
- "This setting is disabled because SEP is not available.", "… hardware is not
  supported.", "… no password is set.", "… booted from an external volume.",
  "… Base System.", "… Darwin OS.", "… Developer Mode.", "… Diagnostics Mode.",
  "… OS environment.", "… Setup Assistant.", "… SmartCard.", "… a boot-arg.",
  "… device tree.", "… global switch.", "… mobile asset."
- "This setting is managed by a configuration profile and cannot be changed."
  and "This setting is managed by your organization and cannot be changed."

The authorization state is not in a plist. It is the `HIDRMDeviceState`
property on each `IOHIDDevice` node in the IORegistry (`Allowed` is the pane's
"Approved"). `privacy::accessories()` reads
`ioreg -a -r -l -w 0 -c IOHIDDevice`, keeps entries with `HIDRMDeviceState`,
and collapses the multiple usage interfaces of one physical device
(`Product` + `VendorID` + `ProductID` + `LocationID`) into one row.
`privacy::Accessory` carries product, vendor/product/location ids, transport,
`built_in`, the raw state and `approved = state == "Allowed"`; `key()` is a
stable `accessory:<slug>`.

`ss2 get privacy` prints `accessories=<n>` and `accessory:<slug>=on|off`; Slint
shows a read-only Accessories group with the transport, raw state and built-in
flag in the hint.

Live host: four rows, all `Allowed` — Apple Internal Keyboard / Trackpad (SPI,
built-in), Headset (Audio), `als` and `wakehint` (SPU sensors). A non-built-in
accessory row needs external hardware attached.

Write path is blocked: the pane talks to `com.apple.private.accessory-access`
(`accessoryaccessd` at
`/System/Library/Frameworks/AccessoryAccess.framework/Versions/A/Resources/accessoryaccessd`,
LaunchDaemon `com.apple.accessoryaccessd`), whose XPC service is guarded by
`com.apple.private.accessory-access`. The Swift class
`InputAccessoriesSettings` is not Objective-C-exposed, and
`hidutil property --get HIDRM_PolicyEnabled` returns per-registry entries with
`(null)` values rather than the pane's master policy. Reading the kernel state
is implemented; approving or denying an accessory stays open until an entitled
helper or the XPC protocol is reversed.

## Crate

`privacy.rs` backups TCC before write, `INSERT OR REPLACE`s the access
row (with `csreq` from `codesign`/`csreq` and `auth_reason` 4 so Settings
lists Screen Recording / Full Disk Access), then `killall tccd`.
`ss2 set privacy add:camera /path/or.bundle`
and Slint `add:*` text fields share that path. Apple
`x-apple.systempreferences:?Privacy_*` and `ss2://privacy?service=&client=`
open the proto on the privacy page at launch and select the matching group
(see “URL routing and the decision event” below).

TCC `access.auth_value` classifies a decision, not a request:

| `auth_value` | Meaning | Crate |
| --- | --- | --- |
| `0` | recorded deny (user or system set) | `TccGrant::denied`, `privacy::denied` |
| `1` | undecided / preflight request | `TccGrant::undetermined`, `privacy::pending` |
| `2` | allow | `TccGrant::allowed` |
| `3` | limited (for example selected Photos) | `TccGrant::limited`, `privacy::limited` |

Only `1` is a pending request. The 2026-12-04 system database had 47 rows with
`auth_value = 0` and 35 with `2`, no `1` or `3`, so the old
`pending = !allowed` heuristic reported `pending=47`; the corrected counts are
`pending=0 denied=47 limited=0`. Granting a denied row in SS2 replaces bouncing
to System Settings; that is a decision flip, not an answer to a pending prompt.

#### URL routing and the decision event (PS-37, 2026-12-07)

Settings' `Privacy_*` deep links resolve to a **group**, not directly to a TCC
service. The appex publishes the tokens as strings and in
`TCCServiceList.plist` `revealElementKeyName`; several tokens (`Privacy_SystemServices`,
`Privacy_FilesAndFolders`, `Privacy_Automation`, `Privacy_Analytics`,
`Privacy_Advertising`, `Privacy_AppleIntelligenceReport`) have no single TCC
service even though they land on a row in this pane.

`privacy::route_url` resolves both URL forms to `PrivacyRoute { page, group,
service, client, anchor }`:

| Input | `group` | `service` |
| --- | --- | --- |
| `x-apple.systempreferences:…?Privacy_Camera` | Camera | `kTCCServiceCamera` |
| `…?Privacy_Automation` | Automation | `kTCCServiceAppleEvents` |
| `…?Privacy_SystemServices` | Location Services | none (sheet still open) |
| `…?Privacy_Analytics` | Analytics & Improvements | none (preference row) |
| `ss2://privacy?service=camera&client=com.foo.app` | Camera | `kTCCServiceCamera` + client |

Matching is case-insensitive and accepts `_`, `-` or no separator. Unknown
tokens return an error instead of silently opening Privacy. `ss2 route <url>`
prints the route, and Slint selects the group (or the named client's row) through
the same `field-index` that keyboard navigation uses. A unit test asserts every
`PERMISSION_GROUPS` title has a URL route. Routing happens on launch; delivery to
a running instance (AppleEvent/`open -a`) is not implemented.

Return-to-app is **tccd's** path, not Settings': the appex imports
`TCCAccessSetForBundle` / `TCCAccessSetForPath` / `TCCAccessResetFor*` and holds
`com.apple.private.tcc.manager.access.modify = kTCCServiceAll`. The same API from
an ad-hoc caller is refused: a disposable probe calling `TCCAccessSetForPath`
with `kTCCServiceCamera` returned `false` and wrote no row (2026-12-07), so the
crate still writes the database through `sudo -n`. `tccd` publishes
`com.apple.tcc.access.changed` (`-[TCCDServer publishAccessChangedEvent:…]`),
which Settings and the appex observe; a direct database write skips that method,
so `reload_tccd` now posts the same notify(3) name after the `killall`. A
synchronous `TCCAccessRequest` prompt reply remains inside `tccd`; no Settings
write can answer a prompt that is not in flight.

Slint groups grants under Settings’ `Localizable.loctable` titles (Camera,
Microphone, Full Disk Access, …) with the same summaries, then lists
LaunchServices app names — not `grant:kTCCService…:bundle`. `Add` still
opens the file picker into `privacy::apply_field`. Live 2026-09-03:
`add:camera /tmp/SS2PrivacyProbe.app` wrote user TCC
`kTCCServiceCamera|com.ss2.filepickerprobe|0|2`. Settings → Privacy &
Security → Camera listed only LaunchServices-visible apps (Cursor,
zoom.us) — the stub bundle did not appear. Row deleted after the probe.
Same `access` table; Settings’ list is tccd + LS filtered, not a raw TCC
dump.

## Security body (2026-09-04)

| Label | Token | Store |
| --- | --- | --- |
| Firewall | `firewall` `on`/`off` | `/usr/libexec/ApplicationFirewall/socketfilterfw --setglobalstate` (sudo) |
| FileVault | `filevault`, `filevault-state`, `filevault-authenticated-restart`, `filevault-deferred`, `filevault-deferred-user`, `filevault-encryption-progress`, `filevault-users`, `filevault-user:<name>` | `fdesetup status -verbose` + `supportsauthrestart` + root `fdesetup list` **GET** (enable is a privileged disk op) |
| Lockdown Mode | `lockdown-mode` `on`/`off`, `lockdown-enabled-in-account`, `lockdown-threat-notification-date`, `lockdown-exemptions`, `lockdown-exemptions-error` | `com.apple.LockdownMode` `Enabled` plus `LockdownModeManager.shared` (read) |
| Sensitive Content Warning | `sensitive-content` `on`/`off` (read) | Screen Time Communication Safety; row model from `CommunicationSafetySettingsUI` |

Host: Firewall **off**, FileVault **on**, Lockdown **off**. Do not leave
Firewall or Lockdown on.

### Lockdown Mode live state (2026-12-05)

`com.apple.LockdownMode Enabled` is the store, but Settings' row is backed by
`LockdownModeManager.shared` in the private `LockdownMode` framework. The
read-only `ss2-ldread` helper asks the manager, and `LockdownStatus` parses:

| Selector | This host | Meaning |
| --- | --- | --- |
| `enabled` | off | Live Lockdown Mode state; the crate now prefers it over the preference. |
| `enabledInAccount` | off | Account-level state the manager tracks separately. |
| `threatNotificationDate` | nil | Epoch seconds of a threat notification, when one exists. |
| `getExemptContactIdentifiersAndHandlesWithError:` | `lockdownModeDisabled` | Exempt contacts; the manager refuses while the mode is off. |

`ss2 get privacy` prints `lockdown-enabled-in-account`,
`lockdown-threat-notification-date`, `lockdown-exemptions` (count or
`unavailable`) and `lockdown-exemptions-error` (`disabled` when the mode is
off), and the Slint Lockdown row hints the same. The preference write still goes
through `com.apple.LockdownMode Enabled`; full activation/deactivation needs a
restart, and exempt-contact mutation is entitlement-gated
(`com.apple.private.lockdownmoded.contact-exemptions.read-write`), so neither is
claimed.

### Sensitive Content Warning row (2026-12-05)

The value is Screen Time **Communication Safety**, but the Privacy & Security
row's identity comes from the private `CommunicationSafetySettingsUI`
framework. `NudityDetectionPreferencesHelper` class methods answer:

| Selector | This host | Meaning |
| --- | --- | --- |
| `nudityDetectionFeatureEnabled` | on | Feature is available on this OS. |
| `nudityDetectionRowEnabled` | on | Settings renders the row; the row is hidden when either flag is off. |
| `nudityDetectionRowLabel` | `Sensitive Content Warning` | Exact Settings label. |
| `nudityDetectionOnOffLabel` | `Off` | Localized row state; Screen Time DB also reads off. |
| `nudityDetectionAvailableForBundleID:` | Messages on; Mail/Photos/FaceTime off | The sheet's per-app availability. |

The read-only `ss2-cssread` helper (`native/cssread.rs`) asks those selectors;
`privacy::SensitiveContentStatus` parses them and `ss2 get privacy` prints
`sensitive-content-visible`, `sensitive-content-state`,
`sensitive-content-label` and `sensitive-content-available`. Slint adds the
**Sensitive Content Warning** row in the Security group only when the model says
it is visible (unknown ⇒ shown), with the on/off state from the model. Live
values match the Screen Time read (`communication-safety=off`). The class
getters `classForNudityDetectionSettings` / `classForNudityDetectionAppDetection…`
crash an ad-hoc caller, so the helper does not call them; writes remain the
AMFI-restricted Screen Time path.


### FileVault pane chrome when On (2026-12-06)

Entered **FileVault, On** from Privacy & Security. Live AX:

| Control | AX | Notes |
| --- | --- | --- |
| Master | `AXCheckBox` id `FileVault_Toggle` value `1` | **Never press Off** on this host |
| Recovery Key | static “A recovery key has been set.” + **Show** button | View-only; do not exfiltrate key |
| Copy | “FileVault secures your data…” | Settings English |

Enable path remains `FileVault.FileVaultManager.enable(using:)` / `fdesetup enable`
when Off — not probed here (host already On; FV-off forbidden). Crate stays
GET-only for `filevault*` keys.

### FileVault state detail (2026-12-05)

`fdesetup status` is not a boolean. Its strings distinguish five states, and
the old `.contains("on")` check collapsed them:

| Status line | Public token | `on` |
| --- | --- | --- |
| `FileVault is On.` | `on` | on |
| `FileVault is On, but needs to be restarted to finish.` | `on-pending-restart` | on |
| `FileVault is Off.` | `off` | off |
| `FileVault is Off, but will be enabled after the next restart.` | `off-pending-enable` | off |
| `FileVault is Off, but needs to be restarted to finish.` | `off-pending-revert` | off |

`fdesetup status -verbose` also prints `Deferred enablement appears to be active
for user '<name>'.` and `Encryption in progress: Percent completed = …` (or
`Decryption in progress`). `FileVaultStatus::read()` parses all of it, adds
`fdesetup supportsauthrestart`, and `ss2 get privacy` now prints
`filevault-state`, `filevault-authenticated-restart`, `filevault-deferred`,
`filevault-deferred-user` and `filevault-encryption-progress`; Slint shows a
short state/authenticated-restart/progress hint under the FileVault row.

Live host evidence: `fdesetup status -verbose` prints `FileVault is On.`,
`supportsauthrestart` prints `true`, no deferred or progress line, so
`filevault=on filevault-state=on filevault-authenticated-restart=on
filevault-deferred=off filevault-deferred-user=none
filevault-encryption-progress=none`. `fdesetup list` (recovery users) requires
root and is **not** invoked by product code; with `sudo -n` it listed three
enabled users, which confirms the data exists but keeps the crate free of
privilege escalation for reads.

### FileVault users (2026-12-07)

`fdesetup list` is root-only and prints `name,uuid` for every FileVault-enabled
user. `privacy::filevault_users()` calls it through `privileged::output`
(`sudo -n`), so no shell or AppleScript is involved, and
`parse_filevault_users` ignores blank/malformed lines instead of inventing a
row. `ss2 get privacy` prints `filevault-users=<n>` and one
`filevault-user:<name>=<uuid>` per user; Slint shows the count with every
name and GUID. A declined passwordless sudo yields `None` (`unknown` in `ss2`),
not an empty list. Live host: three users (`alex`, `admin`, `8amps`).
Recovery-key/recovery-user mutation remains a separate privileged operation.


## Still open

- tccd UI dialogs still belong to Apple until a LaunchServices handler
  steals `x-apple.systempreferences:`. Forward those URLs into SS2.
- System TCC writes use `sudo -n /usr/bin/sqlite3` (no AppleScript).
- Live grant/unblock verify is backup-first and not flipped unattended
  against this host's imagent rows.

## Reset vs remove (2026-11-30)

`privacy.rs` now distinguishes the two destructive-looking operations Settings
keeps separate:

| Operation | Rust | Store effect | Public keys |
| --- | --- | --- | --- |
| Deny | `set_grant(service, client, false)` | `auth_value=0`, `auth_reason=3` | `grant:<service>:<client>` = `off` |
| Ask next time | `reset_client` | `UPDATE access SET auth_value=0, auth_reason=3` (row kept) | `reset:<service>:<client>`, or `grant:…` = `ask` |
| Remove | `remove_client` | `DELETE FROM access …` (row gone) | `remove:<service>:<client>`, or `grant:…` = `remove` |

Both paths back up the database first and reload `tccd`; system services use the
privileged `sqlite3` path. Slint renders each client as an `on / off / ask /
remove` menu so the demo exercises all four operations. This is a demo mapping,
not Settings' detail-sheet parity; the per-app sheet remains a Slint gap.

## Golden Gate current-build evidence (2026-11-30)

Host: macOS 27.2.1 (26B131). Code identity:
`/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex`
(universal x86_64 + arm64e + arm64e.x1; thin arm64e slice imported).

GhidraVibe chain used: `vibe_health` → `import_file` (load_program) →
`search_strings` / `list_functions` → `decompile_function`. This is static
symbol/string evidence; it does not prove runtime behavior.

### Live AX inventory (2026-12-03)

The native `AXUIElement` inventory captured 30 of 40 candidate nested
destinations on macOS 27.2.1 (26B131). It pressed navigation rows only; no
permission switch, approval, Add, Remove, or security setting was activated.
The saved snapshots redact account/application names and grant-state values. The manifest records
six unresolved rows and three destinations still pending.

The live base pane includes **Device Control and Data Access**, absent from the
previous static category list. **Resolved (2026-12-09): it is the renamed
Accessibility category, not a new row.** `Localizable.loctable` maps the key
`ACCESSIBILITY` to `Device Control and Data Access`; `ACCESSIBILITY_EMPTY_APP_LIST`
still says "Applications that have requested access to control your computer
will appear here"; `TCCServiceList.plist` carries the matching
`{serviceClass: TCCServiceAccessibility}` entry **without** a `serviceName`
(the class supplies `ACCESSIBILITY`, which also explains the
`missing 'serviceName' key` log). The AX navigator stays
`Device Control and Data Access_Navigator`, the URL token stays
`Privacy_Accessibility`, and the appex class stays
`SecurityPrivacyExtension.TCCServiceAccessibility` (`TCCServiceAccessibility.swift`,
`isAppPathManaged(appPath:managedBundleIDs:)`). Its services are
`kTCCServiceAccessibility` + `kTCCServicePostEvent`; no App Data symbol is
referenced from that source file. `Allow applications from` is a popup control
rather than a nested destination. Rows not exposed by the AX tree in this
capture remain unknown; absence from this host snapshot is not proof that the
system has no such control.

The same `PrivacyServicesProvider.swift` list adds
`SystemPolicyAppDataDetailed` and `FileProviderDomain` beside the five folder
services, matching `FILE_ACCESS_COMBINED_SUMMARY` ("files, folders, and other
app data"). The crate therefore files `kTCCServiceSystemPolicyAppData` under
Files & Folders with an "App Data" scope; `FileProviderDomain` stays a lead
until a live Files & Folders capture proves its row.

Static catalog follow-up found a separate `Device Connections` resource label
and pairing copy in the same extension. The binary includes a `DevicesView.swift`
source path and says paired devices can access settings and data over USB or
Wi-Fi. This is a lead for device-pairing UI only; no evidence ties it to the
renamed Accessibility category.

### Privacy UI model

| Finding | Value |
| --- | --- |
| Source paths | `SecurityPref/Extension/Privacy/TCCService.swift`, `TCCServiceBase.swift`, `TCCServiceEntry.swift`, `TCCServiceView.swift` |
| Loader | `loadVisibleTCCServices()`, `loadTCCServices(completion:)`, `TCCServiceList not found!` |
| Descriptor init | `init(tccService:locNameKey:withAuthRecord:applyAccessMap:itemAtPath:detailsButtonTitle:hasPicker:hideControl:controlType:detailsButtonAlwaysEnabled:)` |
| TCC keys seen | Calendar, Photos, ScreenCapture, AppleEvents, Accessibility, Microphone, Camera, SystemPolicyAllFiles, Automation, DeveloperTools, SystemPolicyDocumentsFolder |
| Developer Tools views | `ProcessorTraceView`, `RDMAOverThunderboltView` |
| Privacy TCC rows | `SecurityPrivacyExtension.TCCService<Name>` types |

The descriptor's `hasPicker`, `hideControl`, `controlType` and
`detailsButtonAlwaysEnabled` are per-category UI semantics. A generic TCC
allow/deny row cannot reproduce them.

### Proto deep-link subpage routing (2027-01-01)

The Slint client resolves route anchors through the crate's `group_anchor()` /
`nested_page_id()` helpers. The same `PRIVACY_SUBVIEWS` registry creates
nested-page shells and hub rows and resolves the route to a registered page.
`location-system-services` aliases to Location Services; `sensitive-content`
aliases to Security. This is source-level mapping only; no live Settings
navigation or page-content acceptance was run.

### Security body symbols

| Area | Current-build symbols |
| --- | --- |
| FileVault | `FileVault.FileVaultManager.enable(using:)`, `.disable(using:)`, `.status`, `.recoveryKey(mechanism:)`, `.createRecoveryKey`, `.deleteRecoveryKey`, `.emptyPasswordUsers`; `FileVault.RecoveryKey.Mechanism` = personal / institutional / mobileDeviceManagement |
| Lockdown Mode | `LockdownMode.LockdownModeManager.shared`, `.enabled`, `.setEnabled(_:options:completion:)`, `.threatNotificationDate`; `LockdownModeFeatureFlags.contactExemptions` |
| Sensitive Content | `CommunicationSafetySettingsUI.NudityDetectionRootModel.shared`, `NudityDetectionAppsRootView`, `CommunicationTrust.BlockList` |
| Restriction UI | `Settings.SettingsRestrictionView` |

### Golden Gate category inventory (appex resources, 2026-11-30)

`TCCServiceList.plist` is the authoritative visible-category list Settings
builds from. Golden Gate ships **28 entries**, not the 24 generic TCC groups in
`privacy.rs`. `SectionServiceList.plist` puts Location Services in its own
section and the remaining subtitled rows in a second section: Photos, Files &
Folders, Contacts, Media, Passkeys, Calendars, Full Disk Access, Reminders, Home.

| # | Settings row | TCC service | UI class / descriptor flags | Crate gap |
| --- | --- | --- | --- | --- |
| 1 | Location Services | `kTCCServiceLocation` + Liverpool | `PrivacyLocationService` | System Services, Significant Locations, history, location daemon |
| 2 | Contacts | `kTCCServiceAddressBook` | loctable row | limited-selection editor |
| 3 | Calendars | `kTCCServiceCalendar` | `PrivacyCalendarService` | full/write-only scopes |
| 4 | Reminders | `kTCCServiceReminders` | loctable row | scopes and reset |
| 5 | Photos | `kTCCServicePhotos` + `PhotosAdd` | `PrivacyPhotosService` | Full / Limited / Add Only picker and selection editing |
| 6 | Bluetooth | `kTCCServiceBluetoothAlways` | `requiresAdmin`, `supportsAddDeleteAction` | admin authorization and add/delete |
| 7 | Local Network | `kTCCServiceLocalNetwork` | `PrivacyLocalNetworkService` | owning daemon and effective network state |
| 8 | Microphone | `kTCCServiceMicrophone` | `TCCServiceMicrophone` | generic row only |
| 9 | Camera | `kTCCServiceCamera` | `TCCServiceCamera` | generic row only |
| 10 | Motion & Fitness | `kTCCServiceMotion` | loctable row | generic row only |
| 11 | Home | `kTCCServiceWillow` | `com.apple.Home.PrivacySettingsExtension`, `requiresAdmin` | extension handoff |
| 12 | Speech Recognition | `kTCCServiceSpeechRecognition` | loctable row | generic row only |
| 13 | Media & Apple Music | `kTCCServiceMediaLibrary` | `requiresAdmin`, add/delete | admin authorization |
| 14 | Files & Folders | combined folder services + `SystemPolicyAppData` | `TCCServiceSystemPolicyAllFiles` class entry | per-folder scopes and combined UI |
| 15 | Full Disk Access | `kTCCServiceSystemPolicyAllFiles` | `requiresAdmin`, add/delete | authenticated add/remove and relaunch |
| 16 | Focus | `kTCCServiceFocusStatus` | loctable row | generic row only |
| 17 | Device Control and Data Access | `kTCCServiceAccessibility` + `PostEvent` | `TCCServiceAccessibility` | trust prompt and event scopes |
| 18 | Input Monitoring | `kTCCServiceListenEvent` | `requiresAdmin`, add/delete | restart/relaunch behavior |
| 19 | Remote Desktop | `kTCCServiceRemoteDesktop` | `requiresAdmin` | real remote access proof |
| 20 | Screen & System Audio Recording | `kTCCServiceScreenCapture` + `AudioCapture` | `PrivacyRecordingService` | screen vs audio-only and relaunch |
| 21 | Passkeys Access for Web Browsers | `kTCCServiceWebBrowserPublicKeyCredential` | loctable row | generic row only |
| 22 | Automation | `kTCCServiceAppleEvents` | `TCCServiceAutomation` | sender→target pairs implemented (PS-22): pair + `indirect_object_code_identity`; pane-following toggle proven |
| 23 | App Management | `kTCCServiceSystemPolicyAppBundles` | `requiresAdmin`, add/delete | admin authorization |
| 24 | Developer Tools | `kTCCServiceDeveloperTool` | `TCCServiceDeveloperTools` | Processor Trace / RDMA subviews |
| 25 | Paste from Other Apps | `kTCCServicePasteboard` | `PrivacyPasteboardService` | multi-state choices, not a bool |
| 26 | Analytics & Improvements | none (not TCC) | `PrivacyAnalyticsService` | **no crate implementation** |
| 27 | Apple Advertising | none (not TCC) | `PrivacyAdvertisingService` | **no crate implementation** |
| 28 | Location Access Report | none (not TCC) | `LocationAccessReportService` | **no crate implementation** |

Security body rows that Golden Gate labels in `Localizable.loctable`:
**Allow applications from** (App Store & Known Developers / App Store /
Anywhere), **FileVault**, **Lockdown Mode**, **Sensitive Content Warning**,
**Accessories / Allow accessories to connect / Ask for New Accessories**,
**Background Security Improvements**, **System Extensions**, **Profiles /
Show Profiles…**, **Apple Intelligence Report**, **Advanced…**, and
**Privacy Indicators**. The crate covers Gatekeeper status, global Firewall
state, FileVault status (GET), the Lockdown preference, and Background Security
Improvements.

### Advanced… sheet (PS-35)

The **Advanced…** button opens a sheet with three controls in Golden Gate
27.2.1. Only the first has a plain preference store; the other two are
authorization- and Secure Token-gated.

| Control | Swift source | Store | Crate |
| --- | --- | --- | --- |
| Log out automatically after inactivity | `Security/Sections/Advanced/AutoLogOut.swift` | `com.apple.autologout` `AutoLogOutDelay` (seconds; `0` = never) | `privacy::auto_logout_seconds` / `auto_logout` (read); `apply_field("auto-logout")` returns `Unsupported` |
| Require an administrator password to access system-wide settings | `PreferencesLock.swift` | `authorizationdb` rights `system.preferences` + 7 pane rights; `class=user`, `authenticate-user=true`, `group=admin` | `privacy::preferences_lock` (read); `apply_field("preferences-lock")` returns `Unsupported` |
| Secure Token / password requirements | `SecureToken.swift` | `sysadminctl -secureTokenStatus <user>` logs `Secure token is ENABLED/DISABLED` (stderr); `kADMSecureToken*Keys` and `setSecureTokenAuthorizationEnabled:` remain the write path | `privacy::secure_token(user)` / `current_secure_token()` (read); `ss2 get privacy secure-token[-user]`; writes need the entitled ADM helper |

`sysadminctl` writes its answer to **stderr**, so `privacy::secure_token` runs
the tool itself instead of the shared stdout-only `output()` helper and parses
both streams. `secure_token` takes the user name, so the crate asks
`current_user_name()` at runtime; nothing about this host is baked in. A
successful parse yields `Some(true)`/`Some(false)`; any other text is `None`
and `ss2` prints `unknown`. On this host the effective user is ENABLED, while
`root` reports DISABLED — the pane is about the current user, not root.

`loginwindow`'s `-[ScreenSaverDaemon _readAutoLogoutPrefs:]` dereferences
`com.apple.autologout.AutoLogOutDelay`, treats `0` as off and ignores values
below 150 seconds (`_prefSecondsTilAutoLogOut < 150, ignoring`). The crate mirrors
that rule: the setting is on only when the stored value is `>= 150`. On this host
the domain is absent in the user, current-host and `/Library/Preferences` scopes,
so `auto-logout=off auto-logout-seconds=0`.

**Preferences lock store (confirmed).** `security -q authorizationdb read
system.preferences` returns a `class=user` rule with `authenticate-user=true`,
`group=admin` and `shared=true`. CIS/STIG 2.6.8 checks eight rights:
`system.preferences`, `.energysaver`, `.network`, `.printing`, `.sharing`,
`.softwareupdate`, `.startupdisk` and `.timemachine`. The crate reads all eight
without `sudo` and reports `requires_password` only when every readable rule is
`class=user` with `authenticate-user=true`. `shared=false` means that pane asks
for a password separately instead of one unlock covering the whole group; on this
host `system.preferences.startupdisk` is the one right with `shared=false`, so
`preferences-lock=on preferences-lock-shared=off preferences-lock-rights=8`.
Turning the setting off writes `class=allow` to those rights; that write needs an
administrator password and is not implemented.

AX ids recovered from the appex: `AutoLogout_Toggle`, `advancedButton`,
`_showAdvancedSheet`, `AdvancedSheet`. The sheet has not been captured live yet:
the login session remained locked (`CGSSessionScreenIsLocked = 1`) during this
pass, so Settings reported no windows.

### Security store leads (static, Golden Gate)

Thin arm64e slice of `SecurityPrivacyExtension`; imported classes/selectors and
linked frameworks. These identify the next runtime target — they do not prove a
write path.

| Area | Framework / symbols | Store lead |
| --- | --- | --- |
| Analytics & Improvements | `CoreAnalytics.framework`; `_shareMacAnalytics`, `_iCloudAnalyticsEnabled`, `_isShareMacAnalyticsManaged`, `updateICloudAnalytics()`, `setSiriDataSharingOptInStatus:propagateToHomeAccessories:source:reason:completion:`; `com.apple.SubmitDiagInfo`, `CRSetIsAutoSubmitEnabled:` | `com.apple.SubmitDiagInfo` + CoreAnalytics; iCloud analytics is a separate account-scoped state |
| Apple Advertising | `LimitAdTracking.framework`; `_OBJC_CLASS_$_ADTrackingTransparency`, `ADUserTransparencySheet`; `_personalizedAds`, `setPersonalizedAds:`, `PersonalizedAdsPreferenceDidChange`, `shouldShowPersonalizedAdsToggle`, `personalizedAdsAvailable`, `personalizedAdsSwitchEnabled`, `personalizedAdsSwitchDisabledReason`, `latestVersionForPersonalizedAdsConsent`, `acknowledgedVersionForPersonalizedAds` | `ADTrackingTransparency` is the current API; the toggle is conditional on the model, so the plist value alone is not the whole row |
| Sensitive Content Warning | `CommunicationSafetySettingsUI.framework`, `CommunicationTrust.framework`; `PrivacyNudityDetectionService`, `_OBJC_CLASS_$_NudityDetectionPreferencesHelper`, `nudityDetectionFeatureEnabled`, `nudityDetectionRowEnabled` | Communication Safety settings model, not TCC |
| Accessories | `InputAccessoriesSettings.framework`; `inputAccessories`, `updateAccessoryViewForExtensionIdentifier:sceneName:with:` | Accessory connection policy lives outside TCC |
| System Extensions | `SystemExtensions.framework`; `OSSystemExtensionClient`, `OSSystemExtensionPolicyItem`, `SystemExtensionsManager`, `_pendingSystemExtensions` | systemextensionsd approval queue |
| Background Security Improvements | hosted `SecurityImprovementsExtension.appex` (`com.apple.SecurityImprovements-Settings.extension`); `BackgroundSecurityImprovements`, `_securityImprovementsItem` | `SplatEnabled` in the Software Update system domain (confirmed below) |
| Location Access Report | `LocationAccessStore.framework`, `CoreLocation`; `CLLocationAccessRecorder`, `_locationAccessRecorder`, `exportLocationAccessActivity:`, `getLocationAccessRecordingIntervalState`, `setLocationAccessRecordAsActiveForDays:completionHandler:`, `LocationAccessReportEnabledChanged` | `LocationAccessStore` + `CLLocationAccessRecorder` |
| FileVault key store | `SFFileVaultRecoveryKeyStore`, `SFFileVaultRecoveryKeySaveRequest`, `_fileVaultRecoveryKeyStore` | SecurityInterface key store in addition to `fdesetup` |
| Gatekeeper | `SecAssessmentControl`, `com.apple.security.assessment.UIRecordRejectDidChangeNotification` | assessment UI record; unblock is not just quarantine removal |
| Privacy Indicators | `PrivacyIndicator`, `PrivacyIndicatorToggle` | `SLSGet/SetSuppressPrivacyIndicatorOnExternalDisplays` over `NSGlobalDomain` `SuppressPrivacyIndicatorOnExternalDisplays` (confirmed below) |

### Apple Advertising visibility (2026-12-05)

The store is only half the row. Settings asks `ADTrackingTransparency` in the
private `LimitAdTracking` framework, and that model decides whether the
Personalized Ads switch is rendered:

| Selector | This host | Meaning |
| --- | --- | --- |
| `personalizedAds` | off | Mirrors `com.apple.AdLib allowApplePersonalizedAdvertising`; a direct plist write is observed immediately by the model. |
| `shouldShowPersonalizedAdsToggle` | **off** | Settings shows only the footer and no switch while this is off. |
| `personalizedAdsAvailable` / `personalizedAdsSwitchEnabled` | on / on | The feature and switch are otherwise available. |
| `personalizedAdsSwitchDisabledReason` | 0 | No management/screen-time restriction. |
| `latestVersionForPersonalizedAdsConsent` / `acknowledgedVersionForPersonalizedAds` | 1 / 0 | Consent has not been acknowledged, which is why the toggle is hidden. |

The crate builds a read-only `ss2-adread` helper (`native/adread.rs`) that asks
the model for those five values; `privacy::AdvertisingStatus` parses it, and
`ss2 get privacy` prints `advertising-personalized`, `advertising-toggle-visible`,
`advertising-available`, `advertising-switch-enabled`,
`advertising-disabled-reason`, plus consent model fields
`advertising-consent-ack`, `advertising-consent-latest`, `advertising-onboarding`.
Slint shows the **Personalized Ads** row only when
`advertising-toggle-visible` is on (unknown ⇒ shown), matching Settings.

**Consent / visibility (2026-12-05):** when
`acknowledgedVersionForPersonalizedAds` < `latestVersionForPersonalizedAdsConsent`,
`shouldPresentPersonalizedAdsOnboarding=1` and `shouldShowPersonalizedAdsToggle=0`.
Settings sheet dismiss calls `setAcknowledgedVersionForPersonalizedAds:`. Crate
action `advertising-acknowledge-consent run` → `ss2-adread acknowledge` does the
same. After ack on this host: visible=on, onboarding=off, ack=1=latest.
Crate store write → framework read is proven: `advertising-personalized on`
makes `personalizedAds` on, and the baseline was restored to off. Calling
`setPersonalizedAds:` from an ad-hoc process did **not** commit the value, so the
service write path remains open rather than being claimed.

The flake installs both `ss2-adread` and the previously missing `ss2-locread`
through `ss2-helpers` and points the `system-settings` wrapper at them
(`SS2_ADREAD_HELPER`, `SS2_LOCREAD_HELPER`). Both readers resolve the helper
with `sidecar_helper` (runtime env → `build.rs` copy → sibling binary), so a
crate2nix build that skips `build.rs` still compiles. `ss2 catalog privacy`
marks the four visibility values GET; only `advertising-personalized` is
settable.

### Gatekeeper "Allow applications from" (PS-30, Golden Gate 27.2.1)

Live AX on the Privacy & Security pane shows one `AXPopUpButton` labelled
**Allow applications from** with three menu items:

| Picker value | Settings English | SPI state (`SecAssessmentControl`) |
| --- | --- | --- |
| `0` | App Store | `ui-status` on, `ui-get-devid` off, `ui-get-notarized` off |
| `1` | App Store and notarized applications (not offered by this picker) | status on, devid off, notarized on |
| `2` | App Store & Known Developers | status on, devid on |
| `3` | Anywhere | `ui-status` off |

`+[SecurityHelper currentlyAllowedAppSource]` (appex `0x100012470`) reads
`ui-status`, `ui-get-devid` and `ui-get-notarized` with
`SecAssessmentControl(CFStringRef key, CFTypeRef *value, CFErrorRef *error)` and
returns the enum above; `AllowedAppSources.text` (`0x100079a14`) supplies the
localized labels. On this host all three reads are true, so the source is
`app-store-and-known-developers`, matching the live popup.

The read side is implemented without entitlements:

```
$ target/debug/build/system-settings-core-*/out/ss2-gkread
assessments=on
developer-id=on
notarized=on
source=app-store-and-known-developers

$ ss2 get privacy | grep gatekeeper
gatekeeper=App Store & Known Developers
gatekeeper-source=app-store-and-known-developers
gatekeeper-assessments=on
gatekeeper-developer-id=on
gatekeeper-notarized=on
```

`privacy::gatekeeper_source` prefers the helper and falls back to
`spctl --status --verbose` (which cannot distinguish `0` from `1`). The Slint
cycle offers only the three picker values above.

**Write blocker (recorded, not a bug).** Every setter is authorization-gated on
Golden Gate:

- `SecAssessmentControl("ui-disable-devid"/"ui-enable-devid", …)` returns
  `NSOSStatusErrorDomain -25293` (`errKCAuthFailed`) even when run as root.
- `-[SPExecutionPolicy setGatekeeperPolicy:error:]` (SystemPolicy.framework)
  returns `SPErrorDomain Code=4` for every policy value and leaves the current
  policy unchanged.
- `spctl --global-disable` prints “Globally disabling the assessment system
  needs to be confirmed in System Settings.” (message on **stdout**, status on
  **stderr**) and exits 1, with or without `sudo`.
- Unprivileged `spctl --global-enable` answers `Operation not permitted`; even
  as root it only covers the assessment half, not Developer ID/notarized.
- The appex path is `+[SecurityHelper setCurrentlyAllowedAppSource:inWindow:completionHandler:]`
  plus `com.apple.Gatekeeper.anywhereChoiceSheet` and an `SFAuthorization` /
  `LAUIAuthenticationSheetController` prompt, so a non-interactive product
  write would have to reproduce the Settings confirmation UI.

The crate therefore keeps reads live and returns
`unsupported: Gatekeeper changes must be confirmed in System Settings` for
writes. A request that already matches the live `ss2-gkread` source is a
verified no-op; otherwise `app-store-and-known-developers` runs
`--global-enable` and re-reads the SPI before reporting success. Do not claim a
write round-trip.

### Confirmed on-disk stores (Golden Gate 27.2.1)

Read directly on this host after the appex symbol pass. These are store
locations, not yet two-way Settings proofs.

| Category | Store | Key / value | Crate |
| --- | --- | --- | --- |
| Analytics & Improvements | `/Library/Application Support/CrashReporter/DiagnosticMessagesHistory.plist`; `com.apple.assistant.support`; `com.apple.Accessibility`; `CrashReporterSupport.framework` read API | `AutoSubmit` (Share Mac Analytics), `ThirdPartyDataSubmit` (Share with App Developers); `Siri Data Sharing Opt-In Status` (`1` on, `2` off); `AXSAudioDonationSiriImprovementEnabled` (`1`/`0`); `CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled`, `CRAutoSubmitPreferenceIsLocked` | `privacy::share_mac_analytics` / `set_share_mac_analytics`, `share_with_app_developers` / `set_share_with_app_developers`, `share_siri_analytics` / `set_share_siri_analytics`, `improve_assistive_voice` / `set_improve_assistive_voice`; `privacy::DiagnosticsStatus` (`ss2-crread`) |
| Apple Advertising | `com.apple.AdLib` | `allowApplePersonalizedAdvertising` boolean (also `allowIdentifierForAdvertising`, `personalizedAdsMigrated`); `ADTrackingTransparency` adds `shouldShowPersonalizedAdsToggle` and the switch/reason flags | `privacy::personalized_ads` / `set_personalized_ads`; `privacy::AdvertisingStatus` (`ss2-adread`) |
| Location Services | `/var/db/locationd/clients.plist` + ByHost `com.apple.locationd.<UUID>.plist` | per-client `Authorized` tri-state, `LocationServicesEnabled` master | `location::*`; verified two-way in Settings |
| Location Access Report | `com.apple.locationaccessstored` | `LocationAccessRecordsAge` integer, `LastRecordingTime` string | `privacy::location_access_days` / `set_location_access_days` via `ss2-locaccess` (`off`/`7-days`) |

**2026-12-06 live root:** Privacy & Security row list includes Analytics /
Advertising / Apple Intelligence Report / FileVault / … but **no**
`Location Access Report` while `LocationAccessRecordsAge=0`. Writing Age=`7`
via `defaults` alone does **not** surface the row (needs
`setLocationAccessRecordAsActiveForDays:`). Change-duration UI
(`LOCATION_ACCESS_REPORT_CHANGE_*` +
`LocationAccessReportModel._presentChangeDurationReportAlert`) applies once
the report is on.

**2026-12-06 SET path:** entitled Rust helper `ss2-locaccess` calls
`CLLocationAccessRecorder.setLocationAccessRecordAsActiveForDays:completionHandler:`
(`com.apple.private.locationaccessstore.administer` + mach
`com.apple.locationaccessstored.registration`). Public tokens `off` / `7-days`.
Crate / ss2 / Slint cycle wired. Live: GET Age=`0`→`off`. Helper with
administer ent → SIGKILL **137**; empty ad-hoc `status`=`interval=0` but SET
times out. Do not claim SET until AMFI allows.

**2026-12-06 Frida crash log:** in-appex `ObjC.Block` /
`setLocationAccessRecordAsActiveForDays:` killed
`SecurityPrivacyExtension` — Settings-style error
`Extension process \`Privacy & Security(69188)\` exited.` (also **3930**).
Logged under `artifacts/re-errors.log`. Relaunch before further probes.
| Apple Intelligence Report | `com.apple.AppleIntelligenceReport` | `reportDuration` integer seconds: `0` off, `900` 15 minutes, `604800` 7 days; `lastChanged` timestamp string | `privacy::apple_intelligence_report` / `set_apple_intelligence_report` (`off` / `15-minutes` / `7-days`) |
| Advanced pane password | `authorizationdb` (`/var/db/auth.db`) | `system.preferences` + 7 pane rights: `class`, `authenticate-user`, `shared`, `group` | `privacy::preferences_lock` (read); write is admin-gated |
| Auto-logout | `com.apple.autologout` | `AutoLogOutDelay` seconds; `0` never, `< 150` ignored by `loginwindow` | `privacy::auto_logout` (read) |
| Gatekeeper source | `Security.framework` `SecAssessmentControl` (`ui-status`, `ui-get-devid`, `ui-get-notarized`) | Settings' `+[SecurityHelper currentlyAllowedAppSource]` maps those three booleans to the picker; `spctl --status --verbose` is only a fallback | `privacy::GatekeeperStatus` (`ss2-gkread`), `gatekeeper-source`; writes are authorization-gated (see below) |
| iCloud Analytics | account-scoped (`_iCloudAnalyticsEnabled`, `currentUserAltDSID`, `akaController`) | no local plist found; needs AuthKit/CoreAnalytics runtime trace | — |
| Sensitive Content Warning | `com.apple.messages.commsafety` (user) | domain exists on this host; key set not yet proven | — |
| Background Security Improvements | `/Library/Preferences/com.apple.SoftwareUpdate.plist` | `SplatEnabled` boolean (absent = Apple default, enabled); system domain, root-owned | `security_improvements::enabled` / `set_enabled`; verified two-way in Settings |
| Privacy Indicators | `NSGlobalDomain` (`~/Library/Preferences/.GlobalPreferences.plist`) via SkyLight | `SuppressPrivacyIndicatorOnExternalDisplays` boolean; **true = suppression on = Settings switch off**. The SPI is the live writer; WindowServer flushes the plist | `privacy_indicator::enabled` / `set_enabled` (`on` = show indicators); crate ↔ SPI two-way verified, Settings row hardware-gated |

`SecurityPrivacyExtension` has no on-disk binary for linked private frameworks
(`LimitAdTracking`, `CommunicationSafetySettingsUI`, `InputAccessoriesSettings`,
`LocationAccessStore`, `CoreAnalytics`): they resolve from the dyld shared
cache, so symbols come from the appex import list and GhidraVibe dyld import.

### Golden Gate follow-up stores (2026-11-30, second pass)

| Row | Live source | Finding |
| --- | --- | --- |
| Sensitive Content Warning | `CommunicationSafetySettingsUI.framework` loctable + `NudityDetectionRootModel.shared`, `nudityDetectionRowEnabled`, `nudityDetectionOnOffLabel` | Not TCC. Localizable text says “enabled by Communication Safety in Screen Time settings.” App/service scopes: Messages, Mail, Photos, FaceTime. The crate reads `screen_time.communication_safety_*`; writes hit the same AMFI-restricted Screen Time entitlement as App & Website Activity. |
| Background Security Improvements | `SecurityImprovementsExtension.appex`; `SUOSUSplatController` (`autoUpdateEnabled`, `setAutoUpdate:completion:`, `autoUpdateManaged`) from `OSUpdate.framework` | Confirmed store: `/Library/Preferences/com.apple.SoftwareUpdate.plist` key `SplatEnabled`. Enabling writes it without auth; disabling prompts for an administrator password. Install/remove remains a `SUUpdateService` flow with restart. |
| Privacy Indicators | `SLSAllowPrivacyIndicatorSuppression`, `SLSGetSuppressPrivacyIndicatorOnExternalDisplays`, `SLSSetSuppressPrivacyIndicatorOnExternalDisplays` | SkyLight/WindowServer control for external-display privacy indicators. The persisted key is `SuppressPrivacyIndicatorOnExternalDisplays` in `NSGlobalDomain`; the first pass missed it because the plist was only flushed after a later `cfprefsd` write. Proven below. |
| Accessories | `InputAccessoriesSettings.shared`, `status`, `content`, `available`, `updateAccessoryViewForExtensionIdentifier:sceneName:with:` | Framework-backed connection policy; no on-disk store found. |
| Apple Intelligence Report | `AppleIntelligenceReporting.framework`; `com.apple.AppleIntelligenceReport` | The pane's "Report Duration" popup is a local preference: `reportDuration` seconds in `com.apple.AppleIntelligenceReport` (`0` off, `900` 15 minutes, `604800` 7 days). "Export Activity" remains a report/handoff surface. Proven below. |
| System Extensions | `SystemExtensions.framework` `OSSystemExtensionClient`, `OSSystemExtensionPolicyItem`, `SystemExtensionsManager`, `_pendingSystemExtensions` | Approval queue lives with `systemextensionsd`; cross-link Login Items & Extensions. |

These are store leads, not writes. None is claimed accepted.

### System Extensions inventory (2026-12-04)

`/Library/SystemExtensions/db.plist` is world-readable (`0644 root:wheel`) and is
the whole read side of PS-34. Each entry carries `identifier`, `teamID`,
`bundleVersion` (`CFBundleShortVersionString`), `categories`, `originPath`,
`container`, `references` and a `state`. `systemextensionsctl list` prints the
same rows.

The state vocabulary comes from `SystemExtensions.framework`'s
`Helpers/sysextd` strings, not guesswork:

| State | Meaning |
| --- | --- |
| `activated_enabled` | approved and enabled (the only state `enabled` is true for) |
| `activated_disabled` | approved but switched off in Login Items & Extensions |
| `activated_enabling` | approval in progress |
| `activated_waiting_for_user` | **pending approval** |
| `activated_waiting_to_upgrade` | update staged, applies without a restart |
| `activated_waiting_to_upgrade_on_reboot` | update applies after restart |
| `terminated_waiting_to_uninstall_on_reboot` | removal completes after restart |

Crate surface:

- `privacy::system_extensions() -> SystemExtensionsStatus` where
  `SystemExtensionsStatus { extensions, developer_mode, reboot_required,
  policies }` and `SystemExtension { identifier, name, team_id, version, state,
  enabled, categories, path }`.
- `enabled` is true only for `state == "activated_enabled"`.
- `pending_approval()` is `state == "activated_waiting_for_user"`;
  `restart_required()` is a state ending in `_on_reboot`.
- Top-level `developerMode` and `rebootRequired` are read from the db. Absence
  is `false`, not "unknown": the live db omits `rebootRequired` when no reboot
  is pending, and Settings only shows a restart notice when it is true.
- `SystemExtensionsStatus::pending()` counts pending rows;
  `restart_required()` ORs the db flag with any per-extension `_on_reboot` state.
- `name` comes from the staged bundle's `CFBundleDisplayName` (falling back to
  `CFBundleName`, then the identifier tail); it matches the `name` column of
  `systemextensionsctl list`.
- `PrivacyStatus::system_extensions` is populated by `privacy::get()`.
- `ss2 get privacy system-extensions` prints the count, plus
  `system-extensions-pending`, `system-extensions-developer-mode`,
  `system-extensions-reboot-required` and `system-extensions-policies`.
  `ss2 get privacy system-extension:<identifier>` prints
  `on|off name=… state=… team=… pending=… restart=…`.
- Slint adds a read-only **System Software** group with one row per extension
  (state plus pending/restart hints), a pending-approval count row, and
  restart/developer-mode rows only when true.
- `privacy::apply_field("system-extensions", …)` returns `Unsupported`:
  approval is a Login Items & Extensions action, not a crate write.

Runtime parity on this host (Golden Gate 27.2.1, one network extension):

```
systemextensionsctl list
* * PXPZ95SK77 com.paloaltonetworks.GlobalProtect.client.extension (6.2.5-788/1)
  GlobalProtectExtension [activated enabled]

ss2 get privacy system-extension:com.paloaltonetworks.GlobalProtect.client.extension
…=on name=GlobalProtectExtension state=activated_enabled team=PXPZ95SK77 pending=off restart=off

ss2 get privacy
system-extensions=1
system-extensions-pending=0
system-extensions-developer-mode=off
system-extensions-reboot-required=off
system-extensions-policies=0
```

Golden Gate's **Privacy & Security** pane has no System Extensions row on this
build; end users approve extensions in **General → Login Items & Extensions**
(the pane the `systemextensionsctl` header also points at). That is why PS-34 is
a read/inventory surface here and the interactive approval UI belongs to the
Login Items & Extensions section.

### Diagnostics read API parity (2026-12-05)

The plist is the store, but Settings and the daemon read through
`CrashReporterSupport.framework`. A read-only `ss2-crread` helper calls the
exported functions:

| Symbol | Host | Meaning |
| --- | --- | --- |
| `CRIsAutoSubmitEnabled` | on | Authoritative Share Mac Analytics value. |
| `CRIsThirdPartyApplicationDataSubmissionEnabled` | on | Authoritative Share with App Developers value. |
| `CRAutoSubmitPreferenceIsLocked` | off | A profile/MDM locks the AutoSubmit choice. |
| `CRSetIsAutoSubmitEnabled` | **not exported** (`dlsym` null) | Not callable on this OS. |

A crate write round-trip proves the plist is the same store the API reads:
`ss2 set privacy analytics-share-mac off` changed `AutoSubmit` to `0` and
`CRIsAutoSubmitEnabled` immediately returned off; restoring on returned it to
on. `privacy::DiagnosticsStatus` prefers those authoritative values for
`share_mac_analytics` / `share_with_app_developers`, and `ss2 get privacy
analytics-managed` reports the profile lock; the Slint Share Mac Analytics hint
says the switch is managed when the flag is on. Share iCloud Analytics stays
account-scoped.

### Analytics & Improvements store (2026-12-03)

The pane renders five checkboxes with stable AX identifiers:
`Share_Analytics_Toggle`, `Improve_Siri_Dictation_Toggle`,
`Improve_Assistive_Voices_Features_Toggle`, `CrossFire_Optin_Toggle` and
`iCloud_Analytics_Toggle`. Snapshotting `~/Library/Preferences` and
`/Library/Preferences` mtimes around one `AXPress` located the two stores the
crate did not already own:

| Row | Store | Value |
| --- | --- | --- |
| Improve Siri & Dictation | `com.apple.assistant.support` | `Siri Data Sharing Opt-In Status` integer: `1` = opted in, `2` = opted out |
| Improve Assistive Voice Features | `com.apple.Accessibility` | `AXSAudioDonationSiriImprovementEnabled` integer: `1` on, `0` off |
| Share iCloud Analytics | account-scoped | no local plist; `_iCloudAnalyticsEnabled` lives behind AuthKit/CoreAnalytics |

Two-way proof: pressing each checkbox changed the key (`Siri … Status` 1 → 2 →
1, `AXSAudioDonation…` 0 → 1 → 0), and `ss2 set privacy analytics-share-siri
off|on` / `analytics-assistive-voice on|off` changed the same raw values. After
a full Settings relaunch the pane read the crate-written value for both rows,
and pressing the checkbox updated `ss2 get privacy` in the other direction.
Baselines restored: Siri on (`1`), Assistive Voice off (`0`).

The Settings extension caches these values for the life of its process: a
crate write updates the store immediately, but an already-open Analytics pane
keeps showing the previous checkbox until the pane is re-entered or Settings
is relaunched. This is UI refresh behavior, not a second store.

### Apple Intelligence Report store (2026-12-04)

The pane has no on/off switch. Its only control is a **Report Duration**
popup (`15 minutes`, `7 days`, `Off`) plus **Export Activity**
(ledger state `unimplemented` — separate feature card, not green)
button. The popup writes a local user preference:

| Piece | Store | Shape |
| --- | --- | --- |
| Retention window | `com.apple.AppleIntelligenceReport` | `reportDuration` integer seconds: `0` off, `900` 15 minutes, `604800` 7 days |
| Change stamp | same domain | `lastChanged` string (`YYYY-MM-DD HH:MM:SS ±HHMM`) |

The domain was found by selecting a duration in the popup and comparing
`~/Library/Preferences` mtimes; `com.apple.AppleIntelligenceReport.plist` is the
only file that changes. `defaults write com.apple.AppleIntelligenceReport
reportDuration -int 0|604800` followed by a Settings relaunch renders `Off` /
`7 days` in the popup, so the crate writes the same key. The crate also stamps
`lastChanged` the way Settings does.

Settings → crate: confirming the "Turn off Apple Intelligence Report?" sheet
wrote `reportDuration = 0` and `ss2 get privacy apple-intelligence-report`
reported `off`; selecting `15 minutes` wrote `900`. Crate → Settings: `ss2 set
privacy apple-intelligence-report off|7-days` followed by a relaunch rendered
`Off` / `7 days`. Baseline restored to `15-minutes` (`900`).

Wall: moving the popup from `15 minutes` **up** to `7 days` updates the control
but did not commit `604800` on this host; the appex appears to require its
change-duration confirmation path, which did not present an AX sheet during the
probe. The store itself is proven because the crate-written `604800` renders as
`7 days`. Do not treat the popup's visual state as proof of a write.

**2026-12-06 retest (GG):** AX pick `15 minutes` → `7 days` paints popup
`7 days` but leaves `reportDuration=900` until the nested page is left
(**Go Back** → store becomes `604800`). No confirmation sheet. Model:
`ReportDurationUIState.userPresentedValue` vs `committedValue`. Do **not**
confuse with `LocationAccessReportModel._presentChangeDurationReportAlert`
(Location Access Report only; loctable `LOCATION_ACCESS_REPORT_CHANGE_*`).
Baseline restored to `15-minutes` via crate.

### Location Services store (2026-12-02)

Location Services is **not TCC**. `tccd` has no location grant; the pane is
backed by `locationd`. The crate therefore owns the real daemon store instead
of synthesising a `kTCCServiceLocation` row.

| Piece | Location | Shape |
| --- | --- | --- |
| Per-app / per-service access | `/var/db/locationd/clients.plist` | dictionary keyed by client key; each value is a dictionary with `BundleId`, `BundlePath` (or `Executable`), tri-state `Authorized`, `isSystemService`, `SuppressShowingInSettings` |
| Master switch | `/var/db/locationd/Library/Preferences/ByHost/com.apple.locationd.<UUID>.plist` and `...notbackedup.<UUID>.plist` | `LocationServicesEnabled` boolean |

`Authorized` is tri-state by **presence**, not by value:

| Store | Settings meaning | Public token |
| --- | --- | --- |
| `Authorized = true` | Allow | `allow` |
| key absent | Ask | `ask` |
| `Authorized = false` | Never | `never` |

Golden Gate’s per-app Location row is an **on/off switch**, not a three-way
popup, so `ask` renders as off. System Services rows are the same dictionary
entries with `isSystemService = true`; `SuppressShowingInSettings = true` hides
a duplicate (for example the second Safari storage token).

Files are `0644` owned by `_locationd` (clients) and `0600` in a `0700` ByHost
directory, so reads fall back to privileged `ls`/`plutil` when the user cannot
stat them. Writes backup, install with owner `_locationd`, then restart
`locationd` and `cfprefsd`. The restart order matters: writing the plist and
restarting only `locationd` leaves it reading a stale `cfprefsd` cache, so the
crate restarts `locationd`, waits, then restarts `cfprefsd`.

The authoritative master-state read comes from a read-only helper
(`native/locread.rs`, `ss2-locread`) that asks
`CLLocationManager.locationServicesEnabled`; the crate does not trust the plist
value alone. Settings gates the master toggle behind an administrator
authorization sheet (“Enter your password to continue with Privacy &
Security.”), which per-app switches do not require. The crate’s write is
non-interactive: it uses passwordless `sudo -n` where available and returns an
explicit error when `locationd` keeps the old effective state.

Two-way proof on this host (27.2.1 / 26B131):

| Crate write | Settings after reload |
| --- | --- |
| `ss2 set privacy location:com.apple.Safari allow` | `Safari_Toggle = 1` |
| `ss2 set privacy location:com.apple.Safari never` | `Safari_Toggle = 0` |
| `ss2 set privacy location-enabled off` | privacy root row `Location Services, Off`, pane switch `0` |

Host baseline was restored (Location Services on, Safari `never`).

Still open for PS-01/PS-26: System Services detail rows and their conditional
options, Significant Locations, location history, and the Add (`+`) picker’s
bundle identity check.

#### System Services sheet (2026-12-04) — promotion path, not a plist flag

The Location Services pane's **System Services** row opens a sheet titled
"System Services Can Access Your Location For". Golden Gate 27.2.1 renders nine
toggles plus one Control Center option, all with stable AX identifiers:

| Row | AX identifier |
| --- | --- |
| Alerts & Shortcuts Automations | `Alerts & Shortcuts Automations_Toggle` |
| Suggestions & Search | `Suggestions & Search_Toggle` |
| Setting time zone | `Setting time zone_Toggle` |
| System customization | `System customization_Toggle` |
| Significant locations & routes | `Significant locations & routes_Toggle` |
| Find My Mac | `Find My Mac_Toggle` |
| Home | `Home_Toggle` |
| Networking and wireless | `Networking and wireless_Toggle` |
| Mac Analytics | `Mac Analytics_Toggle` |
| Show location icon in Control Center | `System_Services_CLMenu_Toggle` |

**AXValue is not state.** Every one of these SwiftUI toggles reports
`AXValue = "0"` whether it is drawn on (blue) or off. The 2026-12-04 pass that
concluded "every toggle stays 0" was reading that constant and is withdrawn:
screenshots are the only trustworthy read for this sheet. Any AX-driven probe of
a SwiftUI `Toggle` must confirm visually before claiming a state.

Pressing a toggle still raises the administrator sheet "Privacy & Security is
trying to modify your system settings. Enter your password to continue with
Privacy & Security." (`Modify Settings` / `Cancel`), so a non-interactive crate
write cannot reproduce the Settings action.

The store is **not** the per-client `Authorized` flag:

| Probe | Result |
| --- | --- |
| `Authorized = true` on all 16 `isSystemService` clients, `kill -9 locationd`, relaunch Settings | sheet drew all nine toggles on (one observation, not reproduced per row) |
| baseline restore (`FindMyDevice` true, `WifiCalling` false), `kill -9 locationd` | all nine drawn off |
| `Authorized = true` on `CarbonAnalytics.bundle` only | all off |
| `Authorized = true` on `TimeZone.bundle` only | all off |
| `Authorized + Registered = true` on `TimeZone.bundle` (both persisted through the restart) | "Setting time zone" off |

So the row state is not "all bundles in the group are `Authorized`". `locationd`
carries the real path:

```
CLInternalService -promoteSystemServiceWithBundlePath:replyBlock:
CLClientManager::onSettingsShowSystemServicesPrefChangedNotification
isBundlePathRegisteredSystemService:   isKeyPathRegisteredSystemService:
performFullSystemServiceSetup
"SystemService gating harvester does not exists in isClientAuthorizedMap.
 Treating as not authorized"
```

The appex builds `SystemService` values (ivar `bundles: [String]`) from
`/System/Library/LocationBundles/*` and `/System/Library/PrivateFrameworks/*`
paths and toggles them through locationd's promotion/gating path, not by writing
`clients.plist`. Reproducing PS-26 therefore needs that XPC promotion call plus
the same administrator authorization the sheet uses; treat writes as
**user-required** and do not expose a plist write that claims to work.

Probe hazard: with the sheet open, an AX walk from the application also reaches
the app rows **behind** the sheet, so "press the first checkbox" can flip real
per-app grants. Always scope traversal to the `AXSheet` element and copy
`clients.plist` before a probe. A *clean* `killall locationd` rewrites the file
from memory and silently discards an on-disk edit; use `killall -9 locationd`
when the edit must survive.

**2026-12-08 read-only detail:** the crate now carries the sheet itself as
`location::SYSTEM_SERVICE_ROWS` — the nine toggles plus the Control Center
option, in sheet order, with the exact Settings English label and AX
identifier. `ss2 get privacy` prints `location-system-services=10` and one
`location-system-service:<slug>=settings-only` line per row; Slint renders the
same group. Writes are rejected (`Unsupported`) because the sheet's state is
`locationd`'s in-memory gating map and every press raises the administrator
sheet, so `settings-only` is the truthful value rather than a fabricated
on/off.

The 16 `isSystemService` entries in `clients.plist` stay available as a
**store diagnostic**, not as the sheet state: `ss2 get privacy` prints
`location-system-clients=16` and `location-system-client:<key>` with the
`Authorized` tri-state (`allow`/`ask`/`never`). The row display name comes from
the LocationBundle/framework path embedded in the store key, because these
entries have no `BundleId`, `BundlePath` or `Executable` field. Do not present
those tokens as Apple's System Services switches.

The appex labels and identifiers were re-confirmed against the arm64e thin
slice (`SecurityPrivacyExtension`, `__TEXT,__cstring`): `Alerts & Shortcuts
Automations`, `Setting time zone`, `System customization`, `Significant
locations & routes`, `Networking and wireless`, `SYSTEM_SERVICES_HEADER`, and
`System_Services_CLMenu_Toggle` are literal strings; `Suggestions & Search`,
`Find My Mac` and `Mac Analytics` are the localized/display names
(`CoreParsec` `CFBundleDisplayName`, `Localizable.loctable`, and
`CarbonAnalytics`). The bundle grouping behind each row lives in
`PrivacyLocationSystemService`'s `SystemService` model and is not reconstructed
from `clients.plist`.


### Background Security Improvements prove (2026-12-06)

`ss2 set privacy security-improvements off` → `SplatEnabled=0` → enter
**Background Security Improvements** → `AutoUpdateSection` AX `0`.
`ss2 set … on` → `SplatEnabled=1`. Passwordless `sudo -n` succeeded on this
host for both directions; Settings' disable sheet is still the interactive
Authorization path for the UI toggle.

### Background Security Improvements store (2026-12-02)

The privacy root row is a Software Update flag, not a TCC service and not the
`autoUpdateEnabled` selector the first appex string pass suggested.

| Evidence | Result |
| --- | --- |
| `SecurityImprovementsExtension.appex` AX row | switch `AutoUpdateSection`; enabling has no sheet, disabling opens `DisableAutoUpdateConfirmationAlert` (“Turn off Background Security Improvements?”) |
| Disable confirmation → `SecurityAgent` | “Background Security Improvements is trying to modify your Privacy & Security settings. Enter your password to continue with “Background Security Improvements”.” → disable is administrator-authorized |
| `defaults write /Library/Preferences/com.apple.SoftwareUpdate SplatEnabled -bool false` + `killall cfprefsd` + reopen pane | `AutoUpdateSection=0`; `SplatEnabled=1` restores `AutoUpdateSection=1` |
| Settings switch on → store | `SplatEnabled` flips `0 → 1` with no authorization sheet |
| `ss2 set privacy security-improvements off` → Settings | pane switch `0`; `on` → `1` |
| `security authorizationdb read com.apple.SoftwareUpdate.modify-splat-settings` | Authorization right exists; comment says it is checked when modifying Splat settings in Privacy & Security; rule is `root-or-entitled-admin-or-app-specific-admin` |

`OSUpdate.framework` (dyld shared cache) confirms the controller:
`SUOSUSplatController` with `autoUpdateEnabled`, `autoUpdateManaged`,
`setAutoUpdate:completion:`, plus notification names `AutoUpdateOptIn`,
`AutoUpdateEnrolled`, `SplatAutoUpdateScheduled`. `SplatEnabled` is the
persisted flag those selectors read and write.

The crate reads the system domain directly (`defaults read
/Library/Preferences/com.apple.SoftwareUpdate SplatEnabled`) because
`CFPreferencesCopyAppValue` on the user domain does not merge it; writes use
`sudo -n defaults write` followed by `killall cfprefsd`.

**AX note:** the confirmation sheet is a `ViewBridge` remote view. Its
`Turn Off` button is visible in the host AX tree but
`AXUIElementPerformAction(kAXPressAction)` returns `-25205`
(`kAXErrorCannotComplete`). A coordinate click on the button works: it closes
the sheet and raises the `SecurityAgent` password prompt. Confirm the prompt by
dumping `SecurityAgent`’s AX tree, not the Settings window.

**Authorization boundary:** the crate's current write uses `sudo -n` against
the same root-owned store. This proves the store contract, but it does not
reproduce Settings' interactive Authorization Services flow. OSUpdate strings
include the authorization right and `SUOSUSplatController` setter, while the
headless Ghidra import's full auto-analysis exceeded five minutes before a
call-site could be established. Do not claim the setter consumes that right
based on string proximity alone. The right policy is recorded evidence; the
controller-to-right call path and managed/DDM state remain open.

```mermaid
flowchart LR
  click[User disables toggle] --> auth[Authorization right]
  auth --> writer[Settings authorized writer]
  writer --> store[Software Update SplatEnabled]
  store --> cache[cfprefsd refresh]
  cache --> view[Settings row reflects off]
  crate[SS2 current sudo-n writer] -. same store, different auth path .-> store
```

The unfinished edge is `Authorization right` → `Settings authorized writer`:
the policy is observed, but its controller call site and an equivalent
supported product authorization path have not been proven.

### Background Security Improvements management surface

Apple's current declarative software-update schema distinguishes three policy
paths that must not be collapsed into the `SplatEnabled` user preference:

- `RapidSecurityResponse.Enable` controls whether a Background Security
  Improvement is offered for user installation.
- `RapidSecurityResponse.EnableRollback` controls whether rollback is offered.
- `AutomaticActions.InstallSecurityUpdate` controls automatic security-update
  installation (`Allowed`, `AlwaysOn`, or `AlwaysOff`).
- A specific software-update enforcement declaration can still install an
  update independently of user interaction settings.

```mermaid
flowchart LR
  pref[SplatEnabled user preference] --> toggle[Settings automatic-install toggle]
  userPolicy[RapidSecurityResponse.Enable] --> offer[Offer for user installation]
  rollbackPolicy[RapidSecurityResponse.EnableRollback] --> rollback[Offer rollback]
  autoPolicy[AutomaticActions.InstallSecurityUpdate] --> install[Automatic installation]
  enforced[Specific update enforcement] --> install
```

These schema relationships come from Apple's [SoftwareUpdateSettings
declaration](https://developer.apple.com/documentation/devicemanagement/softwareupdatesettings),
[automatic actions object](https://developer.apple.com/documentation/devicemanagement/softwareupdatesettingsautomaticactionsobject),
and [rapid security response object](https://developer.apple.com/documentation/devicemanagement/softwareupdatesettingsrapidsecurityresponseobject).
They define the MDM/DDM contract, but do not identify the local resolved-policy
store read by `autoUpdateManaged`. Mapping and live managed-device acceptance
remain open.

### Wall

`dyld_import_image` (WallpaperSettingsUI) and `run_analysis`
(SecurityPrivacyExtension) both exceeded the MCP server's 120 s timeout on
this host; the DSC loader reports more than 100 address segments. Use
`import_file` on a thin slice for symbol/string work, and `decompile_function`
by address for stubs. Real function decompilation still needs an analysis run
longer than 120 s (headless task or a raised server deadline).

### Privacy Indicators store (2026-12-02)

Privacy Indicators is **not TCC and not a local Screen Time flag**. The pane
imports three SkyLight symbols from the dyld shared cache:

| Symbol | Role |
| --- | --- |
| `SLSAllowPrivacyIndicatorSuppression` | capability gate; when false the pane omits the row (this Mac has only the built-in display) |
| `SLSGetSuppressPrivacyIndicatorOnExternalDisplays` | reads WindowServer's suppression flag |
| `SLSSetSuppressPrivacyIndicatorOnExternalDisplays` | writes and applies the flag |

Disassembly of `SecurityPrivacyExtension` confirms the switch is the inverse of
the stored flag: the getter result is followed by `eor w0, w0, #1`, and the
setter stores `1 & ~switch` (`0x100112e24`, `0x10011354c`). WindowServer
persists it as the `NSGlobalDomain` key
`SuppressPrivacyIndicatorOnExternalDisplays`:

| Public token | Value | Stored `Suppress…` | Settings switch |
| --- | --- | --- | --- |
| `privacy-indicators` | `on` | `false` / absent | On |
| `privacy-indicators` | `off` | `true` | Off |

Live two-way proof on this host (the Settings row itself is hidden because
`SLSAllowPrivacyIndicatorSuppression` is false without an external display):

```
ss2 get privacy privacy-indicators                     # on
ss2 set privacy privacy-indicators off                 # SPI getter -> true, defaults -g -> 1
ss2 get privacy privacy-indicators                     # off
ss2 set privacy privacy-indicators on                  # SPI getter -> false, key removed
ss2 get privacy privacy-indicators                     # on
```

The crate calls the SPI directly (falling back to the `NSGlobalDomain` write if
SkyLight does not export it) and re-reads to reject a refused change. Host
baseline restored to `off` (the key was `true` before the probe).

Wall: GUI parity cannot be observed on a Mac with no external display because
Settings does not render the row at all; the gate is
`SLSAllowPrivacyIndicatorSuppression`, not user state. Re-test the switch on a
Mac with an external display.


### Share iCloud Analytics lead (2026-12-06)

Analytics pane AX id `iCloud_Analytics_Toggle` (Settings English **Share iCloud
Analytics**). Flipped 0→1 then restored 0. No local plist mtime trap in user
Preferences/Containers; `fs_usage` quiet on prefs. Appex strings name:

- `updateICloudAnalytics()`
- `iCloudAnalyticsEnabled` / `_iCloudAnalyticsEnabled`
- onboarding id `com.apple.onboarding.analyticsicloud`

Proven store (2026-12-06): `Accounts4.sqlite` `ZACCOUNTPROPERTY`
`com.apple.idms.config.privacy.icloud.data` NSKeyedArchive string `"0"`/`"1"`
(owner = Apple ID account). Settings UI flip updates this key both ways.
Crate **GET** `analytics-share-icloud` reads it. Local SQL UPDATE alone does
**not** move Settings AX — `PrivacyAnalyticsService.updateICloudAnalytics` /
AuthKit (`akaController`) IDMS write still required for SET.

### Share iCloud Analytics SET lead (2026-12-06, continued)

Appex strings + runtime method dump:

| Layer | Symbol |
| --- | --- |
| UI service | `PrivacyAnalyticsService.updateICloudAnalytics()` |
| Controller ivar | `$__lazy_storage_$_akaController` → `AKAppleIDAuthenticationController` |
| IDMS write | `setConfigurationInfo:forIdentifier:forAltDSID:completion:` |
| IDMS read | `configurationInfoWithIdentifiers:forAltDSID:completion:` |
| Identifier | `com.apple.idms.config.privacy.icloud.data` (`"0"` / `"1"`) |
| Local mirror | `ACAccount accountPropertyForKey:` / `Accounts4.sqlite` |

Live UI flip (AX `iCloud_Analytics_Toggle` 0→1→0) woke `akd` + `accountsd`
(`authorization.db`, `Accounts4.sqlite`) — confirms IDMS path.

`ss2-aamgmt icloud-analytics` (Accounts+AuthKit) and thin `ss2-idms`
(AuthKit-only, altDSID from argv / Accounts4.sqlite) both implement the write.
Crate SET prefers `ss2-idms`. On 27.2.1 ad-hoc `ss2-idms` still **SIGKILL (137)**
(or 139 bare) when calling `setConfigurationInfo` — same AMFI class as
`ss2-stmgmt` / `ss2-tidmgmt` writes. GET + UI trap remain proven; SET waits on
Apple-signed / `amfi_get_out_of_my_way` path.

