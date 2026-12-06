#!/usr/bin/env python3
"""Build a local FTS5 index over the SystemSettings2 evidence corpus."""

from __future__ import annotations

import hashlib
import sqlite3
import sys
from pathlib import Path

try:
    import tomllib
except ImportError:  # py<3.11
    import tomli as tomllib  # type: ignore

ROOT = Path(__file__).resolve().parents[2]
DATA = Path.home() / ".local/share/ss2-rag"
DB = DATA / "index.sqlite"
CORPUS = Path(__file__).with_name("corpus.toml")


def load_corpus() -> tuple[list[str], list[str]]:
    data = tomllib.loads(CORPUS.read_text())
    includes = [row["glob"] for row in data.get("include", [])]
    excludes = [row["glob"] for row in data.get("exclude", [])]
    return includes, excludes


def matched_files(includes: list[str], excludes: list[str]) -> list[Path]:
    found: set[Path] = set()
    for pattern in includes:
        found.update(ROOT.glob(pattern))
    out: list[Path] = []
    for path in sorted(found):
        if not path.is_file():
            continue
        rel = path.relative_to(ROOT).as_posix()
        skip = False
        for pattern in excludes:
            if path.match(pattern) or Path(rel).match(pattern):
                skip = True
                break
            # also match basename secrets
            if path.name in {"passwd.file", ".env"} or path.name.startswith(".env."):
                skip = True
                break
        if skip:
            continue
        if path.stat().st_size > 2_000_000:
            continue
        out.append(path)
    return out


def chunk_text(text: str, max_chars: int = 1800) -> list[str]:
    paras = [p.strip() for p in text.split("\n\n") if p.strip()]
    if not paras:
        return []
    chunks: list[str] = []
    buf = ""
    for p in paras:
        if len(buf) + len(p) + 2 <= max_chars:
            buf = f"{buf}\n\n{p}" if buf else p
        else:
            if buf:
                chunks.append(buf)
            if len(p) <= max_chars:
                buf = p
            else:
                for i in range(0, len(p), max_chars):
                    chunks.append(p[i : i + max_chars])
                buf = ""
    if buf:
        chunks.append(buf)
    return chunks


def main() -> int:
    includes, excludes = load_corpus()
    files = matched_files(includes, excludes)
    DATA.mkdir(parents=True, exist_ok=True)
    if DB.exists():
        DB.unlink()
    con = sqlite3.connect(DB)
    con.execute(
        """
        CREATE VIRTUAL TABLE docs USING fts5(
            path,
            title,
            body,
            tokenize='porter unicode61'
        );
        """
    )
    n_chunks = 0
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            print(f"skip {rel}: {exc}", file=sys.stderr)
            continue
        title = path.stem
        for chunk in chunk_text(text):
            con.execute(
                "INSERT INTO docs(path, title, body) VALUES (?, ?, ?)",
                (rel, title, chunk),
            )
            n_chunks += 1
    con.commit()
    digest = hashlib.sha256(str(sorted(p.relative_to(ROOT).as_posix() for p in files)).encode()).hexdigest()[:12]
    meta = DATA / "meta.txt"
    meta.write_text(f"files={len(files)}\nchunks={n_chunks}\ndigest={digest}\nroot={ROOT}\n")
    print(f"indexed files={len(files)} chunks={n_chunks} db={DB}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
