# Outer loop queue

Sidebar inventory for waves 0–9 is catalogued. **Replacement work is not
done.** See [`REMAINING.md`](./REMAINING.md). Current slice: Firewall Options (PS-36). All Options controls now read
correctly and round-trip through `network::apply_field`:
`--getstealthmode` prints `on`/`off` (not `enabled`), `--getblockall` prints
`blocking all`/`disabled`, `--getallowsigned` carries both signed-software
flags (there is no `--getallowsignedapp` query), and per-app rules use
`--blockapp`/`--unblockapp` with public `off` = blocked. Live round-trips:
stealth on/off, block-all on/off, downloaded-signed off/on, per-app incoming
off/on on `/usr/bin/ruby`, add/remove 7→8→7; host baseline restored.
`ss2 get network` prints every rule and `firewall-app-incoming:<path>` reads
one; Slint shows the three Options toggles and per-app rows. The global
Firewall toggle also round-tripped off→on→off and was restored. Writes use
passwordless `sudo -n`. Still open: parity with Settings' authenticated sheet
and the no-sudo error path. Prior slices: Advanced security options (PS-35) read stores for
auto-logout and pane password; TCC writes validate `PRAGMA user_version` +
`PRAGMA table_info(access)` (PS-38); permission requests classify `auth_value`
`0` denied / `1` undetermined / `2` allowed / `3` limited (PS-37); System
Extensions inventory reads `/Library/SystemExtensions/db.plist` (PS-34).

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
