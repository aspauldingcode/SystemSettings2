# Completion roadmap

## Golden Gate acceptance

The active program uses **12 new Golden Gate milestones** and **100 counted
acceptance issues**, plus one Privacy rollup excluded from percentages. The
54 sections and 42 mapped Privacy checklist entries are covered; one newly
observed category awaits acceptance tracking. Build/inventory
and release gates account for the remaining work items. Existing closed Tahoe
milestones and issues remain historical evidence.

- Live milestone links and counts: [README dashboard](../README.md#github-milestones-0--100).
- Exact issue/milestone mapping: [github-roadmap.json](github-roadmap.json).
- Plan only: `python3 scripts/sync-github-roadmap.py`.
- Publish missing trackers: `python3 scripts/sync-github-roadmap.py --apply`.
- Refresh remote acceptance: `python3 scripts/sync-github-roadmap.py --refresh`.

Start with GG-00 baseline/build, then GG-01 General/Appearance/Wallpaper.
GG-02 through GG-10 retain functional wave ordering and require GG-00/GG-01;
GG-05 isolates all Privacy & Security work. GG-11 release acceptance depends
on every earlier milestone. Cataloging later waves does not authorize skipping
the current wave. No arbitrary due dates or estimated effort percentages.

Progress starts at 0/100 **current-build acceptance**, not zero existing code.
Credit only issues closed as completed after their acceptance checklists pass.
GitHub native milestone bars count any closed issue, so a not-planned closure
does not count in our dashboard. Blocked scope stays open. Newly discovered
controls expand the denominator; 100% additionally requires exhaustive inventory,
full Rust/ss2/Slint coverage, supported-host proof and release acceptance.

`sections.json` preserves historical `status`/`pct` and `github` fields; the new
`golden_gate_tracking` field names current acceptance issues. Do not overwrite
historical evidence or confuse the two. After refreshing, review, commit and
push all repository changes, then verify local HEAD matches upstream.

## Historical wave roadmap

> These completion flags record Tahoe inventory milestones, not full replacement
> readiness. See the [README completion dashboard](../README.md#completion-dashboard)
> for the Golden Gate acceptance gates, per-section gaps and per-feature tracking.
> Current host audit: macOS 27.2.1 (26B131), 2026-11-30.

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
| 2 | [Network](https://github.com/aspauldingcode/SystemSettings2/milestone/3) | Wi-Fi, Bluetooth, Network, VPN, Battery | **done** (#5–#9) |
| 3 | [Attention](https://github.com/aspauldingcode/SystemSettings2/milestone/4) | Notifications, Sound, Focus, Screen Time | **done** (#10–#13) |
| 4 | [Workspace](https://github.com/aspauldingcode/SystemSettings2/milestone/5) | Desktop & Dock, Displays, Menu Bar, Spotlight, Accessibility, Siri, Privacy | **done** |
| 5 | [Lock & users](https://github.com/aspauldingcode/SystemSettings2/milestone/6) | Lock Screen, Touch ID, Users & Groups | **done** |
| 6 | [Accounts](https://github.com/aspauldingcode/SystemSettings2/milestone/7) | Apple Account, Family, Passwords, Internet Accounts, Game Center, Wallet | **done** |
| 7 | [Input & output](https://github.com/aspauldingcode/SystemSettings2/milestone/8) | Headphones, Keyboard, Mouse, Trackpad, Game Controllers, CDs, Printers | **done** |
| 8 | [General hosted](https://github.com/aspauldingcode/SystemSettings2/milestone/9) | About through Device Management (13 children) | **done** |
| 9 | [Others](https://github.com/aspauldingcode/SystemSettings2/milestone/10) | Follow-up, Classroom, Class Progress, Home | **done** |

## Wave 1 order of work

1. Scaffold the crate (SIP, CFPreferences wrapper, C ABI stubs).
2. **Appearance** — keys already trapped (`docs/re/appearance.md`). Implement get/set + notify. Slint sidebar row. **#2 done.**
3. **Wallpaper** — port [`macos-wallpaper-daemon-rse`](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse) (`docs/re/wallpaper.md`). Match `wallpaperkit.h`. Slint sidebar row. **#3 done.**
4. **General hub** — list hosted panes + About/SIP read-only. Children stay wave 8. **#4 done.**

Outer loop queue: [`docs/re/QUEUE.md`](./re/QUEUE.md). Waves 0–9 are **done**
(sidebar inventory + crate surface). Replacement-ready leftovers:
[`docs/re/REMAINING.md`](./re/REMAINING.md).

## Historical closure procedure (superseded)

```bash
# edit docs/sections.json: status=done, pct=100, github.issue stays
gh issue close <n> --reason completed
```

For current work, use the Golden Gate acceptance issues and full README contract above. Do not run the historical closure procedure to claim current-build completion.
