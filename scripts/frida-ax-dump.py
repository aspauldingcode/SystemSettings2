#!/usr/bin/env python3
"""Dump one process's Accessibility tree in-process with Frida.

The out-of-process AX bridge can block forever on a wedged ExtensionKit pane
(Desktop & Dock on Golden Gate 27.2.1). This attaches to the target pid, sets a
short AX messaging timeout, and walks a fixed attribute set, so a slow element
fails instead of hanging the sweep.

  sudo frida-ax-dump.py --pid 1234 --out artifacts/view-dumps/desktop-dock-appex-ax.txt
"""
import argparse
import sys

try:
    import frida
except ImportError:
    sys.exit('frida python module is not installed')

JS = r'''
const MAX_NODES = 6000;
const MAX_DEPTH = 40;

const appServices = Process.getModuleByName('ApplicationServices');
const cf = Process.getModuleByName('CoreFoundation');

const AXUIElementCreateApplication = new NativeFunction(
    appServices.getExportByName('AXUIElementCreateApplication'), 'pointer', ['int']);
const AXUIElementSetMessagingTimeout = new NativeFunction(
    appServices.getExportByName('AXUIElementSetMessagingTimeout'), 'int', ['pointer', 'double']);
const AXUIElementCopyAttributeValue = new NativeFunction(
    appServices.getExportByName('AXUIElementCopyAttributeValue'), 'int',
    ['pointer', 'pointer', 'pointer']);
const CFStringCreateWithCString = new NativeFunction(
    cf.getExportByName('CFStringCreateWithCString'), 'pointer', ['pointer', 'pointer', 'uint']);
const CFRelease = new NativeFunction(cf.getExportByName('CFRelease'), 'void', ['pointer']);
const CFArrayGetCount = new NativeFunction(
    cf.getExportByName('CFArrayGetCount'), 'long', ['pointer']);
const CFArrayGetValueAtIndex = new NativeFunction(
    cf.getExportByName('CFArrayGetValueAtIndex'), 'pointer', ['pointer', 'long']);
const CFGetTypeID = new NativeFunction(cf.getExportByName('CFGetTypeID'), 'ulong', ['pointer']);
const CFStringGetTypeID = new NativeFunction(cf.getExportByName('CFStringGetTypeID'), 'ulong', []);
const CFNumberGetTypeID = new NativeFunction(cf.getExportByName('CFNumberGetTypeID'), 'ulong', []);
const CFBooleanGetTypeID = new NativeFunction(cf.getExportByName('CFBooleanGetTypeID'), 'ulong', []);
const CFStringGetCString = new NativeFunction(
    cf.getExportByName('CFStringGetCString'), 'bool', ['pointer', 'pointer', 'long', 'uint']);
const CFStringGetMaximumSizeForEncoding = new NativeFunction(
    cf.getExportByName('CFStringGetMaximumSizeForEncoding'), 'long', ['long', 'uint']);
const CFNumberIsFloatType = new NativeFunction(
    cf.getExportByName('CFNumberIsFloatType'), 'bool', ['pointer']);
const CFNumberGetValue = new NativeFunction(
    cf.getExportByName('CFNumberGetValue'), 'bool', ['pointer', 'int', 'pointer']);
const CFBooleanGetValue = new NativeFunction(
    cf.getExportByName('CFBooleanGetValue'), 'bool', ['pointer']);

function cfstring(text) {
  return CFStringCreateWithCString(NULL, Memory.allocUtf8String(text), 0x08000100);
}

function value(ptr) {
  if (ptr.isNull()) return null;
  const type = Number(CFGetTypeID(ptr));
  if (type === Number(CFStringGetTypeID())) {
    const size = Number(CFStringGetMaximumSizeForEncoding(1024, 0x08000100)) + 1;
    const buffer = Memory.alloc(size);
    if (CFStringGetCString(ptr, buffer, size, 0x08000100)) {
      return buffer.readUtf8String();
    }
    return '<cfstring>';
  }
  if (type === Number(CFNumberGetTypeID())) {
    const out = Memory.alloc(8);
    if (CFNumberIsFloatType(ptr)) {
      CFNumberGetValue(ptr, 6 /* Float64 */, out);
      return String(out.readDouble());
    }
    CFNumberGetValue(ptr, 4 /* SInt64 */, out);
    return String(out.readInt64());
  }
  if (type === Number(CFBooleanGetTypeID())) {
    return CFBooleanGetValue(ptr) ? 'true' : 'false';
  }
  return '<cf:' + type + '>';
}

const ATTRS = ['AXRole', 'AXSubrole', 'AXTitle', 'AXDescription', 'AXValue',
               'AXIdentifier', 'AXChildren'];

function copy(el, name) {
  const key = cfstring(name);
  const out = Memory.alloc(Process.pointerSize);
  out.writePointer(NULL);
  const err = AXUIElementCopyAttributeValue(el, key, out);
  CFRelease(key);
  if (err !== 0) return null;
  return out.readPointer();
}

function walk(el, depth, lines, state) {
  if (state.done || depth > MAX_DEPTH) return;
  state.count += 1;
  if (state.count > MAX_NODES) { state.done = true; return; }
  const fields = [];
  for (const name of ATTRS) {
    if (name === 'AXChildren') continue;
    const ptr = copy(el, name);
    if (ptr !== null && !ptr.isNull()) {
      const v = value(ptr);
      if (v !== null && v !== '') fields.push(name + '=' + v);
      CFRelease(ptr);
    }
  }
  lines.push('  '.repeat(depth) + fields.join(' | '));
  const children = copy(el, 'AXChildren');
  if (children === null || children.isNull()) return;
  const count = CFArrayGetCount(children);
  for (let i = 0; i < count && !state.done; i++) {
    const child = CFArrayGetValueAtIndex(children, i);
    if (child.isNull()) continue;
    walk(child, depth + 1, lines, state);
  }
  CFRelease(children);
}

rpc.exports = {
  dump: function () {
    const app = AXUIElementCreateApplication(Process.id);
    if (app.isNull()) return 'AXUIElementCreateApplication failed';
    AXUIElementSetMessagingTimeout(app, 1.0);
    const lines = [];
    const state = {count: 0, done: false};
    walk(app, 0, lines, state);
    CFRelease(app);
    lines.push('# ax_nodes=' + state.count + (state.done ? ' truncated' : ''));
    return lines.join('\n');
  }
};
'''


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--pid', type=int, required=True)
    parser.add_argument('--out', required=True)
    args = parser.parse_args()

    session = frida.attach(args.pid)
    script = session.create_script(JS)
    script.load()
    text = script.exports_sync.dump()
    with open(args.out, 'w', encoding='utf-8') as handle:
        handle.write(text + '\n')
    print(f'wrote {args.out} ({len(text.splitlines())} lines)')
    session.detach()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
