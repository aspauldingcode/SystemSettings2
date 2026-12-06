#!/usr/bin/env python3
"""Query the local SS2 FTS index. Usage: search.py <query> [--limit N]"""

from __future__ import annotations

import argparse
import sqlite3
import sys
from pathlib import Path

DB = Path.home() / ".local/share/ss2-rag/index.sqlite"


def search(query: str, limit: int = 8) -> list[tuple[str, str, str]]:
    if not DB.exists():
        raise SystemExit(f"missing index {DB}; run: python3 tools/ss2-rag/index.py")
    con = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
    # Quote each token so dots / hyphens are not FTS operators.
    raw = [t for t in query.replace('"', " ").split() if t]
    if not raw:
        return []
    terms = " ".join('"' + t.replace('"', "") + '"' for t in raw)
    rows = con.execute(
        """
        SELECT path, title, snippet(docs, 2, '>>>', '<<<', '…', 18) AS snip
        FROM docs
        WHERE docs MATCH ?
        ORDER BY rank
        LIMIT ?
        """,
        (terms, limit),
    ).fetchall()
    return [(r[0], r[1], r[2]) for r in rows]


def main() -> int:
    ap = argparse.ArgumentParser(description="Search SystemSettings2 evidence corpus")
    ap.add_argument("query", nargs="+")
    ap.add_argument("--limit", type=int, default=8)
    args = ap.parse_args()
    q = " ".join(args.query)
    try:
        hits = search(q, args.limit)
    except SystemExit as exc:
        print(exc, file=sys.stderr)
        return 2
    if not hits:
        print("no hits")
        return 1
    for path, title, snip in hits:
        print(f"## {path} ({title})")
        print(snip.replace("\n", " "))
        print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
