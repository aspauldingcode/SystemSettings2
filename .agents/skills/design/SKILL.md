---
name: design
description: Design or review the System Settings 2 Slint prototype, design tokens, diagrams, and project visuals while preserving the repo's explicit prototype constraints. Use when the user asks to design, polish, or evaluate this project's visual surfaces.
---

# System Settings 2 design

Keep project design work inside the product's defined scope: a Rust-backed settings engine with a Slint prototype. This is not a request to reproduce or restyle Apple's System Settings chrome.

## Before designing

- Read `.cursor/rules/slint-proto.mdc`, `.cursor/rules/readability.mdc`, and `.cursor/rules/clients-sync.mdc` for Slint work.
- Confirm the crate already exposes the setting before adding a row. Slint presents crate-owned keys and tokens; it does not invent behavior or sample values.
- Use live Settings English labels and crate public tokens (`on` / `off`, or named kebab-case choices).

## Project visual constraints

- Preserve the existing acid-yellow, black, cream, and monospace visual language.
- Keep the one-window master/detail navigation and Back affordance.
- Keep the proto narrow and functional. Do not add Apple chrome, SwiftUI, AppKit UI, or speculative pages.
- Use the existing Slint patterns unless the crate surface requires a structural change.
- For static diagrams, prefer Mermaid in project documentation. Add generated assets only when the requested deliverable needs them.

## Review

Check alignment, grouping, hierarchy, text legibility, keyboard access, and responsive behavior within the existing prototype. Report concrete issues with file and line references. Do not claim a setting is implemented based on appearance alone; implementation evidence belongs in `docs/re/` and the feature ledger.
