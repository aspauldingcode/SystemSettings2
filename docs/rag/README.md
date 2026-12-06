# SystemSettings2 repo RAG

Local evidence retrieval for agents. **Not** Ghidra binary RAG
(`ghidra-vibe-rag`). This index covers what we already proved in-repo.

## Quick use

```bash
python3 tools/ss2-rag/index.py
python3 tools/ss2-rag/search.py 'NSGlassTintAmount'
python3 tools/ss2-rag/search.py 'liquid-glass-tint-amount'
```

MCP: project `.cursor/mcp.json` registers **ss2-rag** (stdio). Tools:
`search`, `search_docs`, `find_feature`, `reindex`.

Index lives at `~/.local/share/ss2-rag/index.sqlite` (outside git).

## Corpus

See `tools/ss2-rag/corpus.toml`. Secrets (`passwd.file`, `.env*`) excluded.

## When to reindex

After editing `docs/re/*`, skills, rules, or `AGENT-PROGRESS.md`.

## Related

| System | Scope |
| --- | --- |
| ss2-rag | Repo docs / features / skills |
| ghidra-vibe-rag | Live Ghidra decomp / playbooks |
| wwn-mcp | Cross-org Wawona stack (optional) |
| macos-settings-re skill | How to reverse a pane |
