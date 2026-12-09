#!/usr/bin/env swift
import ApplicationServices
import Foundation

// External recursive AX dump of System Settings (no inject required).
// Usage: ss2-ax-dump <out.txt> [pid]

func axAttr(_ el: AXUIElement, _ attr: CFString) -> CFTypeRef? {
  var value: CFTypeRef?
  let err = AXUIElementCopyAttributeValue(el, attr, &value)
  return err == .success ? value : nil
}

func axChildren(_ el: AXUIElement) -> [AXUIElement] {
  var out: [AXUIElement] = []
  for name in [
    kAXChildrenAttribute as CFString,
    kAXWindowsAttribute as CFString,
    "AXChildrenInNavigationOrder" as CFString,
    "AXContents" as CFString,
  ] as [CFString] {
    if let kids = axAttr(el, name) as? [AXUIElement] {
      for kid in kids where !out.contains(where: { CFEqual($0, kid) }) {
        out.append(kid)
      }
    }
  }
  return out
}

func dump(_ el: AXUIElement, depth: Int, file: FileHandle, count: inout Int) {
  if count > 25000 { return }
  count += 1
  let indent = String(repeating: "  ", count: depth)
  var line = indent + "AX"
  if let role = axAttr(el, kAXRoleAttribute as CFString) as? String { line += " role=\(role)" }
  if let sub = axAttr(el, kAXSubroleAttribute as CFString) as? String { line += " subrole=\(sub)" }
  if let title = axAttr(el, kAXTitleAttribute as CFString) as? String { line += " title=\(title)" }
  if let value = axAttr(el, kAXValueAttribute as CFString) {
    let s = "\(value)"
    if s.count < 240 { line += " value=\(s)" }
  }
  if let desc = axAttr(el, kAXDescriptionAttribute as CFString) as? String { line += " desc=\(desc)" }
  if let ident = axAttr(el, kAXIdentifierAttribute as CFString) as? String { line += " id=\(ident)" }
  line += "\n"
  if let data = line.data(using: .utf8) { file.write(data) }

  // Stop the `AXApplication -> AXApplication` self-loop Golden Gate exposes.
  if depth > 0, (axAttr(el, kAXRoleAttribute as CFString) as? String) == "AXApplication" {
    return
  }
  if let children = axChildren(el) as [AXUIElement]? {
    for child in children {
      dump(child, depth: depth + 1, file: file, count: &count)
    }
  }
}

// Swift 6.3 `swift script.swift args` puts compiler flags in CommandLine.arguments
// and the real operands after `--`.
let userArgs: [String] = {
  let argv = CommandLine.arguments
  if let dash = argv.lastIndex(of: "--") {
    return Array(argv[(dash + 1)...])
  }
  return Array(argv.dropFirst())
}()
let outPath = userArgs.first ?? "/tmp/ss2-ax.txt"
var pid: pid_t = 0
if userArgs.count > 1 {
  pid = pid_t(userArgs[1]) ?? 0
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

FileManager.default.createFile(atPath: outPath, contents: nil)
guard let fh = FileHandle(forWritingAtPath: outPath) else { exit(3) }
try? fh.truncate(atOffset: 0)
let header = "# ss2 external AX dump\n# pid=\(pid)\n# time=\(Date())\n\n"
fh.write(header.data(using: .utf8)!)
let app = AXUIElementCreateApplication(pid)
var count = 0
// Golden Gate's `System Settings` exposes the application element as its own
// child (AXApplication -> AXApplication -> ...), so dumping from the app burns
// the 25k node budget before the pane content. Start from the windows instead.
let windows = axAttr(app, kAXWindowsAttribute as CFString) as? [AXUIElement] ?? []
for window in windows {
  dump(window, depth: 0, file: fh, count: &count)
}
fh.write("\n# ax_nodes=\(count)\n".data(using: .utf8)!)
try fh.close()
print("wrote \(outPath) nodes=\(count)")
