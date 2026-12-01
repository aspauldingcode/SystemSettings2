#!/usr/bin/env python3
"""Summarize the Golden Gate inventory without inventing acceptance.

Reads the current section catalog, the agent-device pane manifest, the privacy
view manifest and every historical feature ledger. Prints a markdown block for
the README checkpoint and exits non-zero only on unreadable input.
"""
import json
import plistlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXTENSIONS = Path('/System/Library/ExtensionKit/Extensions')


def load(path, default):
    try:
        return json.loads((ROOT / path).read_text())
    except (OSError, json.JSONDecodeError):
        return default


def extension_for(url):
    """True when the section's Settings extension declares a runtime
    availability check, which explains a hidden or redirecting pane."""
    if not url or not url.startswith('x-apple.systempreferences:'):
        return None
    wanted = url.split(':', 1)[1]
    if ':' in wanted:
        wanted = wanted.split(':', 1)[0]
    for info in EXTENSIONS.glob('*.appex/Contents/Info.plist'):
        try:
            with info.open('rb') as handle:
                data = plistlib.load(handle)
        except Exception:
            continue
        if data.get('CFBundleIdentifier') != wanted:
            continue
        attributes = data.get('EXAppExtensionAttributes', {}) or {}
        settings = attributes.get('SettingsExtensionAttributes', {}) or {}
        return {
            'bundle': wanted,
            'appex': info.parents[1].name,
            'availability_check': bool(settings.get('providesAvailabilityCheck')),
        }
    return None


sections = load('docs/sections.json', {'sections': []})
panes = load('docs/re/goldengate-inventory.json', {})
privacy = load('docs/re/privacy-inventory.json', {})

rows = list(sections.get('sections', []))
with_url = [s for s in rows if s.get('url')]
captured = {p['id']: p for p in panes.get('panes', [])}
failures = {f['id']: f for f in panes.get('failures', []) if 'id' in f}
routed = [p for p in captured.values() if p.get('routed')]
unrouted = [p for p in captured.values() if not p.get('routed')]
missing = [s for s in with_url if s.get('id') not in captured and s.get('id') not in failures]

ledgers = sorted((ROOT / 'docs/re').glob('*.features.json'))
features = 0
states = {}
for path in ledgers:
    data = load(str(path.relative_to(ROOT)), {})
    for feature in data.get('features', []):
        features += 1
        state = feature.get('state', 'unknown')
        states[state] = states.get(state, 0) + 1

ptotals = privacy.get('totals', {})
print('| Measure | Current Golden Gate value |')
print('| --- | --- |')
print(f'| Catalog sections | {len(rows)} |')
print(f'| Sections with a route | {len(with_url)} |')
print(f'| Routed AX panes | {len(routed)} |')
print(f'| Unrouted AX panes | {len(unrouted)} |')
print(f'| Pane captures with no AX view | {len(failures)} |')
print(f'| Sections not yet attempted | {len(missing)} |')
print(f'| Historical feature records | {features} across {len(ledgers)} ledgers |')
print(f'| Privacy category views captured | {ptotals.get("captured", "—")} / {ptotals.get("attempted", "—")} |')
print()
if unrouted or failures:
    print('| Pane | Expected | Actual / failure |')
    print('| --- | --- | --- |')
    by_id = {s.get('id'): s for s in rows}
    for pane in sorted(unrouted, key=lambda p: p['id']):
        section = by_id.get(pane['id'], {})
        extension = extension_for(section.get('url'))
        reason = f"selected {pane.get('selected')!r}"
        if extension and extension['availability_check']:
            reason = f"conditional; {extension['appex']} provides an availability check"
        print(f"| `{pane['id']}` | {pane.get('title', '')} | {reason} |")
    for pane_id, failure in sorted(failures.items()):
        print(f"| `{pane_id}` | {failure.get('title', '')} | {failure.get('reason', '')} |")
    print()
if states:
    print('| Historical feature state | Records |')
    print('| --- | --- |')
    for state, count in sorted(states.items(), key=lambda item: (-item[1], item[0])):
        print(f'| `{state}` | {count} |')
