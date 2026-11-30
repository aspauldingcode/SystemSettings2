#!/usr/bin/env python3
"""Capture Golden Gate per-pane AX inventory through agent-device.

Reads docs/sections.json (legacy x-apple.systempreferences URLs still route on
Golden Gate), opens each pane, snapshots the merged host+remote AX tree, and
records what actually appeared. This is inventory evidence only: it never
mutates a setting.

Outputs:
  artifacts/goldengate-inventory/<id>-ax.txt   raw snapshot
  docs/re/goldengate-inventory.json            manifest + per-pane result
"""
import json
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'artifacts/goldengate-inventory'
MANIFEST = ROOT / 'docs/re/goldengate-inventory.json'
SESSION = 'ss2-goldengate'
PLATFORM = 'macos'


class Result:
    def __init__(self, stdout='', stderr='', returncode=0):
        self.stdout, self.stderr, self.returncode = stdout, stderr, returncode


def run(*args, check=False, timeout=90):
    # agent-device can leave a runner/daemon holding the inherited pipe; a
    # detached session plus a hard timeout keeps the sweep from hanging.
    try:
        return subprocess.run(args, cwd=ROOT, text=True, capture_output=True,
                              check=check, timeout=timeout, stdin=subprocess.DEVNULL,
                              start_new_session=True)
    except subprocess.TimeoutExpired:
        print(f'warning: timeout: {" ".join(args)}', file=sys.stderr, flush=True)
        return Result()


def snapshot(path):
    for attempt in range(4):
        res = run('agent-device', 'snapshot', '-i', '--force-full',
                  '--platform', PLATFORM, '--session', SESSION)
        text = res.stdout
        if 'App: com.apple.systempreferences' in text:
            path.write_text(text, encoding='utf-8')
            return text
        # The helper runner can steal the session after a close/reopen.
        run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
            '--session', SESSION)
        time.sleep(1.5 + attempt)
    path.write_text(res.stdout + '\n' + res.stderr, encoding='utf-8')
    return res.stdout


def quit_settings():
    # Faster and more deterministic than an AppleScript quit; Settings has no
    # unsaved pane state, and every pane is opened from a clean launch.
    run('killall', 'System Settings')
    time.sleep(0.4)


def open_pane(url):
    # A follow-up or sheet can leave Settings unable to retarget by URL; a
    # relaunch is the only state reset that always returns to pane routing.
    quit_settings()
    run('open', url)
    time.sleep(2.4)
    run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
        '--session', SESSION)
    time.sleep(0.4)


def selected_label(text):
    for line in text.splitlines():
        if '[selected]' in line and re.search(r'\[(cell|button|element)[^\]]*\]', line):
            m = re.search(r'"(.*)"\s*\[selected\]', line)
            if m:
                return m.group(1)
    return None


def pane_labels(text):
    labels = []
    for line in text.splitlines():
        m = re.match(r'\s*@e\d+\s+\[([a-z-]+)(?:\([^)]*\))?\]\s+"(.*?)"', line)
        if m:
            labels.append((m.group(1), m.group(2)))
    return labels


def pane_routed(title, actual):
    if not actual:
        return False
    return (actual in title or title in actual
            or actual.startswith(title.split('&')[0].strip()))


def flatten(sections):
    rows = []
    for section in sections:
        rows.append((section, None))
        for child in section.get('children') or []:
            rows.append((child, section['id']))
    return rows


def main():
    data = json.loads((ROOT / 'docs/sections.json').read_text())
    rows = flatten(data['sections'])
    only = sys.argv[1:] or None
    OUT.mkdir(parents=True, exist_ok=True)

    # Never close: the next open can attach to the Agent Device Runner helper.
    run('agent-device', 'open', 'System Settings', '--platform', PLATFORM, '--session', SESSION)
    time.sleep(2.0)

    results = []
    for item, parent in rows:
        sid = item.get('id')
        title = item.get('title') or sid
        url = item.get('url')
        if not sid or not url or (only and sid not in only):
            continue
        path = OUT / f'{sid}-ax.txt'
        best = None
        for attempt in range(2):
            open_pane(url)
            text = snapshot(path)
            if 'App: com.apple.systempreferences' not in text or not pane_labels(text):
                continue
            actual = selected_label(text)
            if best is None or pane_routed(title, actual):
                best = (text, actual, attempt + 1)
            if pane_routed(title, actual):
                break
        text, actual, attempts = best
        path.write_text(text, encoding='utf-8')
        labels = pane_labels(text)
        roles = {}
        for role, _ in labels:
            roles[role] = roles.get(role, 0) + 1
        entry = {
            'id': sid,
            'parent': parent,
            'title': title,
            'url': url,
            'snapshot': str(path.relative_to(ROOT)),
            'nodes': len(labels),
            'roles': roles,
            'selected': actual,
            'attempts': attempts,
            'routed': pane_routed(title, actual),
        }
        results.append(entry)
        print(f"{sid:28} routed={str(entry['routed']):5} selected={actual!r} nodes={len(labels)}", flush=True)

    manifest = {
        'schema_version': 1,
        'captured': datetime.now(timezone.utc).isoformat(timespec='seconds'),
        'host': {
            'product': run('sw_vers', '-productVersion').stdout.strip(),
            'build': run('sw_vers', '-buildVersion').stdout.strip(),
            'arch': run('uname', '-m').stdout.strip(),
        },
        'method': 'agent-device snapshot of merged host+remote AX tree; no settings mutated',
        'panes': results,
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
    routed = sum(1 for r in results if r['routed'])
    print(f'wrote {MANIFEST.relative_to(ROOT)} — {routed}/{len(results)} routed')


if __name__ == '__main__':
    main()
