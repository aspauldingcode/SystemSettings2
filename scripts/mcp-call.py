#!/usr/bin/env python3
"""Minimal MCP stdio client for GhidraVibe when the host exposes no MCP bridge.

Usage:
  mcp-call.py <server-binary> tools/list
  mcp-call.py <server-binary> call <tool> '<json-args>'

Reads newline-delimited JSON-RPC, prints the JSON result. Server stderr is
forwarded so import errors stay visible. This is RE tooling, not product code.
"""
import json
import os
import queue
import subprocess
import sys
import threading

SERVER = os.path.expanduser(sys.argv[1])
MODE = sys.argv[2] if len(sys.argv) > 2 else 'tools/list'
TOOL = sys.argv[3] if len(sys.argv) > 3 else None
ARGS = json.loads(sys.argv[4]) if len(sys.argv) > 4 else {}

env = dict(os.environ)
env.setdefault('GHIDRA_MCP_URL', 'http://127.0.0.1:8089')

proc = subprocess.Popen([SERVER], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE, text=True, bufsize=1, env=env)
lines = queue.Queue()


def pump(stream, tag):
    for line in stream:
        line = line.rstrip('\n')
        if tag == 'err':
            print('[stderr] ' + line, file=sys.stderr)
        else:
            lines.put(line)


threading.Thread(target=pump, args=(proc.stdout, 'out'), daemon=True).start()
threading.Thread(target=pump, args=(proc.stderr, 'err'), daemon=True).start()
next_id = [0]


def send(method, params=None, notify=False):
    msg = {'jsonrpc': '2.0', 'method': method}
    if params is not None:
        msg['params'] = params
    if not notify:
        next_id[0] += 1
        msg['id'] = next_id[0]
    proc.stdin.write(json.dumps(msg) + '\n')
    proc.stdin.flush()
    return None if notify else next_id[0]


def wait(want_id, timeout=180):
    import time
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            line = lines.get(timeout=1.0)
        except queue.Empty:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            print(line, file=sys.stderr)
            continue
        if msg.get('id') == want_id:
            return msg
    raise TimeoutError(f'no reply for id {want_id}')


try:
    send('initialize', {'protocolVersion': '2024-11-05', 'capabilities': {},
                        'clientInfo': {'name': 'ss2-re', 'version': '0.1'}})
    init = wait(1)
    send('notifications/initialized', {}, notify=True)
    print(json.dumps({'initialize': init.get('result', init)}, indent=2)[:4000], file=sys.stderr)
    if MODE == 'tools/list':
        rid = send('tools/list', {})
        print(json.dumps(wait(rid).get('result'), indent=2))
    elif MODE == 'call':
        rid = send('tools/call', {'name': TOOL, 'arguments': ARGS})
        print(json.dumps(wait(rid).get('result'), indent=2))
    else:
        raise SystemExit('mode must be tools/list or call')
finally:
    proc.terminate()
