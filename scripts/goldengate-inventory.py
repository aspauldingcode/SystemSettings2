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
import os
import re
import signal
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
    # detached session plus a SIGKILL to the whole group keeps the sweep from
    # hanging. `subprocess.run(timeout=)` only kills the direct child, which
    # left `agent-device snapshot` alive on Desktop & Dock.
    process = subprocess.Popen(
        args, cwd=ROOT, text=True, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, stdin=subprocess.DEVNULL,
        start_new_session=True)
    try:
        stdout, stderr = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(os.getpgid(process.pid), signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            process.kill()
        try:
            stdout, stderr = process.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            stdout, stderr = '', ''
        print(f'warning: timeout: {" ".join(args)}', file=sys.stderr, flush=True)
        return Result(stdout or '', stderr or '', 124)
    if check and process.returncode != 0:
        raise subprocess.CalledProcessError(process.returncode, args, stdout, stderr)
    return Result(stdout or '', stderr or '', process.returncode)


def snapshot():
    text = ''
    for attempt in range(2):
        # A pane that blocks the AX bridge must fail fast, not burn 90 s per
        # retry (Desktop & Dock reproduced this on Golden Gate).
        res = run('agent-device', 'snapshot', '-i', '--force-full',
                  '--timeout', '20000',
                  '--platform', PLATFORM, '--session', SESSION)
        text = res.stdout
        if 'App: com.apple.systempreferences' in text:
            return text
        # The helper runner can steal the session after a close/reopen.
        run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
            '--session', SESSION)
        time.sleep(1.5 + attempt)
    return '\n'.join(part for part in (text, res.stderr) if part)


def settings_running():
    return bool(run('pgrep', '-x', 'System Settings').stdout.strip())


def launch():
    if not settings_running():
        run('open', '-a', 'System Settings')
        time.sleep(2.6)
    run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
        '--session', SESSION)
    time.sleep(0.3)


def navigate(url):
    # Route in the already-running app: a URL delivered during launch can be
    # dropped and fall back to General.
    launch()
    run('open', url)
    # Golden Gate can still show the previous pane if the URL lands mid-load.
    time.sleep(2.4)


def relaunch_to(url):
    # Only a relaunch reliably clears a modal/follow-up state, but it costs a
    # fresh launch and a URL-delivery race, so use it as the last resort.
    run('killall', 'System Settings')
    time.sleep(0.5)
    run('open', url)
    time.sleep(2.8)
    launch()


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


# Some panes do not mark a sidebar cell selected (Privacy & Security on Golden
# Gate). A unique content marker is stronger evidence than a missing selection.
# Every marker below was read from a real routed snapshot. A marker test runs
# on the snapshot being saved, so a stale previous-pane capture fails and the
# poll loop keeps waiting. Titles that render as their own text are not listed.
CONTENT_MARKERS = {
    'Browse the web': ('Search engine', 'Search engine:'),
    'Desktop & Dock': ('Stage Manager', 'Mission Control'),
    'Displays': ('Brightness', 'Resolution'),
    'General': ('Manage your overall setup',),
    'Software Update': ('Installed', 'Checking for updates'),
    'Storage': ('Recommendations',),
    'AppleCare & Warranty': ('AppleCare & Warranty',),
    'AirDrop & Handoff': ('AirDrop lets you share',),
    'Date & Time': ('Set time and date automatically',),
    'Language & Region': ('Preferred Languages',),
    'Login Items & Extensions': ('Open at Login',),
    'Sharing': ('Content & Media',),
    'Startup Disk': ('Select the system you want to use to start up',),
    'Time Machine': ('Time Machine backs up',),
    'Device Management': ('Work or School Account', 'Device Management', 'Provisioning'),
    'Transfer or Reset': ('Migration Assistant',),
    'About': ('Serial Number', 'Chip'),
    'Privacy & Security': ('Location Services,', 'Full Disk Access,', 'Camera,'),
    'Touch ID & Password': ('A login password has been set',),
    'Users & Groups': ('Admin', 'Standard'),
    'Internet Accounts': ('Internet Accounts',),
    'Game Center': ('A social gaming service',),
    'iCloud': ('iCloud Drive', 'Saved to iCloud', 'iCloud'),
    'Wallet & Apple Pay': ('Payment Cards',),
    'AutoFill & Passwords': ('All Your Passwords in One Place',),
    'Keyboard': ('Key repeat rate', 'Keyboard navigation'),
    'Headphones': ('Spatial Audio',),
    'Mouse': ('Double-click speed', 'Scrolling speed'),
    'Trackpad': ('Quiet Click',),
    'Game Controllers': ('Game Controller',),
    'CDs & DVDs': ('CDs & DVDs', 'When you insert'),
    'Printers & Scanners': ('Default printer',),
    'Home': ('Home', 'HomeKit'),
}


