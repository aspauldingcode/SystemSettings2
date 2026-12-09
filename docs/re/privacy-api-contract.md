# Privacy & Security — replacement API contract

Golden Gate build 26B131. Target: every Privacy & Security interaction Apple
Settings exposes must be reachable through `system-settings-core` and shown by
the Slint client, without launching Apple Settings.

Source evidence: [`privacy.rs`](../../crates/system-settings-core/src/privacy.rs),
[`catalog.rs`](../../crates/system-settings-core/src/catalog.rs),
`SecurityPrivacyExtension.appex` resources, and
[Golden Gate current-build evidence](privacy.md#golden-gate-current-build-evidence-2026-11-30).

## What “supported” means

A TCC `INSERT` is not category support. Each category is accepted only when all
applicable operations below have a typed Rust API, a Slint flow, and a
bidirectional current-build proof:

| Operation | Contract |
| --- | --- |
| `state` | Read and, where Settings writes it, set the category-level switch |
| `clients` | List effective clients with code identity, access state and scope |
| `grant` / `deny` | Write the same authorization Settings writes, then invalidate caches |
| `reset` / `remove` | Distinguish “ask next time” from deleting the client row |
| `picker` | Add a bundle/binary through the same identity check Settings uses |
| `scope` | Preserve limited selection, folder scopes, add-only and multi-state choices |
| `detail` | Nested list, report, history or per-app detail sheet |
| `authorize` | Administrator/password/Touch ID gate where the category requires it |
| `request` | Pending-request state, prompt behavior and return-to-app routing |
| `managed` | Profile/MDM override, unavailable state and blocked-write errors |

Public edge stays `on`/`off` plus kebab-case tokens. Store integers stay inside
the section module.

## Implemented this pass (2026-11-30)

| Contract item | Rust | ss2 / catalog | Slint |
| --- | --- | --- | --- |
| `grant` / `deny` | `set_grant` | `grant:<service>:<client>` = `on` / `off` | per-client menu |
| `reset` (ask next time) | `reset_client` | `reset:<service>:<client>`, or `grant:…` = `ask` | per-client menu `ask` |
| `remove` | `remove_client` | `remove:<service>:<client>`, or `grant:…` = `remove` | per-client menu `remove` |
| analytics / advertising / location report | read + write | `analytics-share-mac`, `analytics-share-developers`, `advertising-personalized`, `location-access-report` (`off`/`7-days`) | toggles / cycle |
| Gatekeeper source | `gatekeeper_source` / `set_gatekeeper_source` | `gatekeeper-source` | cycle |
| Automation pairs | `get` / `automation_grant` / `reset_automation_grant` / `remove_automation_grant` | `automation:<sender>:<target>` = `on` / `off` / `ask` / `remove` | per-target row |

Still open from the contract: category-level `state`, scopes (limited photos,
folder scopes), picker identity checks, managed/MDM
overrides, authorization gates, request lifecycle, and the per-app detail sheet.

## Target API surface

These names are the contract to implement; nothing here is claimed complete
because a function exists today.

```rust
pub struct PrivacyStatus {
    pub categories: Vec<PrivacyCategory>,
    pub security: SecurityStatus,
}

pub struct PrivacyCategory {
    pub id: CategoryId,              // location, camera, automation, analytics, ...
    pub title: String,               // live Settings English
    pub state: Option<bool>,         // category-level switch where present
    pub requires_admin: bool,
    pub supports_add_delete: bool,
    pub managed_by: Option<String>,  // profile identifier
    pub clients: Vec<ClientAccess>,
    pub picker: Option<PickerState>, // limited / add-only / folder scopes
    pub report: Option<ReportState>, // history / analytics / advertising info
}

pub struct ClientAccess {
    pub client: String,              // bundle id or absolute binary path
    pub display_name: String,
    pub code_requirement: Option<Vec<u8>>,
    pub state: AccessState,          // allowed | denied | limited | ask | add_only
    pub scope: Vec<Scope>,           // folder, photo selection, automation target
    pub last_modified: Option<i64>,
}

pub enum AccessState { Allowed, Denied, Limited, Ask, AddOnly }

pub enum Scope {
    Folder(FolderScope),
    PhotoSelection(Vec<String>),
    AutomationTarget(String),
    ScreenAndAudio,
    AudioOnly,
}

pub fn category(id: CategoryId) -> Result<PrivacyCategory>;
pub fn set_category(id: CategoryId, on: bool) -> Result<()>;
pub fn set_client(id: CategoryId, client: &str, state: AccessState) -> Result<()>;
pub fn reset_client(id: CategoryId, client: &str) -> Result<()>;
pub fn remove_client(id: CategoryId, client: &str) -> Result<()>;
pub fn set_scope(id: CategoryId, client: &str, scope: Vec<Scope>) -> Result<()>;
pub fn add_client(id: CategoryId, path: &str) -> Result<ClientAccess>;
pub fn pending_requests() -> Result<Vec<PermissionRequest>>;
pub fn resolve_request(request: &PermissionRequest, state: AccessState) -> Result<()>;
```

## Current coverage

`present` means a generic code path exists; it does not mean the category is
correct. `missing` is the minimum work before the row can leave `—`.

| PS | Category | Present now | Missing |
| --- | --- | --- | --- |
| 01 | Location Services | `locationd` store: `clients.plist` tri-state `Authorized` per app/service, ByHost master switch, `ss2-locread` authoritative read, two-way Settings proof | System Services detail rows, Significant Locations, history, Add picker identity check |
| 02 | Contacts | Generic TCC rows | Limited-contact selection and edit |
| 03 | Calendars | Generic TCC rows | Full/write-only scopes |
| 04 | Reminders | Generic TCC rows | Scopes, reset semantics |
| 05 | Photos | Generic TCC rows | Full / Limited / Add Only picker and selection editing |
| 06 | Bluetooth | Generic TCC rows | Admin gate, add/delete, effective Bluetooth state |
| 07 | Local Network | Generic TCC rows | Owning daemon and real network effect |
| 08 | Microphone | Generic TCC rows | Detail and relaunch behavior |
| 09 | Camera | Generic TCC rows | Detail and relaunch behavior |
| 10 | Motion & Fitness | Generic TCC rows | Detail and effective sensor access |
| 11 | Home | Generic TCC rows | Home extension handoff |
| 12 | Speech Recognition | Generic TCC rows | Detail and effective recognition |
| 13 | Media & Apple Music | Generic TCC rows | Admin gate and add/delete |
| 14 | Files & Folders | Generic folder services plus `SystemPolicyAppData` | Combined desktop/documents/downloads/network/removable/App Data UI and per-scope rows |
| 15 | Full Disk Access | Generic TCC rows | Authenticated add/remove, bundle + binary identity, relaunch |
| 16 | Focus | Generic TCC rows | Detail and effective Focus status |
| 17 | Device Control and Data Access | Generic TCC rows for `kTCCServiceAccessibility` + `kTCCServicePostEvent` | Trust prompt, event posting, privilege boundary; Golden Gate renames the Accessibility category to this title |
| 18 | Input Monitoring | Generic TCC rows | Admin gate, restart/relaunch, listen-vs-post scopes |
| 19 | Remote Desktop | Generic TCC rows | Admin gate and real remote access |
| 20 | Screen & System Audio Recording | Generic TCC rows | Screen-plus-audio vs audio-only, reminders, relaunch |
| 21 | Passkeys Access for Web Browsers | Generic TCC rows | Detail |
| 22 | Automation | Generic sender grant | Sender→target pairs and per-target identity; current SQL writes `UNUSED` |
| 23 | App Management | Generic TCC rows | Admin gate and add/delete |
| 24 | Developer Tools | Generic TCC rows | Processor Trace / RDMA subviews |
| 25 | Paste from Other Apps | Generic bool grant | Multi-state choices (`ask`, `allow`, `deny`) and prompt behavior |
| 26 | Location System Services | Nine sheet toggles plus the Control Center option catalogued with Settings English labels and AX identifiers; `location-system-services` / `location-system-service:<slug>=settings-only`; `location-system-clients` / `location-system-client:<key>` keeps the 16 `isSystemService` store rows as diagnostics | Writes raise the administrator password sheet, so they are user-gated and not provable non-interactively; the sheet state is `locationd`'s gating map, not `Authorized`; nested details, conditional options, history |
| 27 | Analytics & Improvements | `AutoSubmit` + `ThirdPartyDataSubmit` via `DiagnosticMessagesHistory.plist`; `Siri Data Sharing Opt-In Status` (`1` on/`2` off) via `com.apple.assistant.support`; `AXSAudioDonationSiriImprovementEnabled` (`1`/`0`) via `com.apple.Accessibility` — all read/write. Authoritative read-only `CrashReporterSupport` flags (`CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled`, `CRAutoSubmitPreferenceIsLocked`) through `ss2-crread`; `analytics-managed` exposes the profile lock, and a crate plist write is observed by the read API | iCloud Analytics (account-scoped, no local plist). `CRSetIsAutoSubmitEnabled` is not exported on this OS, but the plist write is what the read API sees |
| 28 | Apple Advertising | `com.apple.AdLib` `allowApplePersonalizedAdvertising` read/write, cross-checked against the private `ADTrackingTransparency` model (`personalizedAds`, `shouldShowPersonalizedAdsToggle`, `personalizedAdsAvailable`, `personalizedAdsSwitchEnabled`, `personalizedAdsSwitchDisabledReason`) through the read-only `ss2-adread` helper; `ss2 get privacy advertising-*` and a Slint row shown only when `shouldShowPersonalizedAdsToggle` is on | The ad-targeting information sheet, identifier-for-advertising state, the gated `setPersonalizedAds:` service path, and live Settings proof (session locked) |
| 29 | Sensitive Content Warning | Read-only row model from the private `CommunicationSafetySettingsUI` framework: `NudityDetectionPreferencesHelper` `nudityDetectionFeatureEnabled` / `nudityDetectionRowEnabled` / `nudityDetectionRowLabel` / `nudityDetectionOnOffLabel` / `nudityDetectionAvailableForBundleID:` through `ss2-cssread`; `ss2 get privacy sensitive-content-*` and a Slint row shown only when the model enables it | Writes (Screen Time Communication Safety, AMFI-restricted), reporting and live Settings parity |
| 30 | Allow applications from | `SecAssessmentControl` read through `ss2-gkread` (`ui-status`, `ui-get-devid`, `ui-get-notarized`) mapped to `gatekeeper-source`, `gatekeeper-assessments`, `gatekeeper-developer-id`, `gatekeeper-notarized`; live popup labels App Store / App Store & Known Developers / Anywhere; `spctl --status --verbose` fallback | Non-interactive write: `SecAssessmentControl` setters return `-25293` (errKCAuthFailed), `SPExecutionPolicy setGatekeeperPolicy:error:` returns `SPErrorDomain 4`, and `spctl --global-disable` requires confirmation in System Settings. Crate returns `unsupported` |
| 31 | FileVault | `fdesetup status -verbose` parsed into `FileVaultStatus` (`on`, transitional `off-pending-enable` / `on-pending-restart` / `off-pending-revert`, deferred user, encryption/decryption progress) plus `fdesetup supportsauthrestart`; `ss2 get privacy filevault-*` and a Slint hint. `privacy::filevault_users()` reads root-only `fdesetup list` (`name,uuid`) through `sudo -n` and exposes `filevault-users` / `filevault-user:<name>`; live host has three users | Enable/disable (privileged disk op), recovery-key/recovery-user mutation, authenticated restart execution and live Settings parity |
| 32 | Lockdown Mode | Preference write plus read-only `LockdownModeManager.shared` state (`enabled`, `enabledInAccount`, `threatNotificationDate`, `getExemptContactIdentifiersAndHandlesWithError:`) through `ss2-ldread`; `ss2 get privacy lockdown-mode` prefers the manager and `lockdown-*` tokens expose the detail | Full activation/deactivation (requires restart), exempt-contact mutation (entitlement-gated), threat-notification lifecycle and effective system behavior |
| 33 | Accessories | `privacy::Accessory` / `privacy::accessories()` read `HIDRMDeviceState` from every `IOHIDDevice` in `ioreg -a -r -l -w 0 -c IOHIDDevice`, collapse usage interfaces by product/vendor/product/location and expose `approved = state == "Allowed"`; `ss2 get privacy accessories` / `accessory:<slug>` and Slint read-only rows. Pane strings and every disabled reason were extracted from `InputAccessoriesSettings`/`AccessoryAccess` resources | Writing the decision: Settings uses the `com.apple.private.accessory-access` XPC service (`accessoryaccessd`); `InputAccessoriesSettings` is Swift-only (no ObjC selectors), `hidutil property --get HIDRM_PolicyEnabled` reports `(null)`, and a non-built-in row needs external hardware. Approval/denial and lock-state conditions remain open |
| 34 | System Extensions | `/Library/SystemExtensions/db.plist` read: per-extension identifier, team, version, `state`, `categories`, `originPath`, plus a live display name from the bundle's `Info.plist`; `SystemExtensionsStatus` also carries top-level `developerMode`, `rebootRequired` and `extensionPolicies`; `state` maps to `enabled`/`pending_approval`/`restart_required` using the sysextd vocabulary; `ss2 get privacy system-extensions`, `system-extensions-pending`, `-developer-mode`, `-reboot-required`, `-policies` and `system-extension:<id>` tokens; Slint read-only rows | Approval/denial mutation, recovery requirements, managed restrictions |
| 35 | Advanced security options | Advanced sheet mapped and read: `AutoLogOut.swift` → `com.apple.autologout` `AutoLogOutDelay` (read as `privacy::auto_logout`, `>= 150` seconds); `PreferencesLock.swift` → the eight `system.preferences*` authorizationdb rights (read as `privacy::preferences_lock`); `SecureToken.swift` → `sysadminctl -secureTokenStatus <user>` (read as `privacy::secure_token` / `current_secure_token`, `ss2` `secure-token` + `secure-token-user`; the tool prints to stderr) | Live sheet capture (session was locked); the authorizationdb write (`class=allow`) and Secure Token enable/disable need an administrator password / entitled ADM helper |
| 36 | Firewall | Global on/off (off→on→off proven) plus Options reads/writes: stealth, block-all, built-in/downloaded signed software, per-app incoming, add/remove | Settings-sheet authenticated parity and the no-sudo error path |
| 37 | Request lifecycle | `TccGrant` classifies `auth_value`: `0` denied, `1` undetermined/pending, `2` allowed, `3` limited; `privacy::pending` keeps only `1`, with separate `denied` and `limited` counts in `ss2 get privacy`. `privacy::route_url` resolves Apple `Privacy_*` and `ss2://privacy` links to `PrivacyRoute { page, group, service, client, anchor }`, covers every `PERMISSION_GROUPS` title (unit-tested), is case/separator tolerant, and is printed by `ss2 route`; Slint selects the group or named client through `field-index` at launch. TCC mutations post `com.apple.tcc.access.changed` after the `tccd` reload, matching the event `tccd` publishes | Live prompting and a synchronous prompt reply. Settings uses its entitled `TCCAccessSetForPath`/`TCCAccessResetForPath` manager API; the same call from an ad-hoc probe returned `false` without writing. Return-to-app after a prompt is `tccd`'s `TCCAccessRequest` reply, not a Settings write |
| 38 | Backend correctness | User/system split, `tccd` reload, `PRAGMA user_version` + `table_info(access)` validation before every write, and transaction-consistent snapshots through SQLite's online backup API (`.backup`) plus `PRAGMA integrity_check`; a failed snapshot aborts the write instead of being ignored. `TccBackupStatus` / `ss2 get privacy tcc-backup[-integrity|-journal-mode]` report the newest snapshot. `TccGrant.code_requirement` carries `access.csreq`; `pinned()` and `code_requirement_state(service, client)` compare the decoded blob with `codesign -d -r-` (`match`/`stale`/`unpinned`/`unknown`), and `ss2 get privacy tcc-csreq[-missing]` / `tcc-csreq:<service>:<client>` expose them. `code_requirement_report()` / `ss2 get privacy tcc-csreq-report` verifies every grant once and reports match/stale/unpinned/unknown plus each exceptional row (live: 86 grants → 40/2/3/41). Ad-hoc/implicit `# designated =>` requirements are now parsed. `restore_backup` / `tcc-restore` restores only ss2 snapshots, requires matching `user_version`, takes a safety snapshot, runs `.restore` under `sudo -n`, then `quick_check` and a `tccd` reload | Every mutation appends `PRAGMA wal_checkpoint(TRUNCATE)` in the same `sqlite3` call (no-op on the host rollback journal; unit-tested by holding a live WAL writer and asserting a zero-byte sidecar; live grant/remove 86→87→86). Prompt parity, a policy for unpinned rows, limited-state parity and cache invalidation remain open |
| 39 | Managed / restricted | `privacy::ManagedStatus` reads the same signals as the appex: `CFPreferencesAppValueIsForced` on `com.apple.applicationaccess` (`allowDiagnosticSubmission`, `allowSiriServerLogging`, `allowAppleIntelligenceReport`), `CP_CaspianProfilesAreInstalled`, `CP_ManagedAccessibilityBundleIDs` (via ConfigurationProfiles), `profiles status -type enrollment`, `csr_get_active_config`, and `getpwuid` + `dseditgroup` admin membership. `ss2 get privacy` exposes `managed-sip[-config]`, `mdm-enrolled`, `dep-enrolled`, `caspian-profiles`, `managed-accessibility[:<bundle>]`, `privacy-user`, `user-admin` and the three `managed-*` restrictions. Writes for a profile-owned analytics/Apple Intelligence control and Accessibility grants for managed bundles return `Unsupported` before touching a store; a live probe on this unmanaged host still granted/removed a TCC row | Live profile proof: `profiles install -path` refuses headless installs on Golden Gate ("profiles tool no longer supports installs"), so a forced value + disabled Settings toggle could not be captured; standard (non-admin) user parity and SIP-state write parity are still owed |
| 40 | New Golden Gate categories | Location Access Report read; Apple Intelligence Report `reportDuration` read/write; Profiles/Extension rows identified | Report export flow, Profiles/extension rows, System Extensions approval surface |
| 41 | Background Security Improvements | `SplatEnabled` in `/Library/Preferences/com.apple.SoftwareUpdate` read/write; `ss2`/Slint toggle; auth right observed; Apple DDM fields identified | Prove controller-to-right call path and supported interactive disable; map resolved `RapidSecurityResponse.Enable`, `EnableRollback`, `AutomaticActions.InstallSecurityUpdate`, enforcement and local `autoUpdateManaged`; prove install/rollback progress and restart behavior |
| 42 | Privacy Indicators | `privacy_indicator` SkyLight SPI read/write; `NSGlobalDomain` `SuppressPrivacyIndicatorOnExternalDisplays`; `ss2`/Slint toggle; inversion proven by appex disassembly | Settings switch parity on a Mac with an external display; the row is absent here because `SLSAllowPrivacyIndicatorSuppression` is false |

## Golden Gate deltas found in shipped resources

`TCCServiceList.plist` lists 28 entries. Beyond the 24 generic groups already in
`privacy.rs`, Golden Gate adds three non-TCC services that still appear in the
pane and one report service:

- `PrivacyAnalyticsService` — Analytics & Improvements
- `PrivacyAdvertisingService` — Apple Advertising
- `LocationAccessReportService` — Location Access Report

Security labels present in `Localizable.loctable` but not implemented:
Sensitive Content Warning, Accessories / Allow accessories to connect / Ask for
New Accessories, System Extensions, Profiles, Apple Intelligence Report,
Advanced…. Background Security Improvements is implemented as PS-41
(`SplatEnabled`); Privacy Indicators is PS-42 (SkyLight SPI).

Live English labels and per-category flags (`requiresAdmin`,
`supportsAddDeleteAction`, `extensionID`) are recorded in
[the category inventory](privacy.md#golden-gate-category-inventory-appex-resources-2026-11-30).

## Acceptance sequence per category

1. Capture the category view and nested sheet with `scripts/privacy-inventory.py`.
2. Name the current-build store or daemon (GhidraVibe symbol + runtime trace).
3. Implement the typed Rust operations above, including authorization errors.
4. Sync the catalog key, `ss2` tokens and Slint row/editor.
5. Prove Apple Settings → crate and crate → Settings plus the actual app effect.
6. Restore the host baseline and record the evidence path.
