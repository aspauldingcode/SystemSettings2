# Storage (General → Storage)

URL: `x-apple.systempreferences:com.apple.settings.Storage`
Appex: `com.apple.settings.Storage` (`Storage.appex`)
Service: `com.apple.StorageManagement.Service` → `StorageManagement.framework/PlugIns/StorageManagementService` (LaunchAgent, Aqua session)

## Architecture (Tahoe 27.2, trapped via binary + live AX)

| Layer | Role |
| --- | --- |
| `Storage.appex` | SwiftUI pane; `Storage.SizesController` (`_TtC7Storage15SizesController`) owns XPC `connection`, registers `STMServiceMainReplyHandler` |
| `com.apple.StorageManagement.Service` | Hosts `STMStorageController`, STM extensions, category reporters, recommendations |
| `StorageManagement.framework` | `STMServiceProtocol`, sidebar items (`STMInfoSidebarItem`), capacity bar (`SPInfoCapacityBarCategory`) |
| Extension plug-ins | Per-category sizing: `com.apple.STMExtension.Applications`, `.Documents`, `.Trash`, Photos/Music/Mail appexes, etc. |
| Notifications | `SPInfoExtensionInfoControllerRecommendationsDidChangeNotification`, `STStoragePurgeableChangedNotification`, `com.apple.StorageManagement.monitor` |

### XPC contract (client = Settings / our `ss2-storread`)

**Service mach name:** `com.apple.StorageManagement.Service`

**Client → service (`STMServiceProtocol`, required):**

- `setMainReplyHandler:`
- `setRecommendationsReplyHandler:`
- `startMonitoringWithCompletionHandler:` (after this, service pushes sidebar updates)
- `stopMonitoring`
- `enableRecommendations:`
- `getDetailForExtensionIdentifier:completionHandler:`
- `performRecommendationWithIdentifier:` / `performCancelRecommendationActionWithIdentifier:` / file actions

**Service → client (`STMServiceMainReplyHandler`):**

- `sendSidebarItems:` — `NSArray` of `STMInfoSidebarItem` (`localizedName`, `bytesUsed`, `isFullySized`, `extensionIdentifier`)
- `sendVolumeCategories:forVolumeMountPath:`
- `sendRecommendations:incompleteRecommendations:optimiseStorageSubRecommendations:`

`resetAndSendSidebarItems` is **internal** to `STMStorageController` (service process), not an XPC selector.

### Category identifiers (partial)

| Settings row (AX) | Extension / id |
| --- | --- |
| Applications | `com.apple.STMExtension.Applications` |
| Documents | `com.apple.STMExtension.Documents` |
| Trash | `com.apple.STMExtension.Trash` |
| Photos | `com.apple.Photos.StorageManagementExtension` |
| iOS Files | `SACategoryIdentifieriOSFiles` / `com.apple.STMExtension.iOSFiles` |
| macOS / System Data | `SACategoryIdentifierSystem`, `SACategoryIdentifierSystemData` |
| iCloud Drive | `com.apple.icloud.drive.StorageManagement` |

Ordered list comes from service `orderedCategoryIdentifiers` + extension sidebar items (not raw `du` paths).

### Recommendations (trapped strings)

| Settings UI | Id / store (partial) |
| --- | --- |
| Store in iCloud | Composite; sub-ids `optimize-icloud-home`, `optimize-icloud-photos`; **not** `com.apple.bird` `optimize-storage` |
| Optimize Storage | `optimize-storage` → `com.apple.bird` `optimize-storage` (0/1) — TV/movies, verified trap |
| Empty Trash automatically | Finder `FXRemoveOldTrashItems` |

Service symbols: `SPInfoEnableCloudServicesOperation`, `enableiCloudDesktopAndDocumentsRecommendation`, `STMRecommendationsController`, `storeIniCloudRecommendation`.

### Entitlement wall (product path)

Storage.appex carries **`com.apple.storage-data`**. Ad-hoc `ss2-storread` with that entitlement is **SIGKILL (137)** on this host (AMFI). Mach lookup alone yields XPC **4097** (connection refused). Same class of blocker as `ss2-stmgmt` + screen-time.

