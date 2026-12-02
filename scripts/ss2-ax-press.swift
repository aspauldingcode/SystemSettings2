#!/usr/bin/env swift
import ApplicationServices
import Foundation

// Press one Accessibility element in System Settings (or a given pid).
// Usage: ss2-ax-press <role> <match> [pid]
//   role  AXButton | AXRow | AXStaticText | AXPopUpButton | any
//   match exact AXDescription, AXTitle, AXValue, or AXIdentifier

func axAttr(_ el: AXUIElement, _ attr: CFString) -> CFTypeRef? {
  var value: CFTypeRef?
  return AXUIElementCopyAttributeValue(el, attr, &value) == .success ? value : nil
}

func axChildren(_ el: AXUIElement) -> [AXUIElement] {
  var out: [AXUIElement] = []
  for name in [
    kAXChildrenAttribute as CFString,
    kAXWindowsAttribute as CFString,
    "AXChildrenInNavigationOrder" as CFString,
    "AXContents" as CFString,
    "AXSheets" as CFString,
  ] {
    if let kids = axAttr(el, name) as? [AXUIElement] {
      for kid in kids where !out.contains(where: { CFEqual($0, kid) }) {
        out.append(kid)
      }
    }
  }
  return out
}

func text(_ el: AXUIElement, _ attr: CFString) -> String? {
  axAttr(el, attr) as? String
}

func matches(_ el: AXUIElement, role: String, needle: String) -> Bool {
  if role != "any" {
    guard text(el, kAXRoleAttribute as CFString) == role else { return false }
  }
  for attr in [
    kAXDescriptionAttribute as CFString,
    kAXTitleAttribute as CFString,
    kAXValueAttribute as CFString,
    kAXIdentifierAttribute as CFString,
  ] {
    if text(el, attr) == needle { return true }
  }
  return false
}

func find(_ el: AXUIElement, role: String, needle: String, depth: Int, count: inout Int) -> AXUIElement? {
  if count > 40000 { return nil }
  count += 1
  if matches(el, role: role, needle: needle) { return el }
  if depth > 60 { return nil }
  for kid in axChildren(el) {
    if let hit = find(kid, role: role, needle: needle, depth: depth + 1, count: &count) {
      return hit
    }
  }
  return nil
}

let argv = CommandLine.arguments
var operands = Array(argv.dropFirst())
if let dash = operands.lastIndex(of: "--") {
  operands = Array(operands[(dash + 1)...])
}
guard operands.count >= 2 else {
  fputs("usage: ss2-ax-press <role> <match> [pid]\n", stderr)
  exit(2)
}
let role = operands[0]
let needle = operands[1]
var pid: pid_t = 0
if operands.count > 2, let value = pid_t(operands[2]) {
  pid = value
} else {
  let task = Process()
  task.executableURL = URL(fileURLWithPath: "/usr/bin/pgrep")
  task.arguments = ["-x", "System Settings"]
  let pipe = Pipe()
  task.standardOutput = pipe
  try task.run()
  task.waitUntilExit()
  let data = pipe.fileHandleForReading.readDataToEndOfFile()
  let s = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
  pid = pid_t(s.components(separatedBy: "\n").first ?? "") ?? 0
}
guard pid > 0 else {
  fputs("System Settings not running\n", stderr)
  exit(2)
}
let app = AXUIElementCreateApplication(pid)
var count = 0
guard let target = find(app, role: role, needle: needle, depth: 0, count: &count) else {
  fputs("not found: \(role) \(needle) (scanned \(count))\n", stderr)
  exit(3)
}
let err = AXUIElementPerformAction(target, kAXPressAction as CFString)
if err != .success {
  // Remote-view proxies often reject AXPress. Fall back to a real click at
  // the element's center, which the hosting view routes to the extension.
  var point = CGPoint.zero
  var size = CGSize.zero
  if let value = axAttr(target, kAXPositionAttribute as CFString) {
    AXValueGetValue(value as! AXValue, .cgPoint, &point)
  }
  if let value = axAttr(target, kAXSizeAttribute as CFString) {
    AXValueGetValue(value as! AXValue, .cgSize, &size)
  }
  if size.width > 0, size.height > 0 {
    let center = CGPoint(x: point.x + size.width / 2, y: point.y + size.height / 2)
    let source = CGEventSource(stateID: .hidSystemState)
    CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: center, mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(80_000)
    CGEvent(mouseEventSource: source, mouseType: .leftMouseDown, mouseCursorPosition: center, mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(80_000)
    CGEvent(mouseEventSource: source, mouseType: .leftMouseUp, mouseCursorPosition: center, mouseButton: .left)?.post(tap: .cghidEventTap)
    print("clicked \(role) \(needle) at \(Int(center.x)),\(Int(center.y))")
    exit(0)
  }
  fputs("press failed: \(err.rawValue)\n", stderr)
  exit(4)
}
print("pressed \(role) \(needle)")
