#!/usr/bin/env python3
"""Build and compare the independent C client with the ss2 General reader.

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
    cli_model = run([str(TARGET / "debug/ss2"), "get", "general", "model"]).stdout
    cli_serial = run([str(TARGET / "debug/ss2"), "get", "general", "serial"]).stdout
    if client_model != cli_model:
        raise SystemExit(f"C General model differs from ss2: {client_model!r} != {cli_model!r}")
    if cli_serial != "serial=••••••••\n":
        raise SystemExit("CLI General serial is not masked")
    print("C/ss2 General model matches; serial remains masked; error receipt passes")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
