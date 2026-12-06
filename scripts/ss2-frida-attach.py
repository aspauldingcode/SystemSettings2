#!/usr/bin/env python3
"""Attach Frida to a Settings appex with mandatory process-exit logging.

Any detach / death prints and appends:
  Extension process `Privacy & Security(69188)` exited.

Usage:
  scripts/ss2-frida-attach.py --appex SecurityPrivacyExtension --label 'Privacy & Security' \\
      --script /tmp/probe.js
  scripts/ss2-frida-attach.py --pid 69188 --label 'Privacy & Security' --eval 'rpc.exports={ping:()=>1}'
"""

from __future__ import annotations

import argparse
import datetime as dt
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOG = Path(os.environ.get("SS2_RE_ERROR_LOG", ROOT / "artifacts" / "re-errors.log"))


def log_error(msg: str) -> None:
    LOG.parent.mkdir(parents=True, exist_ok=True)
    line = f"{dt.datetime.utcnow().strftime('%Y-%m-%dT%H:%M:%SZ')} {msg}"
    print(line, file=sys.stderr, flush=True)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(line + "\n")


def resolve_pid(appex: str | None, pid: int | None) -> int:
    if pid is not None:
        return pid
    if not appex:
        raise SystemExit("need --pid or --appex")
    out = subprocess.check_output(
        ["pgrep", "-n", "-f", f"{appex}.appex/Contents/MacOS"], text=True
    ).strip()
    if not out:
        raise SystemExit(f"no process for {appex}")
    return int(out.split()[0])


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pid", type=int)
    ap.add_argument("--appex")
    ap.add_argument("--label", default="")
    ap.add_argument("--script")
    ap.add_argument("--eval")
    ap.add_argument("--objc-bridge", action="store_true",
                    help="prepend frida_tools/bridges/objc.js and set var ObjC=bridge")
    args = ap.parse_args()

    import frida

    pid = resolve_pid(args.appex, args.pid)
    label = args.label or args.appex or "extension"
    # Friendly names
    if "SecurityPrivacy" in label or label == "Privacy":
        label = "Privacy & Security"

    exited = {"done": False}

    def on_detached(reason: str, crash=None):
        if exited["done"]:
            return
        exited["done"] = True
        detail = f" reason={reason}"
        if crash is not None:
            detail += f" crash={crash}"
        log_error(f"Extension process `{label}({pid})` exited.{detail}")

    try:
        session = frida.attach(pid)
    except Exception as e:
        log_error(f"Extension process `{label}({pid})` attach failed: {e}")
        return 2

    session.on("detached", on_detached)

    src_parts: list[str] = []
    if args.objc_bridge:
        candidates = [
            Path(frida.__file__).resolve().parent.parent
            / "frida_tools"
            / "bridges"
            / "objc.js",
        ]
        try:
            import frida_tools  # type: ignore

            candidates.insert(
                0,
                Path(frida_tools.__file__).resolve().parent / "bridges" / "objc.js",
            )
        except Exception:
            pass
        bridge = next((p for p in candidates if p.is_file()), None)
        if bridge is None:
            log_error("frida objc bridge missing (frida_tools/bridges/objc.js)")
            return 2
        src_parts.append(bridge.read_text(encoding="utf-8"))
        src_parts.append("\nvar ObjC = bridge;\n")
    if args.script:
        src_parts.append(Path(args.script).read_text(encoding="utf-8"))
    elif args.eval:
        src_parts.append(args.eval)
    else:
        src_parts.append("rpc.exports = { ping: function () { return 'pong'; } };")

    script = session.create_script("\n".join(src_parts))

    def on_msg(message, _data):
        if message.get("type") == "error":
            log_error(
                f"Frida script error on `{label}({pid})`: "
                f"{message.get('description')}"
            )
            stack = message.get("stack")
            if stack:
                log_error(f"  stack: {stack[:500]}")

    script.on("message", on_msg)
    try:
        script.load()
    except Exception as e:
        log_error(f"Frida script load failed on `{label}({pid})`: {e}")
        on_detached("script-load-failed")
        try:
            session.detach()
        except Exception:
            pass
        return 3

    print(f"ss2-frida-attach: attached {label}({pid}); log={LOG}", flush=True)
    # Keep alive until process dies (or Ctrl-C). Poll kill(0) — no /proc on macOS.
    try:
        while not exited["done"]:
            try:
                os.kill(pid, 0)
            except OSError:
                on_detached("process-gone")
                break
            time.sleep(0.5)
    except KeyboardInterrupt:
        pass
    finally:
        if not exited["done"]:
            try:
                session.detach()
            except Exception as e:
                log_error(
                    f"Extension process `{label}({pid})` detach failed: {e}"
                )
            else:
                print(f"ss2-frida-attach: clean detach {label}({pid})", flush=True)
    return 1 if exited["done"] else 0


if __name__ == "__main__":
    sys.exit(main())
