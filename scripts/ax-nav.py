#!/usr/bin/env python3
"""Navigate and dump System Settings panes through the Accessibility API.

The agent-device runner can stop accepting commands (its tap path dies with
`CGS_REQUIRE_INIT`, `Assertion failed: (did_initialize)`), which blocks every
click-based inventory. This script talks to the Accessibility API directly: no
runner, no XCUITest, no snapshot service. It only ever presses a row the caller
names, so it stays navigation-only.

  python3 scripts/ax-nav.py --dump out.txt
  python3 scripts/ax-nav.py --press 'Location Services' --dump out.txt
  python3 scripts/ax-nav.py --rows

Requires the calling process to be accessibility trusted.
"""
import argparse
import ctypes
import ctypes.util
import json
import subprocess
import sys
import time

AX = ctypes.CDLL(ctypes.util.find_library('ApplicationServices'))
CF = ctypes.CDLL(ctypes.util.find_library('CoreFoundation'))

AX.AXUIElementCreateApplication.restype = ctypes.c_void_p
AX.AXUIElementCreateApplication.argtypes = [ctypes.c_int]
AX.AXUIElementSetMessagingTimeout.restype = ctypes.c_int
AX.AXUIElementSetMessagingTimeout.argtypes = [ctypes.c_void_p, ctypes.c_double]
AX.AXUIElementCopyAttributeValue.restype = ctypes.c_int
AX.AXUIElementCopyAttributeValue.argtypes = [
    ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
AX.AXUIElementCopyActionNames.restype = ctypes.c_int
AX.AXUIElementCopyActionNames.argtypes = [
    ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
AX.AXUIElementPerformAction.restype = ctypes.c_int
AX.AXUIElementPerformAction.argtypes = [ctypes.c_void_p, ctypes.c_void_p]

CF.CFStringCreateWithCString.restype = ctypes.c_void_p
CF.CFStringCreateWithCString.argtypes = [ctypes.c_void_p, ctypes.c_char_p,
                                         ctypes.c_uint]
CF.CFArrayGetCount.restype = ctypes.c_long
CF.CFArrayGetCount.argtypes = [ctypes.c_void_p]
CF.CFArrayGetValueAtIndex.restype = ctypes.c_void_p
CF.CFArrayGetValueAtIndex.argtypes = [ctypes.c_void_p, ctypes.c_long]
CF.CFGetTypeID.restype = ctypes.c_ulong
CF.CFGetTypeID.argtypes = [ctypes.c_void_p]
CF.CFStringGetTypeID.restype = ctypes.c_ulong
CF.CFNumberGetTypeID.restype = ctypes.c_ulong
CF.CFBooleanGetTypeID.restype = ctypes.c_ulong
CF.CFBooleanGetValue.restype = ctypes.c_bool
CF.CFBooleanGetValue.argtypes = [ctypes.c_void_p]
CF.CFStringGetCString.restype = ctypes.c_bool
CF.CFStringGetCString.argtypes = [ctypes.c_void_p, ctypes.c_char_p,
                                  ctypes.c_long, ctypes.c_uint]
CF.CFStringGetMaximumSizeForEncoding.restype = ctypes.c_long
CF.CFStringGetMaximumSizeForEncoding.argtypes = [ctypes.c_long, ctypes.c_uint]
CF.CFNumberGetValue.restype = ctypes.c_bool
CF.CFNumberGetValue.argtypes = [ctypes.c_void_p, ctypes.c_int,
                                ctypes.POINTER(ctypes.c_double)]
CF.CFNumberIsFloatType.restype = ctypes.c_bool
CF.CFNumberIsFloatType.argtypes = [ctypes.c_void_p]


def _key(name):
    return CF.CFStringCreateWithCString(None, name.encode(), 0x8000100)


KAX = {name: _key(name) for name in (
    'AXRole', 'AXTitle', 'AXDescription', 'AXValue', 'AXIdentifier', 'AXHelp',
    'AXChildren', 'AXRoleDescription', 'AXEnabled', 'AXWindows',
    'AXMainWindow', 'AXFocusedWindow')}
KAX_PRESS = _key('AXPress')
KAX_CANCEL = _key('AXCancel')
TEXT_KINDS = None  # filled after type ids are known
SAFE_NAVIGATION_LABELS = frozenset((
    'Location Services', 'Contacts', 'Calendars', 'Reminders', 'Photos',
    'Bluetooth', 'Local Network', 'Microphone', 'Camera', 'Motion & Fitness',
    'Home', 'Speech Recognition', 'Media & Apple Music', 'Files & Folders',
    'Full Disk Access', 'Focus', 'Focus_Navigator', 'Input Monitoring',
    'Remote Desktop', 'Screen & System Audio Recording',
    'Passkeys Access for Web Browsers', 'Automation', 'App Management',
    'Developer Tools', 'Paste from Other Apps', 'Analytics & Improvements',
    'Apple Advertising', 'Location Access Report', 'FileVault', 'Lockdown Mode',
    'Sensitive Content Warning', 'Accessories',
    'Background Security Improvements', 'System Extensions', 'Profiles',
    'Apple Intelligence Report', 'Advanced…', 'Privacy Indicators',
    'Blocked Contacts', 'Device Control and Data Access', 'Go Back',
    'Privacy & Security',
))


def cstr(ptr):
    kind = CF.CFGetTypeID(ptr)
    if kind == CF.CFStringGetTypeID():
        size = CF.CFStringGetMaximumSizeForEncoding(4096, 0x08000100) + 1
        buf = ctypes.create_string_buffer(size)
        if CF.CFStringGetCString(ptr, buf, size, 0x08000100):
            return buf.value.decode('utf-8', 'replace')
        return None
    if kind == CF.CFNumberGetTypeID():
        out = ctypes.c_double()
        if CF.CFNumberIsFloatType(ptr):
            CF.CFNumberGetValue(ptr, 6, ctypes.byref(out))
            return str(out.value)
        CF.CFNumberGetValue(ptr, 4, ctypes.byref(out))
        return str(int(out.value))
    if kind == CF.CFBooleanGetTypeID():
        return 'true' if CF.CFBooleanGetValue(ptr) else 'false'
    return None


def attr(el, key):
    """Attribute value: str for scalars, int handle for arrays/elements."""
    out = ctypes.c_void_p()
    if AX.AXUIElementCopyAttributeValue(el, key, ctypes.byref(out)) != 0:
        return None
    if not out.value:
        return None
    text = cstr(out.value)
    if text is not None:
        return text
    return out.value


def actions(el):
    out = ctypes.c_void_p()
    if AX.AXUIElementCopyActionNames(el, ctypes.byref(out)) != 0 or not out.value:
        return []
    count = CF.CFArrayGetCount(out.value)
    return [cstr(CF.CFArrayGetValueAtIndex(out.value, i)) for i in range(count)]


def children(el):
    value = attr(el, KAX['AXChildren'])
    if not isinstance(value, int):
        return []
    count = CF.CFArrayGetCount(value)
    return [CF.CFArrayGetValueAtIndex(value, i) for i in range(count)]


def root_for(name='System Settings'):
    text = subprocess.run(['pgrep', '-x', name], capture_output=True, text=True)
    pids = [int(p) for p in text.stdout.split() if p.strip()]
    if not pids:
        return None, None
    app = AX.AXUIElementCreateApplication(pids[0])
    AX.AXUIElementSetMessagingTimeout(app, 3.0)
    # On macOS 26 the application's AXChildren points back at the application,
    # so walking from it recurses forever. Seed from the window list instead.
    root = app
    out = ctypes.c_void_p()
    for index, key in enumerate((KAX['AXFocusedWindow'], KAX['AXMainWindow'],
                                 KAX['AXWindows'])):
        if AX.AXUIElementCopyAttributeValue(app, key, ctypes.byref(out)) != 0:
            continue
        if index == 2:
            count = CF.CFArrayGetCount(out.value)
            if count == 0:
                continue
            root = CF.CFArrayGetValueAtIndex(out.value, 0)
        else:
            root = out.value
        if root:
            break
    AX.AXUIElementSetMessagingTimeout(root, 3.0)
    return pids[0], root


MENU_ROLES = ('AXMenuBar', 'AXMenu', 'AXMenuItem', 'AXMenuBarItem')


def is_menu(role):
    """Menus are app-global; a leaked open menu must not shadow pane rows."""
    return role in MENU_ROLES


def cancel_menus(root):
    """Dismiss an open menu so row lookups see the pane, not the menu tree."""
    def find(el, depth=0):
        if depth > 6:
            return None
        if attr(el, KAX['AXRole']) == 'AXMenuBar':
            return el
        for child in children(el):
            if child:
                found = find(child, depth + 1)
                if found:
                    return found
        return None

    bar = find(root)
    if bar is None:
        return False
    if 'AXCancel' not in actions(bar):
        return False
    return AX.AXUIElementPerformAction(bar, KAX_CANCEL) == 0


def scroll_area(root, title=None):
    """The content scroll area (the sidebar is titled `Sidebar`)."""
    def find(el, depth=0):
        if depth > 30:
            return None
        if attr(el, KAX['AXRole']) == 'AXScrollArea':
            desc = attr(el, KAX['AXDescription'])
            if title is None or desc == title:
                if 'AXScrollDownByPage' in actions(el) or title is not None:
                    return el
        for child in children(el):
            if child:
                found = find(child, depth + 1)
                if found:
                    return found
        return None

    return find(root)


def scroll(root, pages=1, direction='down', title=None):
    """Page the content scroll area; SwiftUI lists virtualise off-screen rows."""
    area = scroll_area(root, title)
    if area is None:
        return False
    action = ('AXScrollDownByPage' if direction == 'down'
              else 'AXScrollUpByPage')
    if action not in actions(area):
        return False
    key = _key(action)
    for _ in range(pages):
        if AX.AXUIElementPerformAction(area, key) != 0:
            return False
        time.sleep(0.35)
    return True


def nodes(root, max_depth=40, max_nodes=20000):
    """Flatten the accessibility tree into dicts with a depth marker."""
    out = []

    def walk(el, depth):
        if depth > max_depth or len(out) >= max_nodes:
            return
        entry = {'depth': depth, 'role': attr(el, KAX['AXRole'])}
        if is_menu(entry['role']):
            return
        for field in ('AXTitle', 'AXDescription', 'AXValue', 'AXIdentifier',
                      'AXEnabled'):
            value = attr(el, KAX[field])
            if isinstance(value, str) and value != '':
                entry[field] = value
        acts = [a for a in actions(el) if a]
        if acts:
            entry['actions'] = acts
        out.append(entry)
        for child in children(el):
            if child:
                walk(child, depth + 1)

    walk(root, 0)
    return out


def render(entries):
    lines = []
    for entry in entries:
        fields = [f"{k}={v}" for k, v in entry.items()
                  if k != 'depth' and k != 'actions']
        if 'actions' in entry:
            fields.append('actions=' + ','.join(entry['actions']))
        lines.append('  ' * entry['depth'] + ' | '.join(fields))
    lines.append(f'# ax_nodes={len(entries)}')
    return '\n'.join(lines)


def label_of(entry):
    """Human row label: title first, then description (SwiftUI rows)."""
    for field in ('AXTitle', 'AXDescription', 'AXIdentifier'):
        value = entry.get(field)
        if value:
            return value
    return ''


def matches(actual, wanted):
    return (actual == wanted or actual.startswith(wanted + ',')
            or actual.startswith(wanted + ' '))


def find_node(entries, wanted, roles=None):
    for entry in entries:
        if roles and entry.get('role') not in roles:
            continue
        if (matches(label_of(entry), wanted)
                or matches(entry.get('AXIdentifier', ''), wanted)):
            return entry
    return None


def press_title(wanted, roles=('AXButton', 'AXCell', 'AXRow', 'AXLink'),
                wait=1.6, timeout=3.0, app='System Settings'):
    """Press the first matching row and return (ok, reason)."""
    if wanted not in SAFE_NAVIGATION_LABELS:
        return False, 'label is outside the read-only navigation allowlist'
    pid, root = root_for(app)
    if not root:
        return False, 'app not running'
    AX.AXUIElementSetMessagingTimeout(root, timeout)
    cancel_menus(root)
    entry = None
    for attempt in range(6):
        entry = find_node(nodes(root), wanted, roles)
        if entry is not None:
            break
        time.sleep(0.4 + 0.2 * attempt)
    if entry is None:
        return False, 'row not found'
    # Re-resolve the element: entries do not keep their AX handle.
    target = _resolve(root, wanted, roles)
    if target is None:
        return False, 'row handle not found'
    if 'AXPress' not in actions(target):
        return False, 'row has no AXPress'
    result = AX.AXUIElementPerformAction(target, KAX_PRESS)
    if result != 0:
        return False, f'AXPress failed ({result})'
    time.sleep(wait)
    return True, 'ok'


def _resolve(el, wanted, roles, depth=0, max_depth=40):
    if depth > max_depth:
        return None
    role = attr(el, KAX['AXRole'])
    if is_menu(role):
        return None
    if not roles or role in roles:
        for field in ('AXTitle', 'AXDescription', 'AXIdentifier'):
            value = attr(el, KAX[field])
            if isinstance(value, str) and matches(value, wanted):
                return el
    for child in children(el):
        if child:
            found = _resolve(child, wanted, roles, depth + 1, max_depth)
            if found:
                return found
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--dump', help='write the AX tree here')
    parser.add_argument('--press', help='row title to press before dumping')
    parser.add_argument('--rows', action='store_true',
                        help='print one navigable row per line')
    parser.add_argument('--json', action='store_true',
                        help='emit the captured nodes as JSON')
    parser.add_argument('--app', default='System Settings')
    parser.add_argument('--wait', type=float, default=1.6)
    parser.add_argument('--timeout', type=float, default=3.0)
    args = parser.parse_args()

    pid, root = root_for(args.app)
    if not root:
        print(f'no process named {args.app!r}', file=sys.stderr)
        return 1
    AX.AXUIElementSetMessagingTimeout(root, args.timeout)
    cancel_menus(root)

    if args.press:
        ok, reason = press_title(args.press, wait=args.wait,
                                 timeout=args.timeout, app=args.app)
        if not ok:
            print(f'press {args.press!r}: {reason}', file=sys.stderr)
            return 2

    entries = nodes(root)
    if args.rows:
        for entry in entries:
            if 'AXPress' in entry.get('actions', []):
                label = label_of(entry)
                if label:
                    print(label)
    text = json.dumps(entries, ensure_ascii=False, indent=2) if args.json else render(entries)
    if args.dump:
        with open(args.dump, 'w', encoding='utf-8') as handle:
            handle.write(text + '\n')
        if not args.json:
            print(f'wrote {args.dump} ({len(entries)} nodes)')
    elif not args.rows:
        print(text)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
