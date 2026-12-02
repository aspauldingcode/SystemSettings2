---
name: loop
description: Continue System Settings 2 section work through evidence, Rust implementation, client sync, acceptance records, and a published checkpoint. Use when the user says continue, asks to work a section to completion, or invokes /loop.
---

# System Settings 2 work loop

Use this skill to keep a repo task moving until its stated outcome is complete. “Continue” means resume the current work from the working tree and records, not restart or discard it.

## Establish the current slice

1. Read `AGENTS.md`, `.cursor/rules/`, `docs/ROADMAP.md`, `docs/RE-WORKFLOW.md`, `docs/re/QUEUE.md`, and the relevant feature/evidence records.
2. Inspect `git status`, recent history, and the existing diff before editing. Preserve unrelated in-progress work and artifacts.
3. Follow the active wave and acceptance issue. Cataloging later waves does not authorize implementing them ahead of the current wave.
4. For System Settings reverse engineering, follow `.agents/skills/macos-settings-re/SKILL.md` before inspecting a pane, control, sheet, or store.

## Work to evidence

- Track the slice from inventory through the actual store, Rust API, and required client surfaces.
- Keep evidence, implementation, and status aligned. Record unresolved behavior as open or blocked; do not convert a lead into proof.
- Keep changes small enough to review and preserve prior work when a probe fails.
- Do not claim completion while required evidence, acceptance, or client synchronization remains.

## Checkpoint and publish

At each meaningful checkpoint, update the README completion dashboard and relevant feature/evidence records. Review the full working tree, then commit and push all repository changes as required by `AGENTS.md`. Resolve push conflicts without discarding remote work. After pushing, verify the working tree is clean and local HEAD matches upstream.

When an external dependency or user action is required, finish independent work, leave the precise remaining step recorded, and report the blocker. Otherwise continue the loop until the requested slice is complete.
