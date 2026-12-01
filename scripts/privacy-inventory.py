#!/usr/bin/env python3
"""Capture Golden Gate Privacy & Security category views.

Opens the Privacy & Security pane, clicks one navigation row at a time, and
records the merged host+remote AX tree of each category view. This is
inventory evidence only: it never flips a switch, approves a prompt, adds or
removes a client.

Outputs:
  artifacts/goldengate-inventory/privacy-ax.txt            base pane
  artifacts/goldengate-inventory/privacy-<slug>-ax.txt     category view
  docs/re/privacy-inventory.json                           manifest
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
MANIFEST = ROOT / 'docs/re/privacy-inventory.json'
SESSION = 'ss2-privacy'
PLATFORM = 'macos'
URL = 'x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension'
TITLE = 'Privacy & Security'

# English rows from the Golden Gate SecurityPrivacyExtension resources.
# Only navigation rows belong here; never a switch or action button.
ROWS = [
    'Location Services',
    'Contacts',
    'Calendars',
    'Reminders',
    'Photos',
    'Bluetooth',
    'Local Network',
    'Microphone',
    'Camera',
    'Motion & Fitness',
    'Home',
    'Speech Recognition',
    'Media & Apple Music',
    'Files & Folders',
    'Full Disk Access',
    'Focus',
    'Accessibility',
    'Input Monitoring',
    'Remote Desktop',
    'Screen & System Audio Recording',
    'Passkeys Access for Web Browsers',
    'Automation',
    'App Management',
    'Developer Tools',
    'Paste from Other Apps',
    'Analytics & Improvements',
    'Apple Advertising',
    'Location Access Report',
    'Allow applications from',
    'FileVault',
    'Lockdown Mode',
    'Sensitive Content Warning',
    'Accessories',
    'Background Security Improvements',
    'System Extensions',
    'Profiles',
    'Apple Intelligence Report',
    'Advanced…',
    'Privacy Indicators',
]


class Result:
    def __init__(self, stdout='', stderr='', returncode=0):
        self.stdout, self.stderr, self.returncode = stdout, stderr, returncode


def run(*args, timeout=90):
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
    return Result(stdout or '', stderr or '', process.returncode)


def snapshot():
    text = ''
    for attempt in range(4):
        res = run('agent-device', 'snapshot', '-i', '--force-full',
                  '--timeout', '25000',
                  '--platform', PLATFORM, '--session', SESSION)
        text = res.stdout
        if 'App: com.apple.systempreferences' in text:
            return text
        run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
            '--session', SESSION)
        time.sleep(1.4 + attempt)
    return '\n'.join(part for part in (text, res.stderr) if part)


def launch():
    if not run('pgrep', '-x', 'System Settings').stdout.strip():
        run('open', '-a', 'System Settings')
        time.sleep(2.6)
    run('agent-device', 'open', 'System Settings', '--platform', PLATFORM,
        '--session', SESSION)
    time.sleep(0.3)


def scroll_top():
    run('agent-device', 'scroll', 'top', '1', '--platform', PLATFORM,
        '--session', SESSION)
    time.sleep(0.3)


def base_view():
    launch()
    run('open', URL)
    time.sleep(1.9)
    scroll_top()
    return snapshot()


def content(text):
    lines = text.splitlines()
    start = 0
    # The content scroll-area is titled "Privacy" while the sidebar cell is
    # "Privacy & Security"; do not require the long title.
    for i, line in enumerate(lines):
        if '[scroll-area]' in line and ('"Privacy"' in line or f'"{TITLE}"' in line):
            start = i
    return lines[start:]


def label_matches(actual, label):
    # Golden Gate folds counts into the row label: "Camera, 2",
    # "Files & Folders, 11 apps", "Reminders, None".
    return (actual == label or actual.startswith(label + ',')
            or actual.startswith(label + ' '))


def row_ref(text, label):
    best = None
    for line in content(text):
        m = re.match(r'\s*(@e\d+)\s+\[([a-z-]+)(?:\([^)]*\))?\]\s+"(.*?)"', line)
        if not m or not label_matches(m.group(3), label):
            continue
        role, ref = m.group(2), m.group(1)
        if role == 'cell':
            return ref, role
        if role == 'button' and best is None:
            best = (ref, role)
    return best if best else (None, None)


def pane_labels(text):
    labels = []
    for line in text.splitlines():
        m = re.match(r'\s*@e\d+\s+\[([a-z-]+)(?:\([^)]*\))?\]\s+"(.*?)"', line)
        if m:
            labels.append((m.group(1), m.group(2)))
    return labels


def slug(label):
    return re.sub(r'[^a-z0-9]+', '-', label.lower()).strip('-')


def back_to_base():
    run('agent-device', 'back', '--in-app', '--platform', PLATFORM,
        '--session', SESSION)
    time.sleep(0.6)
    run('open', URL)
    time.sleep(1.6)
    scroll_top()
    return snapshot()


def main():
    only = set(sys.argv[1:]) or None
    OUT.mkdir(parents=True, exist_ok=True)
    base = base_view()
    (OUT / 'privacy-ax.txt').write_text(base, encoding='utf-8')
    if 'App: com.apple.systempreferences' not in base:
        print('FAILED to open Privacy & Security', flush=True)
        return 1

    results = []
    failures = []
    for label in ROWS:
        if only and label not in only:
            continue
        ref, role = row_ref(base, label)
        if not ref:
            # Rows below the fold are absent from the top snapshot. Walk down
            # one page at a time; `scroll down 5` once skipped mid-list rows.
            for _ in range(8):
                run('agent-device', 'scroll', 'down', '1', '--platform', PLATFORM,
                    '--session', SESSION)
                time.sleep(0.6)
                base = snapshot()
                ref, role = row_ref(base, label)
                if ref:
                    break
        if not ref:
            failures.append({'label': label, 'reason': 'row not present in base view'})
            print(f'{label:38} MISSING', flush=True)
            base = back_to_base()
            continue
        run('agent-device', 'click', ref, '--platform', PLATFORM,
            '--session', SESSION)
        # Detail views can take longer than the base pane to swap in.
        text = base
        for _ in range(4):
            time.sleep(1.0)
            text = snapshot()
            if text != base:
                break
        if text == base:
            failures.append({'label': label, 'reason': 'click did not change the view'})
            print(f'{label:38} NO CHANGE ({role} {ref})', flush=True)
            base = back_to_base()
            continue
        path = OUT / f'privacy-{slug(label)}-ax.txt'
        path.write_text(text, encoding='utf-8')
        labels = pane_labels(text)
        roles = {}
        for item_role, _ in labels:
            roles[item_role] = roles.get(item_role, 0) + 1
        entry = {
            'label': label,
            'ref': ref,
            'role': role,
            'snapshot': str(path.relative_to(ROOT)),
            'nodes': len(labels),
            'roles': roles,
            'switches': sum(1 for item_role, _ in labels if item_role == 'switch'),
            'has_add': any(item in ('Add', 'Add…') for _, item in labels),
            'has_back': any(item in ('Back', 'Privacy & Security') for _, item in labels),
        }
        results.append(entry)
        print(f"{label:38} nodes={len(labels):3} switches={entry['switches']} add={entry['has_add']}", flush=True)
        base = back_to_base()

    manifest = {
        'schema_version': 1,
        'captured': datetime.now(timezone.utc).isoformat(timespec='seconds'),
        'host': {
            'product': run('sw_vers', '-productVersion').stdout.strip(),
            'build': run('sw_vers', '-buildVersion').stdout.strip(),
            'arch': run('uname', '-m').stdout.strip(),
        },
        'method': 'agent-device navigation snapshots of the merged host+remote AX tree; no setting mutated',
        'base': {'snapshot': 'artifacts/goldengate-inventory/privacy-ax.txt',
                 'nodes': len(pane_labels(base))},
        'totals': {'attempted': len(results) + len(failures),
                   'captured': len(results), 'missing': len(failures)},
        'views': results,
        'failures': failures,
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
    print(f"wrote {MANIFEST.relative_to(ROOT)} — {len(results)}/{manifest['totals']['attempted']} captured")
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
