#!/usr/bin/env python3
"""Minimal stdio MCP server for SystemSettings2 repo RAG (FTS)."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEARCH = Path(__file__).with_name("search.py")
INDEX = Path(__file__).with_name("index.py")


def respond(msg_id, result=None, error=None):
    payload = {"jsonrpc": "2.0", "id": msg_id}
    if error is not None:
        payload["error"] = error
    else:
        payload["result"] = result
    sys.stdout.write(json.dumps(payload) + "\n")
    sys.stdout.flush()


def tool_list():
    return {
        "tools": [
            {
                "name": "search",
                "description": "Full-text search SystemSettings2 docs, RE notes, skills, rules.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "limit": {"type": "integer", "default": 8},
                    },
                    "required": ["query"],
                },
            },
            {
                "name": "search_docs",
                "description": "Alias of search scoped to evidence docs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "limit": {"type": "integer", "default": 8},
                    },
                    "required": ["query"],
                },
            },
            {
                "name": "find_feature",
                "description": "Find a feature id / label in docs/re/*.features.json via FTS.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "limit": {"type": "integer", "default": 8},
                    },
                    "required": ["query"],
                },
            },
            {
                "name": "reindex",
                "description": "Rebuild the local FTS index from corpus.toml.",
                "inputSchema": {"type": "object", "properties": {}},
            },
        ]
    }


def run_search(query: str, limit: int = 8) -> str:
    proc = subprocess.run(
        [sys.executable, str(SEARCH), query, "--limit", str(limit)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
    )
    out = (proc.stdout or "") + (proc.stderr or "")
    return out.strip() or "(no hits)"


def handle_tool(name: str, args: dict) -> str:
    if name in {"search", "search_docs", "find_feature"}:
        return run_search(args.get("query", ""), int(args.get("limit", 8)))
    if name == "reindex":
        proc = subprocess.run(
            [sys.executable, str(INDEX)],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
        )
        return ((proc.stdout or "") + (proc.stderr or "")).strip()
    return f"unknown tool {name}"


def main() -> int:
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        method = msg.get("method")
        msg_id = msg.get("id")
        if method == "initialize":
            respond(
                msg_id,
                {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "ss2-rag", "version": "0.1.0"},
                },
            )
        elif method == "notifications/initialized":
            continue
        elif method == "tools/list":
            respond(msg_id, tool_list())
        elif method == "tools/call":
            params = msg.get("params") or {}
            name = params.get("name")
            arguments = params.get("arguments") or {}
            text = handle_tool(name, arguments)
            respond(
                msg_id,
                {"content": [{"type": "text", "text": text}]},
            )
        elif method == "ping":
            respond(msg_id, {})
        elif msg_id is not None:
            respond(msg_id, error={"code": -32601, "message": f"unknown method {method}"})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
