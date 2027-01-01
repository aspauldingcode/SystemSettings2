# Treemap and atlas validation — 2027-01-01

## Pass record

- Starting revision: `4e7bec5facc604a3d56c79795bb3050ceed4857d` (clean `main`).
- Target in the repository dashboard: macOS Golden Gate 27.2.1, build 26B131.
- Slice: restore access to every map pane, make search and readiness counts honest, and reconcile the atlas denominator with remote milestone assignment.
- Hypothesis: small treemap tiles were discarded; `P` was treated as acceptance; and local issue #155 assignment made the atlas denominator one higher than GitHub.
- Acceptance gates: all 54 sections and 504 historical feature records remain in generated data; `P/P/P` gives zero accepted; issue #155 stays visible but is excluded while remotely unassigned; search reports empty and nonempty results with a keyboard-accessible reset; atlas interaction code remains present.

## Evidence and result

- Read-only GitHub lookup of issue #155 returned state `OPEN`, milestone `null`.
- `python3 scripts/test_treemap.py`: 8 checks passed, 0 failed.
- `python3 scripts/treemap_data.py --check`: current.
- Python bytecode compilation passed for `treemap_data.py` and `test_treemap.py`.
- `node --check` passed on the inline JavaScript from both pages.
- Generated inventory: 54 sections, 504 historical features, 392 marked `verified`, 42 PS rows, 0/42 explicitly accepted, and 100 milestone-assigned work items.
- A real browser runtime is not installed in this environment (no Playwright, Puppeteer, jsdom, or Chromium). The added checks are deterministic source/data checks; they do not claim rendered browser interaction coverage.
- No settings were changed and no foreground application was automated.

## Changed artifact hashes (SHA-256)

```text
docs/progress.json       196a20d600bfa8ee59e81a4178f3ac6f531771aa698b8b1608403c09720bdebd
docs/index.html          6d9be3059ec4221a1d3b7314a52621183c7da4120a60df04a921fc96b2a92797
docs/atlas.html          903a04b01fccb61df3b4281c7aa638867ee798c9e0b18a8ce70663a55fcb3c0b
docs/github-roadmap.json b3d467181f1264d82af2060341b8d4c1431c987f525f1e187874ab9c30db4ba6
scripts/treemap_data.py  7906472b817443c5d39bced86ad27a2ae8f7f7d5f15c9bca0cb829422752d19f
scripts/test_treemap.py  f075dd69bb25aa81639cf68b76d9fb158dc09db0df2143cf409c33dcf004b97c
```