**Until Apple-granted entitlement or in-process inject:** product default is **not** `du`. `get()` tries `ss2-storread` (XPC), then repo `artifacts/storage/stm-inject-swiftui.txt` (`categories-source=inject-snapshot`, dev/verify only per `re-facts-first.mdc`), else `stm-unavailable` placeholders. Opt-in approximate scan: `SS2_STORAGE_ALLOW_DU=1`.

The crate waits up to 12 seconds for `ss2-storread`. Source audit on
2027-01-01 replaced a detached `Command::output()` thread with a retained child
process handle; timeout and wait errors now kill and reap the helper. This is
source-level cancellation behavior, not a live timeout reproduction.
The text adapter also preserves the order and membership of helper-reported
`sendSidebarItems:` rows instead of appending every known category as a
placeholder. It remains unimplemented in the feature ledger until the helper
can read live STM data and match Settings.

### Inject-trapped category rows (2026-12-09 host)

| AX `CategoryRow-*` | Public id | Example size (capture) |
| --- | --- | --- |
| `Applications` | `applications` | calculating (busy) |
| `com.apple.dt.Xcode` | `developer` | calculating |
| `SACategoryIdentifierDocuments` | `documents` | 816.97 GB |
| `SACategoryIdentifieriCloudDrive` | `icloud-drive` | 15.7 MB |
| `com.apple.mail` | `mail` | calculating |
| `com.apple.MobileSMS` | `messages` | 174.2 MB |
| `SACategoryIdentifierMusicCreation` | `music-creation` | 872.2 MB |
| `com.apple.Photos` | `photos` | 829.1 MB |
| `SACategoryIdentifierTrash` | `trash` | 86.6 MB |
| `SACategoryIdentifierOtherUsers` | `other-users` | 1.34 GB |
| `SACategoryIdentifierSystem` | `macos` | 35.95 GB |
| `SACategoryIdentifierSystemData` | `system-data` | calculating |

List order and membership are **STM-dynamic** (12 rows in capture; no Books/Podcasts). Regenerate snapshot: `scripts/storage-capture-inject.sh` after inject dump.

## Proto / clients (current)

| Surface | Status |
| --- | --- |
| Volume header | `diskutil` APFS container — matches Settings usage line |
| Recommendations | Optimize + Empty Trash from trapped plists; Store in iCloud `run` when sheet button visible (on-state XPC) |
| Categories | `categories-source` key: `stm-xpc` \| `inject-snapshot` \| `stm-unavailable` \| `approximate-fallback` |
| Slint | Bar + recommendations + dynamic category list from crate |

## Evidence files

- AX inventory: `artifacts/goldengate-inventory/storage-ax.txt`
- Helper: `crates/system-settings-core/native/storread.rs` (XPC discovery)
- Crate: `crates/system-settings-core/src/storage.rs`

## Apply (trapped writes)

```bash
ss2 set storage optimize-storage on|off
ss2 set storage empty-trash-automatically on|off
ss2 set storage store-in-icloud run   # opens Apple Storage sheet
```

## Frida (discovery — 2026-12-09)

Tooling: `nix shell nixpkgs#frida-tools --command bash scripts/storage-frida-trace.sh` (or `nix develop`).

| Selector / class | Process |
| --- | --- |
| `-[Storage.SizesController sendSidebarItems:]` | `Storage.appex` (client UI) |
| `-[STMStorageController sendSidebarItems:]` | `StorageManagementService` |
| `STMInfoSidebarItem` | `localizedTitle`, `extensionIdentifier`, `size` (not `localizedName` / `bytesUsed`) |

`native/storread.rs` updated to read `localizedTitle` + `size`. Callbacks are easy to miss if attach is late — script polls appex pid after `open` Storage URL; prefer hooking `STMInfoSidebarItem setSize:` for incremental sizing. Artifact log: `artifacts/storage/frida-stm-sidebar.log`.

## Open RE items

- [ ] Capture live Frida sidebar dump (`sidebar-item` lines) during `sendSidebarItems:` or `setSize:`
- [ ] Inject dump Storage appex while `startMonitoring` active; capture `sendSidebarItems` payloads
- [ ] Trap Store in iCloud on-state (CloudDocs / Photos dataclasses vs bird key)
- [ ] Frida on `StorageManagementService` if inject misses nested sheets
- [ ] Both-way verify: Settings flip ↔ crate ↔ `ss2 get storage` ↔ Slint
- [ ] `sections.json` / features.json honesty when above complete
