#!/usr/bin/env python3
"""Plan, publish missing GitHub trackers, or refresh acceptance counts via gh.

Default is a read-only local plan. --apply creates missing milestones/issues;
--refresh reads GitHub state and updates local dashboards. Existing issue bodies,
states and milestone assignments are never silently overwritten.
"""
import argparse
import json
import os
import re
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / 'docs/github-roadmap.json'
GH = os.environ.get('GH_BIN', 'gh')


def api(repo, endpoint, payload=None):
    args = [GH, 'api', f'repos/{repo}/{endpoint}']
    if payload is None:
        args += ['--paginate', '--slurp']
    else:
        args += ['--method', 'PATCH' if endpoint.startswith('issues/') else 'POST', '--input', '-']
    result = subprocess.run(args, input=json.dumps(payload) if payload else None,
                            text=True, capture_output=True, check=True, timeout=120)
    if payload is not None:
        time.sleep(1.5)  # Keep sequential mutations below secondary rate limits.
    parsed = json.loads(result.stdout)
    return [item for page in parsed for item in page] if payload is None else parsed


def save(data):
    PLAN.write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n')


def body(item, data):
    repo = data['repository']
    base = f'https://github.com/{repo}'
    lines = [f'<!-- ss2-roadmap:{item["id"]} -->', '', '## Scope', '', item['scope'], '',
             'Target baseline: Golden Gate, macOS 27.2.1 (26B131). Preserve prior implementation and Tahoe evidence; current-build acceptance remains open.', '',
             f'[Completion contract]({base}#zero--complete) · [Tracking plan]({base}/blob/main/docs/github-roadmap.json)', '']
    if 'historical_issue' in item:
        lines += [f'Historical inventory: #{item["historical_issue"]}. Its closure does not certify this acceptance issue.', '']
    if 'section' in item:
        lines += [f'Feature ledger: [`{item["section"]}.features.json`]({base}/blob/main/docs/re/{item["section"]}.features.json). Expand it with every missing control and nested option.', '']
    ms = next((m for m in data['milestones'] if m['id'] == item['milestone']), None)
    if ms:
        lines += ['## Prerequisites', '', 'Milestone gates: ' + (', '.join(ms['depends_on']) or 'None; start here.') + '. Later-wave implementation waits for first-pane acceptance.', '']
    if item['kind'] == 'privacy':
        parent = next(i for i in data['items'] if i['id'] == 'section:privacy')
        lines += [f'Privacy rollup: #{parent["issue"]}. Generic TCC aliases or successful SQL alone are not behavioral proof.', '']
    if item['kind'] == 'rollup':
        lines += ['## Child acceptance', '', 'This rollup is outside milestone percentages to avoid counting Privacy twice. Close only when every linked child is accepted.', '']
        for child in data['items']:
            if child['kind'] == 'privacy':
                lines += [f'- [ ] #{child["issue"]}'] if child.get('issue') else [f'- [ ] {child["id"]}: {child["title"]}']
    else:
        lines += ['## Acceptance checklist', '',
                  '- [ ] Current-build scope is exhaustive, including nested/conditional states and missing controls.',
                  '- [ ] Required GhidraVibe dyld inspection/decompilation and host/appex runtime traces establish behavior; restore probes. For non-RE infrastructure tasks, link the applicable build/contract evidence instead.',
                  '- [ ] Rust reads/writes/actions, authorization, validation, errors, progress and cancellation cover the scope; no hardcoded host identities.',
                  '- [ ] Catalog, ss2, C ABI where applicable, and Slint expose the same complete contract and on/off or kebab-case tokens.',
                  '- [ ] Apple Settings → crate and crate → Settings plus actual behavior pass on the declared support matrix; infrastructure tasks pass their concrete checks.',
                  '- [ ] Failures, restricted/managed states and hardware/account conditions have evidence; unknowns remain open rather than excluded.',
                  '- [ ] README, feature ledger and RE notes link the proof; changes committed and pushed; local and upstream match.', '',
                  '## Evidence to attach', '',
                  'OS/build and artifact/cache identity; navigation/control IDs; symbols/addresses and traces; Rust API/CLI/Slint mapping; validation output; restored baseline; supported/blocked configurations.', '',
                  'Close as completed only when all acceptance criteria pass. Closing as not planned does not earn acceptance credit. New controls expand this issue or become linked child work before closure.']
    return '\n'.join(lines) + '\n'


