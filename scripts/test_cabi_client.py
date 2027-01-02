#!/usr/bin/env python3
"""Build and compare the independent C client with the ss2 registry/reader.

Run on macOS: the fixture reads General About fields and only submits an
unknown-page request to the apply API, which is rejected before store access.
"""

from __future__ import annotations

import platform
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "target"
CLIENT = TARGET / "cabi_error_client"


def run(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=ROOT, check=True, text=True, capture_output=True)


def main() -> int:
    if platform.system() != "Darwin":
        raise SystemExit("C ABI runtime client check requires macOS")

    run(["cargo", "build", "--locked", "-p", "system-settings-core", "-p", "ss2"])
    run(
        [
            "cc",
            "-Iinclude",
            "tests/cabi_error_client.c",
            "-Ltarget/debug",
            "-lsystem_settings_core",
            f"-Wl,-rpath,{TARGET / 'debug'}",
            "-o",
            str(CLIENT),
        ]
    )

    client_model = run([str(CLIENT)]).stdout
    client_catalog = run([str(CLIENT), "--catalog"]).stdout
    client_full_catalog = run([str(CLIENT), "--catalog-all"]).stdout
    cli_catalog = run([str(TARGET / "debug/ss2"), "catalog", "general"]).stdout
    cli_full_catalog = run([str(TARGET / "debug/ss2"), "catalog"]).stdout
    cli_model = run([str(TARGET / "debug/ss2"), "get", "general", "model"]).stdout
    cli_serial = run([str(TARGET / "debug/ss2"), "get", "general", "serial"]).stdout
    client_theme = run([str(CLIENT), "--appearance-theme"]).stdout
    client_theme_v1 = run([str(CLIENT), "--appearance-theme-v1"]).stdout
    client_accent_v1 = run([str(CLIENT), "--appearance-accent-v1"]).stdout
    client_appearance_options = run([str(CLIENT), "--appearance-options"]).stdout
    cli_theme = run([str(TARGET / "debug/ss2"), "get", "appearance", "theme"]).stdout
    cli_accent = run([str(TARGET / "debug/ss2"), "get", "appearance", "accent"]).stdout
    if client_catalog != cli_catalog:
        raise SystemExit("C General descriptors differ from `ss2 catalog general`")
    if client_full_catalog != cli_full_catalog:
        raise SystemExit("C descriptors differ from the full `ss2 catalog` output")
    descriptor_count = len(client_full_catalog.splitlines())
    if descriptor_count != len(cli_full_catalog.splitlines()):
        raise SystemExit("C descriptor count differs from the full CLI catalog")
    if client_model != cli_model:
        raise SystemExit(f"C General model differs from ss2: {client_model!r} != {cli_model!r}")
    if cli_serial != "serial=••••••••\n":
        raise SystemExit("CLI General serial is not masked")
    if client_theme != cli_theme:
        raise SystemExit(f"C Appearance theme differs from ss2: {client_theme!r} != {cli_theme!r}")
    if client_theme_v1 != cli_theme:
        raise SystemExit(
            f"typed C Appearance theme differs from ss2: {client_theme_v1!r} != {cli_theme!r}"
        )
    if client_accent_v1 != cli_accent:
        raise SystemExit(
            f"typed C Appearance accent differs from ss2: {client_accent_v1!r} != {cli_accent!r}"
        )
    expected_appearance_options = (
        "theme/0=light\ntheme/1=dark\ntheme/2=auto\n"
        "accent/0=multicolor\naccent/1=blue\naccent/2=purple\naccent/3=pink\n"
        "accent/4=red\naccent/5=orange\naccent/6=yellow\naccent/7=green\naccent/8=graphite\n"
    )
    if client_appearance_options != expected_appearance_options:
        raise SystemExit("C typed Appearance enum option descriptors differ from stable v1 values")
    print(
        f"C/ss2 full catalog matches ({descriptor_count} descriptors); "
        "General model, typed Appearance values/options match; serial masked; error receipt passes"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
