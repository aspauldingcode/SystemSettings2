#!/usr/bin/env python3
"""Build docs/progress.json for the GitHub Pages treemap.

Sources of truth (all tracked in this repo):

* docs/sections.json          section catalog, waves, GG tracking
* docs/re/<id>.features.json  per-section feature inventory + state
* README.md                   PS-xx replacement-acceptance ledger

The page is data-driven, so a checkpoint only has to keep those three ledgers
current; run this script before publishing and the treemap follows.

Usage:
    python3 scripts/treemap_data.py            # write docs/progress.json
    python3 scripts/treemap_data.py --check    # exit 1 if docs/progress.json is stale
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
SECTIONS = DOCS / "sections.json"
README = ROOT / "README.md"
OUT = DOCS / "progress.json"

PS_ROW = re.compile(
    r"^\|\s*\[(PS-\d+)\]\((https?://[^)]+)\)\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|\s*(.*?)\s*\|\s*$"
)

# Canonical order used by the page legend. Anything unknown lands in "other".
STATE_ORDER = [
    "verified",
    "implemented",
    "crate",
    "slint",
    "read",
    "partial",
    "catalogued",
    "identified",
    "observed",
    "unsupported",
    "unimplemented",
]

# A feature marked verified must not still admit open work in notes.
# Split sibling features (or demote to partial/unimplemented) instead of
# burying "Export Activity remains unimplemented" under a green card.
VERIFIED_FORBIDDEN_NOTE = re.compile(
    r"unimplement|"
    r"handoff surface|"
    r"remains (a |an )?(open|unimplemented|handoff|separate crate gap)|"
    r"crate gap|"
    r"still open|"
    r"not yet (proven|implemented|wired)|"
    r"never claim|"
    r"AMFI blocks claim|"
    r"no crate|"
    r"not (in|wired in) crate|"
    r"Catalog-only|"
    r"Wave crate waits|"
    r"does not persist|"
    r"GET identity|"
    r"did not (expose|appear)|"
    r"SET.*timed? out|"
    r"write.*unsupported|"
    r"set of .+ is Unsupported|"
    r"enabling .+ is Unsupported",
    re.I,
)


def load_json(path: Path):
    with path.open(encoding="utf-8") as fh:
        return json.load(fh)


def git(*args: str) -> str:
    try:
        return subprocess.run(
            ["git", *args], cwd=ROOT, capture_output=True, text=True, check=True
        ).stdout.strip()
    except Exception:
        return ""


def parse_ps(readme: str) -> list[dict]:
    items = []
    for line in readme.splitlines():
        m = PS_ROW.match(line)
        if not m:
            continue
        ps_id, url, title, readiness, detail = m.groups()
        marks = [part.strip() for part in readiness.split("/")]
        marks = (marks + ["—", "—", "—"])[:3]
        items.append(
            {
                "id": ps_id,
                "url": url,
                "title": title,
                "readiness": marks,
                # Only an explicit checkmark means this acceptance column has
                # current evidence. P is a partial implementation marker.
                "ready": sum(1 for mark in marks if mark.strip() in {"✓", "✔"}),
                "detail": detail,
            }
        )
    return items


def ledger_honesty_errors(path: Path, features: list[dict]) -> list[str]:
    """Fail closed: verified + gap language in notes = deceptive green tile."""
    errors: list[str] = []
    for feature in features:
        state = str(feature.get("state", "unknown")).lower()
        notes = str(feature.get("notes", ""))
        fid = feature.get("id", "?")
        if state == "verified" and VERIFIED_FORBIDDEN_NOTE.search(notes):
            errors.append(
                f"{path.relative_to(ROOT)} feature `{fid}` is state=verified "
                f"but notes still admit unfinished work — demote to partial/"
                f"unimplemented or split a sibling feature"
            )
        if state == "verified" and "unimplemented" in notes.lower():
            errors.append(
                f"{path.relative_to(ROOT)} feature `{fid}` says unimplemented "
                f"while verified"
            )
    return errors


def section_payload(section: dict) -> dict:
    path = DOCS / "re" / f"{section['id']}.features.json"
    features = []
    counts: dict[str, int] = {}
    if path.exists():
        data = load_json(path)
        for feature in data.get("features", []):
            state = str(feature.get("state", "unknown")).lower()
            counts[state] = counts.get(state, 0) + 1
            features.append(
                {
                    "id": feature.get("id", ""),
                    "label": feature.get("label", ""),
                    "kind": feature.get("kind", ""),
                    "state": state,
                    "notes": feature.get("notes", ""),
                    "store": feature.get("store", ""),
                    "sources": feature.get("sources", []),
                }
            )
    total = len(features)
    investigated_states = {"verified", "implemented", "crate", "slint", "read", "partial"}
    investigated_count = sum(counts.get(state, 0) for state in investigated_states)
    verified_count = counts.get("verified", 0)
    return {
        "id": section["id"],
        "title": section.get("title", section["id"]),
        "group": section.get("group", "other"),
        "wave": section.get("wave"),
        "kind": section.get("kind", ""),
        "status": section.get("status", ""),
        "pct": section.get("pct"),
        "notes": section.get("notes", ""),
        "github": section.get("github", {}),
        "gg": section.get("golden_gate_tracking"),
        "feature_count": total,
        "counts": counts,
        "reversed_count": investigated_count,  # compatibility for existing consumers
        "reversed_share": round(investigated_count / total, 3) if total else 0.0,
        "investigated_count": investigated_count,
        "verified_count": verified_count,
        "features": features,
    }


def build() -> dict:
    catalog = load_json(SECTIONS)
    sections = [section_payload(section) for section in catalog.get("sections", [])]
    ps_items = parse_ps(README.read_text(encoding="utf-8"))

    state_totals: dict[str, int] = {}
    for section in sections:
        for state, count in section["counts"].items():
            state_totals[state] = state_totals.get(state, 0) + count

    ready = sum(1 for item in ps_items if item["ready"] == 3)
    partial_ready = sum(1 for item in ps_items if 0 < item["ready"] < 3)

    remote = git("remote", "get-url", "origin")
    repo_url = remote[:-4] if remote.endswith(".git") else remote

    # The payload is a pure function of the tracked ledgers: no clock, no HEAD
    # sha. That keeps --check exact (it fails only when a ledger changed) and
    # makes the published data reproducible from any checkout.
    return {
        "repo": repo_url,
        "pages_url": "https://aspauldingcode.github.io/systemsettings2-progress/",
        "host": catalog.get("host", {}),
        "waves": catalog.get("waves", []),
        "definition_of_done": catalog.get("definition_of_done", []),
        "totals": {
            "sections": len(sections),
            "features": sum(section["feature_count"] for section in sections),
            "states": state_totals,
            "ps_items": len(ps_items),
            "ps_ready": ready,
            "ps_partial": partial_ready,
        },
        "sections": sections,
        "ps": ps_items,
    }


def collect_honesty_errors() -> list[str]:
    errors: list[str] = []
    for path in sorted((DOCS / "re").glob("*.features.json")):
        data = load_json(path)
        errors.extend(ledger_honesty_errors(path, data.get("features", [])))
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    honesty = collect_honesty_errors()
    if honesty:
        print("ledger honesty failed (verified must not hide unfinished work):", file=sys.stderr)
        for err in honesty:
            print(f"  - {err}", file=sys.stderr)
        return 2

    payload = build()
    text = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"

    if args.check:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != text:
            print(f"{OUT.relative_to(ROOT)} is stale; run scripts/treemap_data.py", file=sys.stderr)
            return 1
        print(f"{OUT.relative_to(ROOT)} is current")
        return 0

    OUT.write_text(text, encoding="utf-8")
    print(
        f"wrote {OUT.relative_to(ROOT)}: "
        f"{payload['totals']['sections']} sections, "
        f"{payload['totals']['features']} features, "
        f"{payload['totals']['ps_items']} PS items"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
