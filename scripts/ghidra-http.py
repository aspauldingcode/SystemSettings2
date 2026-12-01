#!/usr/bin/env python3
"""Query the GhidraVibe headless analysis engine over HTTP.

The MCP hosts expose richer tools, but the engine at :8089 also answers plain
GET requests. When MCP namespaces are unavailable this is the supported path
(see `.agents/skills/ghidra-vibe/SKILL.md`).

  ghidra-http.py functions <regex>     list matching symbols + addresses
  ghidra-http.py decompile <regex|addr>  decompile the first match
  ghidra-http.py exports <regex>       list matching exports
  ghidra-http.py strings <regex>       list matching program strings
"""
import argparse
import re
import sys
import urllib.parse
import urllib.request

BASE = 'http://127.0.0.1:8089'


def get(path, **params):
    url = f'{BASE}/{path}'
    if params:
        url += '?' + urllib.parse.urlencode(params)
    with urllib.request.urlopen(url, timeout=120) as response:
        return response.read().decode('utf-8', 'replace')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('command', choices=['functions', 'decompile', 'exports', 'strings'])
    parser.add_argument('pattern')
    args = parser.parse_args()

    if args.command in ('functions', 'exports'):
        text = get('list_functions' if args.command == 'functions' else 'list_exports')
        matcher = re.compile(args.pattern, re.IGNORECASE)
        hits = 0
        for line in text.splitlines():
            if matcher.search(line):
                print(line)
                hits += 1
        if not hits:
            print(f'no {args.command} match {args.pattern!r}', file=sys.stderr)
            return 1
        return 0

    if args.command == 'strings':
        text = get('list_strings')
        matcher = re.compile(args.pattern, re.IGNORECASE)
        hits = 0
        for line in text.splitlines():
            if matcher.search(line):
                print(line)
                hits += 1
        if not hits:
            print(f'no string match {args.pattern!r}', file=sys.stderr)
            return 1
        return 0

    # decompile
    target = args.pattern
    if not re.fullmatch(r'(0x)?[0-9a-fA-F]+', target):
        text = get('list_functions')
        matcher = re.compile(target, re.IGNORECASE)
        addresses = [line.rsplit(' at ', 1)[1].strip()
                     for line in text.splitlines()
                     if ' at ' in line and matcher.search(line)]
        if not addresses:
            print(f'no function match {target!r}', file=sys.stderr)
            return 1
        target = addresses[0]
        print(f'/* {args.pattern} -> {target} */')
    print(get('decompile_function', address=target))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