def pane_routed(title, actual, text=''):
    if actual and (actual in title or title in actual
                   or actual.startswith(title.split('&')[0].strip())):
        return True
    return any(marker in text for marker in CONTENT_MARKERS.get(title, ()))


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
    failures = []
    for item, parent in rows:
        sid = item.get('id')
        title = item.get('title') or sid
        url = item.get('url')
        if not sid or not url or (only and sid not in only):
            continue
        best = None
        attempts = 0
        routed = False
        for attempt in range(3):
            if attempt == 0:
                navigate(url)
            elif attempt == 1:
                run('open', url)
                time.sleep(3.2)
            else:
                relaunch_to(url)
            # Golden Gate often paints the previous pane for a beat after the
            # URL lands. Poll without re-navigating; a re-open can restart the
            # race. A stale capture never satisfies the content marker.
            for _ in range(4):
                text = snapshot()
                attempts += 1
                if 'App: com.apple.systempreferences' not in text or not pane_labels(text):
                    time.sleep(1.2)
                    continue
                actual = selected_label(text)
                if pane_routed(title, actual, text):
                    best = (text, actual, attempts)
                    routed = True
                    break
                if best is None:
                    best = (text, actual, attempts)
                time.sleep(1.4)
            if routed:
                break
        if best is None:
            print(f'{sid:28} FAILED to capture', flush=True)
            failures.append({'id': sid, 'parent': parent, 'title': title,
                             'url': url, 'reason': 'no AX snapshot'})
            continue
        text, actual, attempts = best
        routed = pane_routed(title, actual, text)
        # Only a routed view may own the canonical filename; a duplicated
        # fallback view must never be mistaken for this pane's inventory.
        path = OUT / f'{sid}-ax.txt' if routed else OUT / f'{sid}-unrouted-ax.txt'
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
            'routed': routed,
        }
        results.append(entry)
        if not routed:
            failures.append({'id': sid, 'parent': parent, 'title': title,
                             'url': url, 'reason': f'selected {actual!r}',
                             'snapshot': entry['snapshot']})
        print(f"{sid:28} routed={str(routed):5} selected={actual!r} nodes={len(labels)}", flush=True)

    # Incremental runs must add to the inventory, not replace panes that a
    # narrowed invocation did not revisit.
    previous = {}
    if MANIFEST.exists():
        try:
            previous = json.loads(MANIFEST.read_text())
        except (json.JSONDecodeError, OSError):
            previous = {}
    panes = {p['id']: p for p in previous.get('panes', [])}
    panes.update({p['id']: p for p in results})
    misses = {f['id']: f for f in previous.get('failures', []) if 'id' in f}
    misses.update({f['id']: f for f in failures})
    for sid in panes:
        misses.pop(sid, None)

    manifest = {
        'schema_version': 1,
        'captured': datetime.now(timezone.utc).isoformat(timespec='seconds'),
        'host': {
            'product': run('sw_vers', '-productVersion').stdout.strip(),
            'build': run('sw_vers', '-buildVersion').stdout.strip(),
            'arch': run('uname', '-m').stdout.strip(),
        },
        'method': 'agent-device snapshot of merged host+remote AX tree; no settings mutated',
        'totals': {
            'attempted': len(panes) + len(misses),
            'routed': sum(1 for p in panes.values() if p['routed']),
            'unrouted': sum(1 for p in panes.values() if not p['routed']),
            'failed': len(misses),
        },
        'panes': list(panes.values()),
        'failures': list(misses.values()),
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
    totals = manifest['totals']
    print(f"wrote {MANIFEST.relative_to(ROOT)} — {totals['routed']}/{totals['attempted']} routed")


if __name__ == '__main__':
    main()
