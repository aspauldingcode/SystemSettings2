#!/usr/bin/env python3
"""Check that the public C declarations match the Rust C ABI source."""

from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parent.parent
HEADER = (ROOT / "include/ss2.h").read_text(encoding="utf-8")
SOURCE = (ROOT / "crates/system-settings-core/src/cabi.rs").read_text(encoding="utf-8")


class CAbiContractTests(unittest.TestCase):
    def test_legacy_symbols_and_signatures_remain(self):
        self.assertRegex(HEADER, r"const char\s*\*\s*ss2_last_error\(void\);")
        self.assertRegex(HEADER, r"const char\s*\*\s*wallpaperkit_last_error\(void\);")
        self.assertIn("pub extern \"C\" fn ss2_last_error()", SOURCE)
        self.assertIn("pub extern \"C\" fn wallpaperkit_last_error()", SOURCE)

    def test_versioned_copy_signature_and_results_are_documented(self):
        self.assertRegex(
            HEADER,
            r"int\s+ss2_last_error_copy_v1\(char\s*\*out,\s*size_t\s+out_len,\s*size_t\s*\*required\);",
        )
        self.assertIn("pub extern \"C\" fn ss2_last_error_copy_v1(", SOURCE)
        self.assertIn("Returns 0 after copying, 1 when the buffer is too small", SOURCE)
        self.assertIn("return 2;", SOURCE)
        self.assertIn("thread_local!", SOURCE)

    def test_versioned_error_category_contract(self):
        self.assertRegex(HEADER, r"uint32_t\s+ss2_last_error_code_v1\(void\);")
        self.assertIn("SS2_ERROR_INVALID_ARGUMENT", HEADER)
        self.assertIn("SS2_ERROR_UNSUPPORTED", HEADER)
        self.assertIn("SS2_ERROR_READ_ONLY", HEADER)
        self.assertIn("SS2_ERROR_BUFFER_TOO_SMALL", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_last_error_code_v1()", SOURCE)
        self.assertIn("LAST_ERROR_CODE", SOURCE)

    def test_typed_appearance_theme_read_contract(self):
        self.assertRegex(HEADER, r"int\s+ss2_appearance_get_theme_v1\(uint32_t\s*\*out_theme\);")
        self.assertIn("SS2_THEME_LIGHT 0u", HEADER)
        self.assertIn("SS2_THEME_DARK 1u", HEADER)
        self.assertIn("SS2_THEME_AUTO 2u", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_appearance_get_theme_v1", SOURCE)

    def test_typed_appearance_accent_read_contract(self):
        self.assertRegex(HEADER, r"int\s+ss2_appearance_get_accent_v1\(uint32_t\s*\*out_accent\);")
        for token in ("MULTICOLOR", "BLUE", "PURPLE", "PINK", "RED", "ORANGE", "YELLOW", "GREEN", "GRAPHITE"):
            self.assertIn(f"SS2_ACCENT_{token}", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_appearance_get_accent_v1", SOURCE)

    def test_generic_appearance_enum_dispatch_is_versioned(self):
        self.assertRegex(HEADER, r"int\s+ss2_appearance_get_enum_v1\(uint32_t\s+field,\s*uint32_t\s*\*out_value\);")
        self.assertIn("SS2_APPEARANCE_ENUM_THEME 0u", HEADER)
        self.assertIn("SS2_APPEARANCE_ENUM_ACCENT 1u", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_appearance_get_enum_v1(", SOURCE)
        self.assertIn("ss2_appearance_get_enum_v1(APPEARANCE_ENUM_THEME, out_theme)", SOURCE)
        self.assertIn("ss2_appearance_get_enum_v1(APPEARANCE_ENUM_ACCENT, out_accent)", SOURCE)

    def test_versioned_appearance_enum_options_expose_typed_public_tokens(self):
        self.assertIn("typedef struct ss2_appearance_enum_option_descriptor_v1", HEADER)
        self.assertRegex(HEADER, r"size_t\s+ss2_appearance_enum_option_count_v1\(uint32_t\s+field\);" )
        self.assertIn("ss2_appearance_enum_option_v1(uint32_t field, size_t index", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_appearance_enum_option_count_v1", SOURCE)
        self.assertIn("pub extern \"C\" fn ss2_appearance_enum_option_v1", SOURCE)
        self.assertIn("Theme::options()", SOURCE)
        self.assertIn("appearance::AccentColor::options()", SOURCE)
        self.assertIn("value.wire_value(), value.as_str()", SOURCE)

    def test_typed_catalog_enumerator_is_versioned_and_uses_public_registry(self):
        self.assertIn("typedef struct ss2_catalog_descriptor_v1", HEADER)
        self.assertIn("uint32_t access", HEADER)
        self.assertIn("uint32_t flags", HEADER)
        self.assertRegex(HEADER, r"size_t\s+ss2_catalog_count_v1\(void\);")
        self.assertIn("ss2_catalog_item_v1(size_t index", HEADER)
        self.assertIn("pub extern \"C\" fn ss2_catalog_count_v1()", SOURCE)
        self.assertIn("pub extern \"C\" fn ss2_catalog_item_v1(", SOURCE)
        self.assertIn("catalog::sidebar_item_at(index)", SOURCE)

    def test_c_header_consumer_compiles(self):
        for source in ("tests/cabi_header_smoke.c", "tests/cabi_error_client.c"):
            with self.subTest(source=source):
                result = subprocess.run(
                    ["cc", "-Iinclude", "-fsyntax-only", source],
                    cwd=ROOT,
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