def render(data):
    repo = data['repository']
    rows = []
    for m in data['milestones']:
        items = [i for i in data['items'] if i['milestone'] == m['id']]
        accepted = sum(i.get('state') == 'closed' and i.get('state_reason') == 'completed' for i in items)
        total = len(items)
        rows.append(f'| [{m["title"]}](https://github.com/{repo}/milestone/{m["number"]}) | {m["scope"]} | {accepted}/{total} | {100*accepted/total:.0f}% |')
    items = [i for i in data['items'] if i['milestone']]
    done = sum(i.get('state') == 'closed' and i.get('state_reason') == 'completed' for i in items)
    block = '\n'.join(['<!-- github-roadmap:start -->', '## GitHub milestones: 0% → 100%', '',
        f'**Current acceptance: {done}/{len(items)} work items ({100*done/len(items):.0f}%).** This measures accepted work items, not code volume or effort. Historical implementation is preserved. The inventory remains expandable; full replacement requires the final release acceptance gate.', '',
        'GitHub milestone bars count any closed issue; this dashboard only credits issues closed as **completed**. Never close blocked or unimplemented scope as completed. The Privacy rollup is excluded to avoid double counting.', '',
        '| Milestone | Scope | Accepted / total | Acceptance |', '| --- | --- | --- | --- |', *rows, '',
        f'[All milestones](https://github.com/{repo}/milestones) · [Machine-readable tracking](docs/github-roadmap.json). Existing Tahoe milestones remain historical. Later-wave implementation waits for General, Appearance and Wallpaper acceptance.', '',
        'Refresh after every checkpoint: `python3 scripts/sync-github-roadmap.py --refresh`, then review, commit and push all changes. Add newly discovered work to the plan and publish with `--apply`; no due dates or effort percentages are invented.', '<!-- github-roadmap:end -->'])
    path = ROOT / 'README.md'
    text = path.read_text()
    if '<!-- github-roadmap:start -->' in text:
        a = text.index('<!-- github-roadmap:start -->'); b = text.index('<!-- github-roadmap:end -->') + len('<!-- github-roadmap:end -->')
        text = text[:a] + block + text[b:]
    else:
        text = text.replace('## Zero → complete', block + '\n\n## Zero → complete', 1)
    for item in data['items']:
        if item['kind'] in ('section', 'rollup'):
            prefix = '| `' + item['section'] + '` —'
            lines = text.splitlines()
            for index, line in enumerate(lines):
                if line.startswith(prefix):
                    cells = line.split(' | ')
                    cells[1] = re.sub(r' · \[GG #\d+\]\([^)]+\)', '', cells[1])
                    cells[1] += f' · [GG #{item["issue"]}]({item["url"]})'
                    lines[index] = ' | '.join(cells)
            text = '\n'.join(lines) + '\n'
        elif item['kind'] == 'privacy':
            text = re.sub(r'^\| (?:' + re.escape(item['id']) + r'|\[' + re.escape(item['id']) + r'\]\([^)]+\)) \|',
                          f'| [{item["id"]}]({item["url"]}) |', text, flags=re.MULTILINE)
    path.write_text(text)
    path = ROOT / 'docs/sections.json'
    sections = json.loads(path.read_text())
    for section in sections['sections']:
        i = next(i for i in data['items'] if i['id'] == 'section:' + section['id'])
        section['golden_gate_tracking'] = dict(issue=i['issue'], milestone=i['milestone'], state=i['state'], acceptance='pending' if i['state'] != 'closed' or i.get('state_reason') != 'completed' else 'accepted')
    path.write_text(json.dumps(sections, indent=2, ensure_ascii=False) + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--apply', action='store_true')
    parser.add_argument('--refresh', action='store_true')
    args = parser.parse_args()
    data = json.loads(PLAN.read_text())
    if not args.apply and not args.refresh:
        print(f'{len(data["milestones"])} milestones; {len(data["items"])} issues; no remote changes. Use --apply or --refresh.')
        return
    repo = data['repository']
    milestones = api(repo, 'milestones?state=all&per_page=100')
    issues = [i for i in api(repo, 'issues?state=all&per_page=100') if 'pull_request' not in i]
    for m in data['milestones']:
        found = next((x for x in milestones if x['title'] == m['title']), None)
        if not found and args.apply:
            found = api(repo, 'milestones', dict(title=m['title'], description=m['scope'] + '\n\nPrerequisites: ' + (', '.join(m['depends_on']) or 'none') + '. Full Rust + ss2 + Slint + current-build acceptance required. Percent is accepted issue scope, not effort. Preserve Tahoe history; expand scope for discoveries.'))
            print('Created milestone', found['number'], m['title'], flush=True)
        if not found:
            raise RuntimeError('Missing milestone: ' + m['id'])
        m['number'] = found['number']
        save(data)
    created_rollups = []
    for item in data['items']:
        marker = f'<!-- ss2-roadmap:{item["id"]} -->'
        found = next((x for x in issues if marker in (x.get('body') or '')), None)
        if not found and args.apply:
            payload = dict(title=item['title'], body=body(item, data))
            if item['milestone']:
                payload['milestone'] = next(m['number'] for m in data['milestones'] if m['id'] == item['milestone'])
            found = api(repo, 'issues', payload)
            if item['kind'] == 'rollup': created_rollups.append(item)
            print('Created issue', found['number'], item['id'], flush=True)
        if not found:
            raise RuntimeError('Missing issue: ' + item['id'])
        expected = next((m['number'] for m in data['milestones'] if m['id'] == item['milestone']), None)
        actual = (found.get('milestone') or {}).get('number')
        if actual != expected:
            raise RuntimeError(f'Milestone drift for {item["id"]}: expected {expected}, got {actual}; reconcile explicitly')
        item.update(issue=found['number'], url=found['html_url'], state=found['state'], state_reason=found.get('state_reason'))
        save(data)
    for item in created_rollups:
        api(repo, f'issues/{item["issue"]}', dict(body=body(item, data)))
    render(data)
    print('Tracking manifest, README and section links refreshed.', flush=True)


if __name__ == '__main__':
    main()
