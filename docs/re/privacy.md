# Privacy & Security — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.settings.PrivacySecurity.extension`.

## Stores

- User TCC: `~/Library/Application Support/com.apple.TCC/TCC.db` `access`
  (`service`, `client`, `client_type` 0=bundle/1=path, `auth_value` 2=allow).
- System TCC: `/Library/Application Support/com.apple.TCC/TCC.db` for Full
  Disk Access, Screen Recording, Accessibility, input monitoring.
- Gatekeeper: `spctl --status` / `--assess` / `--add`; quarantine is
  `com.apple.quarantine` (Settings' Open Anyway).

## Crate

`privacy.rs` backups TCC before write, `INSERT OR REPLACE`s the access
row (with `csreq` from `codesign`/`csreq` and `auth_reason` 4 so Settings
lists Screen Recording / Full Disk Access), then `killall tccd`.
`ss2 set privacy add:camera /path/or.bundle`
and Slint `add:*` text fields share that path. Apple
`x-apple.systempreferences:?Privacy_*` and `ss2://privacy?service=&client=`
open the proto on the privacy page (`--page privacy` or the URL as argv).

Pending/denied rows (`auth_value != 2`) are the request inbox. Granting
them in SS2 is the replacement for bouncing to System Settings.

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
| FileVault | `filevault` | `fdesetup status` **GET** (enable is a privileged disk op) |
| Lockdown Mode | `lockdown-mode` `on`/`off` | `com.apple.LockdownMode` `Enabled` |

Host: Firewall **off**, FileVault **on**, Lockdown **off**. Do not leave
Firewall or Lockdown on.

## Still open

- tccd UI dialogs still belong to Apple until a LaunchServices handler
  steals `x-apple.systempreferences:`. Forward those URLs into SS2.
- System TCC writes use `sudo -n /usr/bin/sqlite3` (no AppleScript).
- Live grant/unblock verify is backup-first and not flipped unattended
  against this host's imagent rows.
