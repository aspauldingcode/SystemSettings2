---
name: ss2-repo-rag
description: >
  Index and query the SystemSettings2 evidence corpus (docs, skills, rules,
  feature JSON) via the ss2-rag MCP or local FTS tools. Use before guessing
  store keys, section status, or prior traps; after writing new RE notes;
  when the user mentions RAG or repo memory.
---

# SS2 repo RAG

## Tools

| Path | When |
| --- | --- |
| MCP namespace `ss2-rag` | Preferred — `search`, `search_docs`, `find_feature`, `reindex` |
| `python3 tools/ss2-rag/search.py "query"` | MCP down |
| `python3 tools/ss2-rag/index.py` | After large doc/skill edits |
| `rg` under `docs/re/` | Last resort |

## Corpus

Defined in `tools/ss2-rag/corpus.toml`. Includes `docs/`, root agent guides,
skills, rules, feature JSON. Excludes `passwd.file`, `.env*`, `target/`,
binaries, view-dump blobs.

## Workflow

1. Query before RE implement or “is X done?”.
2. Cite returned paths in notes.
3. Reindex when you add/change evidence files this session.
4. Keep Ghidra binary RAG on `ghidra-vibe-rag` — do not mix scopes.
