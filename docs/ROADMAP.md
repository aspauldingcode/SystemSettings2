# Completion roadmap

Source of truth: [`sections.json`](./sections.json). GitHub milestones match the waves below. Every pane goes to **100%**.

Host catalog: macOS Tahoe 26.5.1 (25F80), `Sidebar.plist` + General `hosted_bundles`.

## Definition of 100%

1. Every control in the pane’s loctable / searchTerms is in the crate API.
2. Every backend (plist, sqlite, XPC, disk, notify, agent) is implemented in Rust.
3. agent-device flip of Apple Settings matches crate read.
4. Crate write matches Apple Settings snapshot.
5. Facts filed under `docs/re/<id>.md`.

## Waves

| Wave | Milestone | What | Now |
| --- | --- | --- | --- |
| 0 | [Foundation](https://github.com/aspauldingcode/SystemSettings2/milestone/1) | `system-settings-core`, C ABI, SIP, listener dylib, Slint proto calls the crate | [#1](https://github.com/aspauldingcode/SystemSettings2/issues/1) **done** |
| 1 | [First panes](https://github.com/aspauldingcode/SystemSettings2/milestone/2) | Appearance, Wallpaper, General hub | [#2](https://github.com/aspauldingcode/SystemSettings2/issues/2) **done** [#3](https://github.com/aspauldingcode/SystemSettings2/issues/3) **done** [#4](https://github.com/aspauldingcode/SystemSettings2/issues/4) **done** |
| 2 | [Network](https://github.com/aspauldingcode/SystemSettings2/milestone/3) | Wi-Fi, Bluetooth, Network, VPN, Battery | in progress (84/69/100/50/90); Network #7 done |
| 3 | [Attention](https://github.com/aspauldingcode/SystemSettings2/milestone/4) | Notifications, Sound, Focus, Screen Time | in progress (50/76/33/50) |
| 4 | [Workspace](https://github.com/aspauldingcode/SystemSettings2/milestone/5) | Desktop & Dock, Displays, Menu Bar, Spotlight, Accessibility, Siri, Privacy | in progress |
| 5 | [Lock & users](https://github.com/aspauldingcode/SystemSettings2/milestone/6) | Lock Screen, Touch ID, Users & Groups | in progress |
| 6 | [Accounts](https://github.com/aspauldingcode/SystemSettings2/milestone/7) | Apple Account, Family, Passwords, Internet Accounts, Game Center, Wallet | in progress |
| 7 | [Input & output](https://github.com/aspauldingcode/SystemSettings2/milestone/8) | Headphones, Keyboard, Mouse, Trackpad, Game Controllers, CDs, Printers | in progress |
| 8 | [General hosted](https://github.com/aspauldingcode/SystemSettings2/milestone/9) | About through Device Management (13 children) | in progress; Device Management 100% empty-profile verify |
| 9 | [Others](https://github.com/aspauldingcode/SystemSettings2/milestone/10) | Follow-up, Classroom, Class Progress, Home | in progress |

## Wave 1 order of work

1. Scaffold the crate (SIP, CFPreferences wrapper, C ABI stubs).
2. **Appearance** — keys already trapped (`docs/re/appearance.md`). Implement get/set + notify. Slint sidebar row. **#2 done.**
3. **Wallpaper** — port [`macos-wallpaper-daemon-rse`](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse) (`docs/re/wallpaper.md`). Match `wallpaperkit.h`. Slint sidebar row. **#3 done.**
4. **General hub** — list hosted panes + About/SIP read-only. Children stay wave 8. **#4 done.**

Outer loop queue: [`docs/re/QUEUE.md`](./re/QUEUE.md). Waves 2–9 have crate read surfaces and live host tests where the store is unprivileged. Remaining gaps are hardware/account/privileged writes (enterprise Wi-Fi, forget restore, VPN mutation, PowerUI, TCC grants, Touch ID delete, Apple ID sign-out). Ghidra analysis HTTP stayed down; later waves used static stores + live reads rather than a fresh inject/Frida pass per pane. Device Management (`profiles`) is the first later-wave pane at 100% (zero installed profiles). GitHub issues stay open until each pane’s remaining features are `verified`.

## How to mark a pane done

```bash
# edit docs/sections.json: status=done, pct=100, github.issue stays
gh issue close <n> --reason completed
```

Then update the table in this file.
