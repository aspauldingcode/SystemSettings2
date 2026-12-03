#!/usr/bin/env python3
"""Fold docs/re/goldengate-inventory.json into README section rows.

Adds a `GG route` column and a Golden Gate inventory summary block. The block
is idempotent between `<!-- gg-inventory:start -->` and `end` markers. Run after
`scripts/goldengate-inventory.py`; re-run the roadmap sync afterwards if issue
links changed (it preserves this column).
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / 'docs/re/goldengate-inventory.json'
README = ROOT / 'README.md'

START = '<!-- gg-inventory:start -->'
END = '<!-- gg-inventory:end -->'


def route_cell(entry):
    if entry is None:
        return '—'
    if entry['routed']:
        return 'pane'
    if entry.get('selected'):
        return '→ ' + entry['selected']
    return 'not captured'


def main():
    data = json.loads(MANIFEST.read_text())
    panes = {p['id']: p for p in data['panes']}
    host = data['host']
    routed = [p for p in data['panes'] if p['routed']]
    missed = [p for p in data['panes'] if not p['routed']]

    lines = [
        START,
        '### Golden Gate inventory (navigation evidence)',
        '',
        f"Captured {data['captured']} on macOS {host['product']} ({host['build']}), {host['arch']}, "
        f"by launching each catalog URL and snapshotting the merged host + remote AX tree. "
        f"**{len(routed)}/{len(panes)} catalog panes routed to the expected pane; {len(missed)} did not.** "
        'This is inventory evidence only: no setting was changed, and a routed pane is not acceptance.',
        '',
        '| Section | Catalog title | URL | Landed on | Controls seen |',
        '| --- | --- | --- | --- | --- |',
    ]
    for p in missed:
        controls = ', '.join(f'{k} {v}' for k, v in sorted(p['roles'].items(), key=lambda kv: -kv[1]))
        lines.append(f"| `{p['id']}` | {p['title']} | `{p['url']}` | {p.get('selected') or '—'} | {controls} |")
    lines += [
        '',
        f"Raw snapshots: `artifacts/goldengate-inventory/` · manifest: [goldengate-inventory.json](docs/re/goldengate-inventory.json). "
        'A miss means this host/account/OS does not expose the pane through the catalog URL; it can be a missing feature, a moved/renamed pane, or a conditional row. Treat it as an open inventory item, not as removal from scope.',
        END,
    ]
    block = '\n'.join(lines)

    text = README.read_text()
    if START in text:
        a = text.index(START)
        b = text.index(END) + len(END)
        text = text[:a] + block + text[b:]
    else:
        anchor = '| ID / section |'
        text = text.replace(anchor, block + '\n\n' + anchor, 1)

    rows = text.splitlines()
    header_done = False
    for index, line in enumerate(rows):
        if line.startswith('| ID / section |'):
            if not line.rstrip().endswith('GG route |'):
                rows[index] = line.rstrip() + ' GG route |'
                if index + 1 < len(rows) and rows[index + 1].startswith('| --- |'):
                    rows[index + 1] = rows[index + 1].rstrip() + ' --- |'
            header_done = True
            continue
        if not header_done:
            continue
        if not line.startswith('| `'):
            continue
        cells = [c.strip() for c in line.strip().rstrip('|').rstrip().split(' | ')]
        if len(cells) < 4 or '`' not in cells[0]:
            continue
        # The row split keeps the table's leading "| " inside cell 0; strip it
        # before rebuilding or every row grows an empty first column.
        cells[0] = cells[0].lstrip('| ')
        section = cells[0].split('`')[1]
        rows[index] = '| ' + ' | '.join(cells[:4] + [route_cell(panes.get(section))]) + ' |'
    README.write_text('\n'.join(rows) + '\n')
    print(f'README: {len(routed)}/{len(panes)} routed; {len(missed)} listed as misses')


if __name__ == '__main__':
    main()
