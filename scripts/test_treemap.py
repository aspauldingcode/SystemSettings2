#!/usr/bin/env python3
"""Deterministic, host-independent checks for treemap and atlas source data."""

from __future__ import annotations

import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import treemap_data  # noqa: E402


class TreemapDataTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = treemap_data.build()
        cls.index = (ROOT / "docs/index.html").read_text(encoding="utf-8")
        cls.atlas = (ROOT / "docs/atlas.html").read_text(encoding="utf-8")
        cls.plan = json.loads((ROOT / "docs/github-roadmap.json").read_text(encoding="utf-8"))

    def test_inventory_is_complete_and_historical_counts_are_named(self):
        self.assertEqual(self.data["totals"]["sections"], 54)
        self.assertEqual(self.data["totals"]["features"], 504)
        self.assertEqual(self.data["totals"]["states"]["verified"], 392)
        self.assertIn("historically investigated", self.index)
        self.assertIn("marked verified", self.index)

    def test_every_pane_has_scrollable_fallback_and_is_not_dropped(self):
        self.assertIn("tiles.some((tile) => tile.w < 44 || tile.h < 36)", self.index)
        self.assertIn('map.className = "grid"', self.index)
        self.assertNotIn("if (!grid && (tile.w < 44 || tile.h < 36)) continue", self.index)
        self.assertIn("All panes are shown in a scrollable layout", self.index)

    def test_small_map_fallback_rebuilds_all_tiles_before_rendering(self):
        self.assertIn("let grid = VIEW === \"ps\" || preferListLayout()", self.index)
        self.assertIn("let tiles = grid", self.index)
        fallback = self.index.split("if (!grid && tiles.some((tile) => tile.w < 44 || tile.h < 36))", 1)[1]
        self.assertIn("grid = true", fallback)
        self.assertIn("tiles = filtered.map((item) => ({ ...item, x: 0, y: 0, w: 200, h: 74 }))", fallback)
        self.assertIn("for (const tile of tiles)", fallback)

    def test_search_has_count_empty_and_keyboard_accessible_reset(self):
        self.assertIn('setAttribute("aria-live", "polite")', self.index)
        self.assertIn("No ${VIEW ===", self.index)
        self.assertIn('id="reset-search"', self.index)
        self.assertIn('$("#search").focus()', self.index)

    def test_partial_privacy_markers_do_not_count_as_accepted(self):
        sample = "| [PS-99](https://example.test/99) | Sample | P/P/P | Partial proof. |"
        parsed = treemap_data.parse_ps(sample)
        self.assertEqual(parsed[0]["ready"], 0)
        self.assertEqual(self.data["totals"]["ps_ready"], 0)

    def test_gg_badge_survives_tile_label_construction(self):
        self.assertIn("el.appendChild(badge)", self.index)
        self.assertIn("el.append(name, sub)", self.index)
        self.assertNotIn('el.innerHTML = `<span class="name">', self.index)

    def test_assigned_acceptance_denominator_matches_existing_tracker(self):
        items = self.plan["items"]
        assigned = [item for item in items if item.get("kind") != "rollup" and item.get("milestone")]
        self.assertEqual(len(assigned), 100)
        issue155 = next(item for item in items if item.get("issue") == 155)
        self.assertIsNone(issue155.get("milestone"))
        self.assertIn("unassigned", issue155.get("tracking_note", ""))
        self.assertIn("function countedWorkItems", self.atlas)
        self.assertIn("unassigned", self.atlas)

    def test_atlas_interaction_hooks_remain_present(self):
        self.assertIn("cardMatches", self.atlas)
        self.assertIn("openFeature", self.atlas)
        self.assertIn("openSection", self.atlas)
        self.assertIn('dialog.showModal()', self.atlas)
        self.assertIn('dialog.addEventListener("click"', self.atlas)
        self.assertIn('document.querySelector("#closeDialog").addEventListener', self.atlas)
        self.assertIn("<dialog id=\"detailDialog\"", self.atlas)

    def test_desktop_and_mobile_layout_rules_are_present(self):
        self.assertIn("@media (max-width: 760px)", self.index)
        self.assertIn("grid-template-columns: 1fr", self.index)
        self.assertIn("@media (max-width: 680px)", self.atlas)
        self.assertIn("touch-action: manipulation", self.index)


if __name__ == "__main__":
    unittest.main(verbosity=2)
