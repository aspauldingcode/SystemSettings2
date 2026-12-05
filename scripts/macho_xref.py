#!/usr/bin/env python3
"""Find arm64 code that materialises a `__cstring` address.

`GhidraVibe`'s `get_xrefs_to` returns "No references found" for cstrings in
`SecurityPrivacyExtension` (Ghidra reports the address 0x4000 below the
otool/file-offset address). `otool -tvV` still prints the `adrp`/`add` pair and
usually annotates it with the literal-pool string, so scan that instead.

Usage:
    scripts/macho_xref.py <binary> "<cstring>" [--limit N]

The script resolves the __TEXT vmaddr/fileoff from `otool -l`, finds the first
occurrence of the string in the file, then reports code addresses whose
`adrp`+`add` pair lands on that address. Read-only.
"""

from __future__ import annotations

import re
import subprocess
import sys

ADRP = re.compile(r"^([0-9a-f]{16})\s+adrp\s+x(\d+), \d+ ; (0x[0-9a-f]+)")
ADD = re.compile(r"^([0-9a-f]{16})\s+add\s+x(\d+), x(\d+), #(0x[0-9a-f]+)")


def text_segment(binary: str) -> tuple[int, int]:
    """Return (vmaddr, fileoff) for __TEXT from `otool -l`."""
    listing = subprocess.run(
        ["otool", "-l", binary], capture_output=True, text=True, check=True
    ).stdout
    vmaddr = fileoff = None
    in_text = False
    for line in listing.splitlines():
        fields = line.split()
        if len(fields) >= 2 and fields[0] == "segname":
            in_text = fields[1] == "__TEXT"
            if in_text:
                vmaddr = None
                fileoff = None
            continue
        if not in_text or not fields:
            continue
        if fields[0] == "vmaddr" and vmaddr is None:
            vmaddr = int(fields[1], 16)
        elif fields[0] == "fileoff" and fileoff is None:
            fileoff = int(fields[1], 16)
        if vmaddr is not None and fileoff is not None:
            return vmaddr, fileoff
    raise SystemExit("could not resolve __TEXT vmaddr/fileoff")


def disassembly(binary: str) -> list[str]:
    return subprocess.run(
        ["otool", "-tvV", binary], capture_output=True, text=True, check=True
    ).stdout.splitlines()


def slices(binary: str) -> list[tuple[int, int]]:
    """(offset, size) for each Mach-O slice; a thin file has one slice."""
    data = open(binary, "rb").read()
    if data[:4] not in (b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"):
        return [(0, len(data))]
    count = int.from_bytes(data[4:8], "big")
    wide = data[:4] == b"\xca\xfe\xba\xbf"
    stride = 32 if wide else 20
    found = []
    for index in range(count):
        start = 8 + index * stride
        entry = data[start : start + stride]
        offset = int.from_bytes(entry[8:16], "big") if wide else int.from_bytes(entry[8:12], "big")
        size = int.from_bytes(entry[16:24], "big") if wide else int.from_bytes(entry[12:16], "big")
        found.append((offset, size))
    return found


def find_strings(binary: str, needle: str, vmaddr: int, fileoff: int) -> list[int]:
    """Every copy of the cstring in the active slice, as vmaddrs.

    Swift often emits duplicate literals and the universal binary carries one
    copy per architecture, so scan each slice and keep the one whose addresses
    actually appear in the disassembly.
    """
    data = open(binary, "rb").read()
    encoded = needle.encode()
    found: list[int] = []
    for offset, size in slices(binary):
        start = offset
        end = offset + size
        at = data.find(encoded, start, end)
        while at >= 0:
            found.append(vmaddr + (at - offset - fileoff))
            at = data.find(encoded, at + 1, end)
    if not found:
        raise SystemExit(f"string not found: {needle!r}")
    return found


def scan(lines: list[str], target: int, limit: int) -> list[str]:
    regs: dict[str, tuple[int, int]] = {}
    hits: list[str] = []
    for index, line in enumerate(lines):
        match = ADRP.match(line)
        if match:
            regs[match.group(2)] = (int(match.group(3), 16), index)
            continue
        match = ADD.match(line)
        if not match:
            continue
        dst, src, imm = match.group(2), match.group(3), int(match.group(4), 16)
        base = regs.get(src)
        if base is None:
            continue
        address, at = base
        # adrp/add are adjacent; a stale register would be a false positive.
        if index - at > 3:
            continue
        if address + imm != target:
            continue
        annotated = ""
        for follow in lines[index : index + 6]:
            if "literal pool" in follow:
                annotated = follow.split(";", 1)[-1].strip()
                break
        hits.append(f"{match.group(1)}  {annotated}")
        if len(hits) >= limit:
            break
    return hits


def main() -> int:
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    binary, needle = sys.argv[1], sys.argv[2]
    limit = 50
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    vmaddr, fileoff = text_segment(binary)
    targets = find_strings(binary, needle, vmaddr, fileoff)
    print("string copies: " + ", ".join(f"0x{target:x}" for target in targets))
    lines = disassembly(binary)
    seen: set[str] = set()
    hits: list[str] = []
    for target in targets:
        for hit in scan(lines, target, limit):
            if hit not in seen:
                seen.add(hit)
                hits.append(hit)
    if not hits:
        print("no adrp/add reference found (literal-pool or Swift-metadata access)")
        return 1
    print("\n".join(hits))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
