#!/usr/bin/env python3
"""Capture Privacy & Security category views through the native AX API.

This is read-only inventory: it presses navigation rows and never presses a
switch, approval, Add, Remove, or other setting action. Account/app names and
grant-state values are redacted before snapshots are written.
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
MANIFEST = ROOT / 'docs/re/privacy-inventory.json'
AX_NAV = ROOT / 'scripts/ax-nav.py'
URL = 'x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension'
ROWS = [
    'Location Services', 'Contacts', 'Calendars', 'Reminders', 'Photos',
    'Bluetooth', 'Local Network', 'Microphone', 'Camera', 'Motion & Fitness',
    'Home', 'Speech Recognition', 'Media & Apple Music', 'Files & Folders',
    'Full Disk Access', 'Focus', 'Accessibility', 'Input Monitoring',
    'Remote Desktop', 'Screen & System Audio Recording',
    'Passkeys Access for Web Browsers', 'Automation', 'App Management',
    'Developer Tools', 'Paste from Other Apps', 'Analytics & Improvements',
    'Apple Advertising', 'Location Access Report', 'FileVault', 'Lockdown Mode',
    'Sensitive Content Warning', 'Accessories',
    'Background Security Improvements', 'System Extensions', 'Profiles',
    'Apple Intelligence Report', 'Advanced…', 'Privacy Indicators',
    'Blocked Contacts', 'Device Control and Data Access',
]


def ax_snapshot(press=None):
    command = [sys.executable, str(AX_NAV), '--json', '--timeout', '5']
    if press:
        command += ['--press', press]
    result = subprocess.run(command, cwd=ROOT, capture_output=True,
                            text=True, timeout=25)
    if result.returncode:
        reason = result.stderr.strip() or result.stdout.strip()
        raise RuntimeError(f'AX navigation {press!r} failed: {reason}')
    if press and subprocess.run(['pgrep', '-x', 'SecurityAgent'],
                                capture_output=True).returncode == 0:
        raise RuntimeError('SecurityAgent appeared; stopped for supervised handling')
    nodes = json.loads(result.stdout)
    # System Settings briefly returns only its application node while a remote
    # pane switches. Re-read the tree without repeating the navigation action.
    for _ in range(8):
        if len(nodes) > 1:
            return nodes
        time.sleep(0.6)
        retry = subprocess.run([sys.executable, str(AX_NAV), '--json', '--timeout', '5'],
                               cwd=ROOT, capture_output=True, text=True, timeout=25)
        if retry.returncode:
            continue
        nodes = json.loads(retry.stdout)
    return nodes


def wait_for_base():
    nodes = []
    for _ in range(8):
        nodes = ax_snapshot()
        if any(node.get('AXValue') == 'Privacy' for node in nodes):
            return nodes
        time.sleep(0.6)
    return nodes


def label(node):
    for key in ('AXTitle', 'AXDescription', 'AXValue', 'AXIdentifier'):
        value = node.get(key)
        if isinstance(value, str) and value:
            return value
    return ''


def matches(actual, wanted):
    return actual == wanted or actual.startswith(wanted + ',') or actual.startswith(wanted + ' ')


def visible_rows(nodes):
    found = set()
    for node in nodes:
        if node.get('role') != 'AXButton' or 'AXPress' not in node.get('actions', []):
            continue
        identifier = node.get('AXIdentifier', '')
        if identifier.startswith('com.apple.settings.'):
            continue  # Sidebar items are not Privacy category rows.
        actual = label(node)
        for wanted in ROWS:
            if matches(actual, wanted):
                found.add(wanted)
                break
    return frozenset(found)


def sanitize(nodes):
    """Redact host identity and grants while preserving pane structure."""
    out = []
    for original in nodes:
        node = dict(original)
        identifier = node.get('AXIdentifier', '')
        if identifier.startswith('com.apple.systempreferences.AppleIDSettings'):
            if 'AXDescription' in node:
                node['AXDescription'] = '<account>, Apple Account'
        elif '_Navigator' in identifier:
            node['AXIdentifier'] = identifier.split(',', 1)[0]
            if 'AXDescription' in node and ',' in node['AXDescription']:
                node['AXDescription'] = node['AXDescription'].split(',', 1)[0] + ', <count>'
        elif node.get('role') == 'AXHeading':
            for key in ('AXValue', 'AXTitle', 'AXDescription'):
                if key in node:
                    node[key] = '<app>'
            if 'AXIdentifier' in node:
                node['AXIdentifier'] = '<app>'
        elif identifier.endswith('_Title'):
            node['AXIdentifier'] = '<app>_Title'
            for key in ('AXValue', 'AXTitle', 'AXDescription'):
                if key in node:
                    node[key] = '<app>'
        elif identifier.endswith('_Toggle'):
            node['AXIdentifier'] = '<app>_Toggle'
        if node.get('role') in ('AXCheckBox', 'AXSwitch') and 'AXValue' in node:
            node['AXValue'] = '<state>'
        if node.get('role') == 'AXStaticText' and node.get('AXValue') in (
                'Full Access', 'Limited Access', 'Add Only', 'No Access', 'On', 'Off'):
            node['AXValue'] = '<state>'
        if node.get('role') == 'AXPopUpButton' and 'AXValue' in node:
            node['AXValue'] = '<state>'
        description = node.get('AXDescription', '')
        for title in ('FileVault', 'Lockdown Mode', 'Sensitive Content Warning',
                      'Apple Intelligence Report', 'Accessories'):
            if description.startswith(title + ','):
                node['AXDescription'] = title + ', <state>'
                break
        out.append(node)
    return out


def render(nodes):
    lines = []
    for entry in nodes:
        fields = [f'{key}={value}' for key, value in entry.items()
                  if key != 'depth' and key != 'actions']
        if 'actions' in entry:
            fields.append('actions=' + ','.join(entry['actions']))
        lines.append('  ' * entry.get('depth', 0) + ' | '.join(fields))
    lines.append(f'# ax_nodes={len(nodes)}')
    return '\n'.join(lines) + '\n'


def slug(value):
    return re.sub(r'[^a-z0-9]+', '-', value.lower()).strip('-')


def write_snapshot(path, nodes):
    path.write_text(render(sanitize(nodes)), encoding='utf-8')


def write_manifest(results, failures, base, pending):
    def command(*args):
        return subprocess.run(args, check=True, capture_output=True,
                              text=True).stdout.strip()

    manifest = {
        'schema_version': 1,
        'captured': datetime.now(timezone.utc).isoformat(timespec='seconds'),
        'host': {'product': command('sw_vers', '-productVersion'),
                 'build': command('sw_vers', '-buildVersion'),
                 'arch': command('uname', '-m')},
        'method': 'native AXUIElement navigation snapshots; no setting actions; account/app names and grant-state values redacted',
        'base': {'snapshot': 'artifacts/goldengate-inventory/privacy-ax.txt',
                 'nodes': len(base), 'content_rows': len(visible_rows(base)),
                 'non_navigation_controls': ['Allow applications from']},
        'totals': {'attempted': len(results) + len(failures),
                   'captured': len(results), 'missing': len(failures),
                   'pending': len(pending)},
        'views': results,
        'failures': failures,
        'pending': pending,
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n',
                        encoding='utf-8')


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(['open', '-a', 'System Settings', URL], check=True)
    time.sleep(1.5)
    try:
        base = ax_snapshot()
        if not any(node.get('AXValue') == 'Privacy' for node in base):
            # Opening the pane URL can preserve its last detail page; return to
            # the category list once before beginning the navigation sweep.
            ax_snapshot('Go Back')
            base = wait_for_base()
    except (OSError, subprocess.TimeoutExpired, RuntimeError,
            json.JSONDecodeError) as exc:
        print(f'FAILED to read System Settings AX tree: {exc}', file=sys.stderr)
        return 1
    if not any(node.get('AXValue') == 'Privacy'
               for node in base):
        print('FAILED to open Privacy & Security before inventory', file=sys.stderr)
        return 1

    base_reference = base
    write_snapshot(OUT / 'privacy-ax.txt', base)
    prior = json.loads(MANIFEST.read_text(encoding='utf-8')) if MANIFEST.exists() else {}
    results = prior.get('views', [])
    captured = {entry['label'] for entry in results}
    failures = []
    for row in ROWS:
        if row in captured:
            continue
        if row not in visible_rows(base):
            failures.append({'label': row, 'reason': 'navigation row not present'})
            write_manifest(results, failures, base_reference,
                           [item for item in ROWS if item not in captured and
                            item not in {failure['label'] for failure in failures}])
            continue
        try:
            # Focus also names a sidebar pane; target its content-row identifier.
            detail = ax_snapshot('Focus_Navigator' if row == 'Focus' else row)
        except (OSError, subprocess.TimeoutExpired, RuntimeError,
                json.JSONDecodeError) as exc:
            failures.append({'label': row, 'reason': str(exc)})
            write_manifest(results, failures, base_reference,
                           [item for item in ROWS if item not in captured and
                            item not in {failure['label'] for failure in failures}])
            print(f'STOPPED at {row}: {exc}', file=sys.stderr)
            return 1

        if visible_rows(detail):
            failures.append({'label': row, 'reason': 'base category list remained visible'})
        else:
            safe_detail = sanitize(detail)
            path = OUT / f'privacy-{slug(row)}-ax.txt'
            write_snapshot(path, detail)
            roles = {}
            for node in safe_detail:
                role = node.get('role', 'unknown')
                roles[role] = roles.get(role, 0) + 1
            switches = sum(node.get('role') in ('AXCheckBox', 'AXSwitch')
                           for node in detail)
            results.append({
                'label': row,
                'snapshot': str(path.relative_to(ROOT)),
                'nodes': len(detail), 'roles': roles, 'switches': switches,
                'has_add': any(label(node) in ('Add', 'Add…') for node in detail),
                'has_back': any(label(node) in ('Go Back', 'Privacy & Security')
                                for node in detail),
            })
            captured.add(row)
            print(f'{row:38} nodes={len(detail):3} switches={switches}', flush=True)

        # Go Back is navigation only. Stop if it does not return to the base.
        try:
            ax_snapshot('Go Back')
            base = wait_for_base()
        except (OSError, subprocess.TimeoutExpired, RuntimeError,
                json.JSONDecodeError) as exc:
            failures.append({'label': row,
                             'reason': f'could not return to base pane: {exc}'})
            write_manifest(results, failures, base_reference,
                           [item for item in ROWS if item not in captured and
                            item not in {failure['label'] for failure in failures}])
            return 1
        if not any(node.get('AXValue') == 'Privacy' for node in base):
            failures.append({'label': row, 'reason': 'Go Back did not restore base pane'})
            write_manifest(results, failures, base_reference,
                           [item for item in ROWS if item not in captured and
                            item not in {failure['label'] for failure in failures}])
            return 1
        write_manifest(results, failures, base_reference,
                       [item for item in ROWS if item not in captured and
                        item not in {failure['label'] for failure in failures}])

    write_manifest(results, failures, base_reference, [])
    print(f'wrote {MANIFEST.relative_to(ROOT)} — '
          f'{len(results)}/{len(results) + len(failures)} captured')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
