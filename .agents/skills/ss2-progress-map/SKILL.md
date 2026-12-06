---
name: ss2-progress-map
description: >
  Map System Settings 2 replacement progress vs sidebar inventory, Golden Gate
  27.2 deltas, open features, and the next RE slice. Use when the user says
  continue, review progress, what is left, Golden Gate, or /loop.
---

# Progress map

## Sources (read in order)

1. `docs/AGENT-PROGRESS.md` — live session ledger
2. `docs/re/QUEUE.md` — current outer-loop slice
3. `docs/re/REMAINING.md` — gated leftovers
4. `docs/re/*.features.json` — per-control `state` (`verified` / `partial` / `read` / `identified`)
5. `docs/sections.json` — historical inventory `pct` (not replacement-ready)
6. `docs/ROADMAP.md` + README Golden Gate acceptance
7. `docs/re/golden-gate-build.md` — host 27.2.1 / toolchain

## Truth levels

| Claim | Means |
| --- | --- |
| `sections.json` pct 100 | Sidebar inventory only |
| features `verified` | **Whole** Settings control done: inject/trap + crate + both-way + clients sync. **Forbidden** to leave sibling actions (Export Activity, About sheets, …) unfinished inside the same green card |
| features `unimplemented` | Explicit gap tile (red). Prefer split sibling cards over burying “remains unimplemented” in verified notes |
| features `partial` / `read` / `identified` | Not done — continue RE |
| Golden Gate open | New 27.2 controls or re-verify required |

`scripts/treemap_data.py` **fails** when `state=verified` notes still admit unfinished work (`unimplemented`, handoff surface, still open, …). Split or demote — never green-wash.

## Output

Short table: **next slice**, **blocked**, **27.2 deltas**, **verify owed**.
Then follow `macos-settings-re` for the next control. Update
`docs/AGENT-PROGRESS.md` before claiming a checkpoint.
