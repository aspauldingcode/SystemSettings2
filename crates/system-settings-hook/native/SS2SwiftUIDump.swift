import AppKit
import ApplicationServices
import Foundation

// Recursive SwiftUI + AppKit hosting dump for System Settings RE.
// Injected arm64e dylib. Discovery only.

private enum SS2Dump {
  static let maxNodes = 40_000
  static let maxDepth = 32
  static let maxDesc = 220
  static let maxChildren = 64

  static let skipLabels: Set<String> = [
    "superclass", "some", // unwrapped separately
  ]

  static func log(_ line: String) {
    let path = ProcessInfo.processInfo.environment["SS2_HOOK_LOG"] ?? "/tmp/ss2-hook.log"
    if let h = FileHandle(forWritingAtPath: path) {
      h.seekToEndOfFile()
      h.write((line + "\n").data(using: .utf8)!)
      try? h.close()
    } else {
      FileManager.default.createFile(atPath: path, contents: (line + "\n").data(using: .utf8))
    }
  }

  static func dumpDir() -> URL {
    let p = ProcessInfo.processInfo.environment["SS2_VIEW_DUMP_DIR"] ?? "/tmp/ss2-view-dumps"
    let url = URL(fileURLWithPath: p)
    try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
  }

  static func requestPath() -> String {
    ProcessInfo.processInfo.environment["SS2_VIEW_DUMP_REQUEST"] ?? "/tmp/ss2-dump.request"
  }

  static func safeName(_ s: String) -> String {
    String(s.map { c in
      c.isLetter || c.isNumber || c == "-" || c == "_" ? c : Character("_")
    }.prefix(80))
  }

  static func hasVisibleWindows() -> Bool {
    let check = { NSApplication.shared.windows.contains { $0.isVisible } }
    if Thread.isMainThread {
      return check()
    }
    var visible = false
    DispatchQueue.main.sync {
      visible = check()
    }
    return visible
  }

  static func isAction(_ label: String) -> Bool {
    [
      "press-button:", "press:", "toggle-id:", "toggle:", "activate:", "select:",
      "menu:", "field:", "focus:", "popup-id:", "popup:",
    ].contains { label.hasPrefix($0) }
  }

  static func run(label: String) {
    let work = {
      let stamp = Int(Date().timeIntervalSince1970)
      let pid = ProcessInfo.processInfo.processIdentifier
      let path = dumpDir().appendingPathComponent("\(safeName(label))-\(stamp)-\(pid)-swiftui.txt")
      FileManager.default.createFile(atPath: path.path, contents: nil)
      guard let out = FileHandle(forWritingAtPath: path.path) else {
        log("swiftui-dump failed open \(path.path)")
        return
      }
      func w(_ s: String) {
        out.write((s + "\n").data(using: .utf8)!)
      }

      w("# ss2 recursive SwiftUI view dump")
      w("# label=\(label)")
      w("# pid=\(ProcessInfo.processInfo.processIdentifier)")
      w("# time=\(Date())")
      w("")

      let windows = NSApplication.shared.windows
      w("## NSWindow count=\(windows.count)")
      var viewCount = 0
      var swiftCount = 0
      for (i, window) in windows.enumerated() {
        w("")
        w("### WINDOW[\(i)] title=\(window.title) class=\(NSStringFromClass(type(of: window))) visible=\(window.isVisible) sheet=\(window.isSheet)")
        if let content = window.contentView {
          dumpNSView(content, depth: 1, file: &viewCount, swiftUI: &swiftCount, write: w)
        }
        for sheet in window.sheets {
          w("#### SHEET title=\(sheet.title)")
          if let content = sheet.contentView {
            dumpNSView(content, depth: 1, file: &viewCount, swiftUI: &swiftCount, write: w)
          }
        }
      }
      w("")
      w("# nsview_nodes=\(viewCount) swiftui_mirror_nodes=\(swiftCount)")

      w("")
      w("## Accessibility tree (host — includes remote ExtensionKit content)")
      var axCount = 0
      let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
      dumpAX(app, depth: 0, count: &axCount, write: w)
      w("")
      w("# ax_nodes=\(axCount)")

      try? out.close()
      log("swiftui-dump label=\(label) path=\(path.path) views=\(viewCount) swift=\(swiftCount) ax=\(axCount)")
    }

    if Thread.isMainThread {
      work()
    } else {
      DispatchQueue.main.sync(execute: work)
    }
  }

  static func indent(_ depth: Int) -> String {
    String(repeating: "  ", count: depth)
  }

  static func shortDesc(_ value: Any) -> String {
    let s = String(describing: value)
      .replacingOccurrences(of: "\n", with: " ")
      .trimmingCharacters(in: .whitespacesAndNewlines)
    if s.count <= maxDesc { return s }
    return String(s.prefix(maxDesc)) + "…"
  }

  static func dumpNSView(
    _ view: NSView,
    depth: Int,
    file count: inout Int,
    swiftUI: inout Int,
    write: (String) -> Void
  ) {
    guard depth <= maxDepth, count < maxNodes else { return }
    count += 1
    let cls = NSStringFromClass(type(of: view))
    let frame = view.frame
    var line =
      "\(indent(depth))VIEW class=\(cls) frame=(\(String(format: "%.1f", frame.origin.x)),\(String(format: "%.1f", frame.origin.y)) \(String(format: "%.1f", frame.size.width))x\(String(format: "%.1f", frame.size.height))) hidden=\(view.isHidden ? 1 : 0)"
    if let id = view.identifier?.rawValue, !id.isEmpty { line += " ident=\(id)" }
    if let button = view as? NSButton {
      let t = button.title
      if !t.isEmpty { line += " button=\(t) state=\(button.state.rawValue)" }
    }
    if let field = view as? NSTextField {
      let t = field.stringValue
      if !t.isEmpty, t.count < 300 { line += " text=\(t)" }
    }
    if let pop = view as? NSPopUpButton {
      if let t = pop.titleOfSelectedItem { line += " popup=\(t)" }
      line += " items=\(pop.numberOfItems)"
    }
    // SwiftUI Text renders through private graphics views with no NSTextField.
    // Accessibility is the only public read of the row label/value.
    if let label = view.accessibilityLabel(), !label.isEmpty, label.count < 300 {
      line += " axlabel=\(label.replacingOccurrences(of: "\n", with: " "))"
    }
    if let value = view.accessibilityValue() {
      let s = "\(value)"
      if !s.isEmpty, s.count < 300 { line += " axvalue=\(s.replacingOccurrences(of: "\n", with: " "))" }
    }
    if let tip = view.toolTip, !tip.isEmpty, tip.count < 300 {
      line += " tip=\(tip.replacingOccurrences(of: "\n", with: " "))"
    }
    write(line)

    // SwiftUI hosting: prefer rootView graph; avoid Mirror(NSView) (explodes into AppKit guts).
    let isHosting =
      cls.contains("HostingView") || cls.contains("PlatformViewHost") || cls.contains("NSHosting")
    if isHosting {
      write("\(indent(depth))SWIFTUI_HOST class=\(cls)")
      if let root = extractRootView(from: view) {
        write("\(indent(depth))SWIFTUI_ROOT type=\(typeName(root))")
        dumpMirror(root, label: "rootView", depth: depth + 1, count: &swiftUI, write: write, seen: Seen())
      } else {
        // Fallback: shallow mirror of host, filtered labels only.
        dumpMirrorFiltered(view, depth: depth + 1, count: &swiftUI, write: write)
      }
    }

    if cls.contains("NSRemoteView") || cls.contains("_EXHostView") {
      write(
        "\(indent(depth))NOTE remote ExtensionKit surface — pane body is out-of-process; see AX tree below"
      )
    }

    for sub in view.subviews {
      dumpNSView(sub, depth: depth + 1, file: &count, swiftUI: &swiftUI, write: write)
    }
  }

  static func typeName(_ value: Any) -> String {
    String(describing: type(of: value))
  }

  static func extractRootView(from view: NSView) -> Any? {
    let mirror = Mirror(reflecting: view)
    for child in mirror.children {
      guard let label = child.label else { continue }
      if label == "rootView" || label == "_rootView" || label == "base" || label == "content" {
        return unwrapOptional(child.value)
      }
    }
    // Walk nested mirrors one level for wrapped hosts.
    for child in mirror.children {
      let inner = Mirror(reflecting: child.value)
      for nested in inner.children {
        if nested.label == "rootView" || nested.label == "_rootView" {
          return unwrapOptional(nested.value)
        }
      }
    }
    if view.responds(to: Selector(("rootView"))) {
      return view.value(forKey: "rootView")
    }
    return nil
  }

  static func unwrapOptional(_ value: Any) -> Any {
    let m = Mirror(reflecting: value)
    if m.displayStyle == .optional {
      return m.children.first?.value ?? value
    }
    return value
  }

  final class Seen {
    var objects = Set<ObjectIdentifier>()
    func insert(_ value: Any) -> Bool {
      guard type(of: value) is AnyObject.Type else { return true }
      let obj = value as AnyObject
      let id = ObjectIdentifier(obj)
      if objects.contains(id) { return false }
      objects.insert(id)
      return true
    }
  }

  static func dumpMirrorFiltered(
    _ value: Any,
    depth: Int,
    count: inout Int,
    write: (String) -> Void
  ) {
    let want: Set<String> = ["rootView", "_rootView", "content", "base", "modifier", "value", "storage"]
    let mirror = Mirror(reflecting: value)
    for child in mirror.children {
      guard let label = child.label, want.contains(label) else { continue }
      dumpMirror(child.value, label: label, depth: depth, count: &count, write: write, seen: Seen())
    }
  }

  static func dumpMirror(
    _ value: Any,
    label: String?,
    depth: Int,
    count: inout Int,
    write: (String) -> Void,
    seen: Seen
  ) {
    guard depth <= maxDepth, count < maxNodes else { return }
    let unwrapped = unwrapOptional(value)
    if !seen.insert(unwrapped) {
      write("\(indent(depth))SWIFTUI label=\(label ?? "_") type=\(typeName(unwrapped)) <cycle>")
      return
    }
    count += 1
    let t = typeName(unwrapped)
    var line = "\(indent(depth))SWIFTUI"
    if let label, !label.isEmpty { line += " label=\(label)" }
    line += " type=\(t)"

    if let s = unwrapped as? String {
      line += " string=\(s.prefix(maxDesc))"
      write(line)
      return
    }
    if let n = unwrapped as? NSNumber {
      line += " number=\(n)"
      write(line)
      return
    }
    if let b = unwrapped as? Bool {
      line += " bool=\(b)"
      write(line)
      return
    }
    if unwrapped is NSView {
      // Don't recurse into AppKit via Mirror.
      write(line + " <nsview>")
      return
    }

    let mirror = Mirror(reflecting: unwrapped)
    if mirror.children.isEmpty {
      let desc = shortDesc(unwrapped)
      if desc != t, !desc.isEmpty { line += " desc=\(desc)" }
      write(line)
      return
    }
    write(line)

    var i = 0
    for child in mirror.children {
      defer { i += 1 }
      if i >= maxChildren {
        write("\(indent(depth + 1))… truncated children (\(mirror.children.count - i) more) …")
        break
      }
      if let lab = child.label, skipLabels.contains(lab) { continue }
      // Skip enormous binary / data blobs by label heuristics.
      if let lab = child.label?.lowercased(),
        lab.contains("image") || lab.contains("data") || lab.contains("buffer")
          || lab.contains("cache") || lab.contains("layer")
      {
        write("\(indent(depth + 1))SWIFTUI label=\(child.label ?? "?") type=\(typeName(child.value)) <skipped>")
        continue
      }
      dumpMirror(
        child.value, label: child.label ?? "_\(i)", depth: depth + 1, count: &count, write: write,
        seen: seen)
    }
  }

  static func axAttr(_ el: AXUIElement, _ attr: CFString) -> CFTypeRef? {
    var value: CFTypeRef?
    let err = AXUIElementCopyAttributeValue(el, attr, &value)
    return err == .success ? value : nil
  }

  static func dumpAX(_ el: AXUIElement, depth: Int, count: inout Int, write: (String) -> Void) {
    guard depth <= maxDepth, count < maxNodes else { return }
    count += 1
    var line = "\(indent(depth))AX"
    if let role = axAttr(el, kAXRoleAttribute as CFString) as? String { line += " role=\(role)" }
    if let sub = axAttr(el, kAXSubroleAttribute as CFString) as? String { line += " subrole=\(sub)" }
    if let title = axAttr(el, kAXTitleAttribute as CFString) as? String { line += " title=\(title)" }
    if let value = axAttr(el, kAXValueAttribute as CFString) {
      let s = shortDesc(value)
      if !s.isEmpty { line += " value=\(s)" }
    }
    if let desc = axAttr(el, kAXDescriptionAttribute as CFString) as? String {
      line += " desc=\(desc)"
    }
    if let ident = axAttr(el, kAXIdentifierAttribute as CFString) as? String {
      line += " id=\(ident)"
    }
    write(line)
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children {
        dumpAX(child, depth: depth + 1, count: &count, write: write)
      }
    }
  }

  static func pressAXButton(_ el: AXUIElement, matching target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    if role == kAXButtonRole as String {
      let values = [
        axAttr(el, kAXTitleAttribute as CFString) as? String,
        axAttr(el, kAXDescriptionAttribute as CFString) as? String,
        axAttr(el, kAXIdentifierAttribute as CFString) as? String,
      ].compactMap { $0 }
      if values.contains(target) {
        return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
      }
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where pressAXButton(child, matching: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func pressAXButton(
    _ el: AXUIElement,
    identifier: String,
    description: String,
    count: inout Int
  ) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let id = axAttr(el, kAXIdentifierAttribute as CFString) as? String
    let desc = axAttr(el, kAXDescriptionAttribute as CFString) as? String
    if role == kAXButtonRole as String, id == identifier, desc == description {
      return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children
      where pressAXButton(
        child,
        identifier: identifier,
        description: description,
        count: &count
      ) {
        return true
      }
    }
    return false
  }

  static func toggleAXSwitch(afterLabel target: String, in el: AXUIElement, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    guard let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] else {
      return false
    }
    let labelIndex = children.firstIndex { child in
      let values = [
        axAttr(child, kAXTitleAttribute as CFString) as? String,
        axAttr(child, kAXValueAttribute as CFString) as? String,
        axAttr(child, kAXDescriptionAttribute as CFString) as? String,
      ].compactMap { $0 }
      return values.contains(target)
    }
    if let labelIndex {
      for child in children.dropFirst(labelIndex + 1) {
        let role = axAttr(child, kAXRoleAttribute as CFString) as? String
        let subrole = axAttr(child, kAXSubroleAttribute as CFString) as? String
        if role == kAXCheckBoxRole as String, subrole == kAXSwitchSubrole as String {
          return AXUIElementPerformAction(child, kAXPressAction as CFString) == .success
        }
      }
    }
    for child in children where toggleAXSwitch(afterLabel: target, in: child, count: &count) {
      return true
    }
    return false
  }

  static func toggleAXSwitch(
    _ el: AXUIElement,
    identifier: String,
    occurrence: Int,
    seen: inout Int,
    count: inout Int
  ) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let subrole = axAttr(el, kAXSubroleAttribute as CFString) as? String
    let id = axAttr(el, kAXIdentifierAttribute as CFString) as? String
    if role == kAXCheckBoxRole as String, subrole == kAXSwitchSubrole as String,
      id == identifier
    {
      if seen == occurrence {
        return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
      }
      seen += 1
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children
      where toggleAXSwitch(
        child,
        identifier: identifier,
        occurrence: occurrence,
        seen: &seen,
        count: &count
      ) {
        return true
      }
    }
    return false
  }

  static func activateAXElement(_ el: AXUIElement, matching target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let values = [
      axAttr(el, kAXTitleAttribute as CFString) as? String,
      axAttr(el, kAXValueAttribute as CFString) as? String,
      axAttr(el, kAXDescriptionAttribute as CFString) as? String,
    ].compactMap { $0 }
    if values.contains(target) {
      var candidate: AXUIElement? = el
      for _ in 0..<4 {
        guard let current = candidate else { break }
        if AXUIElementPerformAction(current, kAXPressAction as CFString) == .success {
          return true
        }
        candidate = axAttr(current, kAXParentAttribute as CFString) as! AXUIElement?
      }
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where activateAXElement(child, matching: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func selectAXRow(_ el: AXUIElement, matching target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let values = [
      axAttr(el, kAXTitleAttribute as CFString) as? String,
      axAttr(el, kAXValueAttribute as CFString) as? String,
      axAttr(el, kAXDescriptionAttribute as CFString) as? String,
    ].compactMap { $0 }
    if values.contains(target) {
      var candidate: AXUIElement? = el
      for _ in 0..<8 {
        guard let current = candidate else { break }
        let role = axAttr(current, kAXRoleAttribute as CFString) as? String
        if role == kAXRowRole as String {
          let selected = AXUIElementSetAttributeValue(
            current,
            kAXSelectedAttribute as CFString,
            kCFBooleanTrue
          )
          if selected == .success {
            return true
          }
          if AXUIElementPerformAction(current, kAXPressAction as CFString) == .success {
            return true
          }
        }
        candidate = axAttr(current, kAXParentAttribute as CFString) as! AXUIElement?
      }
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where selectAXRow(child, matching: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func activateAXMenuItem(_ el: AXUIElement, matching target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let title = axAttr(el, kAXTitleAttribute as CFString) as? String
    if role == kAXMenuItemRole as String, title == target {
      return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where activateAXMenuItem(child, matching: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func setAXField(
    _ el: AXUIElement,
    identifier: String,
    occurrence: Int,
    value: String,
    seen: inout Int,
    count: inout Int
  ) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let id = axAttr(el, kAXIdentifierAttribute as CFString) as? String
    if role == kAXTextFieldRole as String, id == identifier {
      if seen == occurrence {
        let focused = AXUIElementSetAttributeValue(
          el,
          kAXFocusedAttribute as CFString,
          kCFBooleanTrue
        )
        guard focused == .success else { return false }
        let current = (axAttr(el, kAXValueAttribute as CFString) as? String) ?? ""
        var targetPID = pid_t(ProcessInfo.processInfo.processIdentifier)
        _ = AXUIElementGetPid(el, &targetPID)
        var range = CFRange(location: 0, length: current.utf16.count)
        if let selection = AXValueCreate(.cfRange, &range) {
          _ = AXUIElementSetAttributeValue(
            el,
            kAXSelectedTextRangeAttribute as CFString,
            selection
          )
        }
        let utf16 = Array(value.utf16)
        if let down = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: false)
        {
          utf16.withUnsafeBufferPointer { buffer in
            guard let base = buffer.baseAddress else { return }
            down.keyboardSetUnicodeString(
              stringLength: buffer.count,
              unicodeString: base
            )
            up.keyboardSetUnicodeString(
              stringLength: buffer.count,
              unicodeString: base
            )
          }
          down.postToPid(targetPID)
          up.postToPid(targetPID)
        } else {
          return false
        }
        if let tabDown = CGEvent(
          keyboardEventSource: nil,
          virtualKey: 48,
          keyDown: true
        ),
          let tabUp = CGEvent(
            keyboardEventSource: nil,
            virtualKey: 48,
            keyDown: false
          )
        {
          tabDown.postToPid(targetPID)
          tabUp.postToPid(targetPID)
        }
        Thread.sleep(forTimeInterval: 0.15)
        return (axAttr(el, kAXValueAttribute as CFString) as? String) == value
      }
      seen += 1
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children
      where setAXField(
        child,
        identifier: identifier,
        occurrence: occurrence,
        value: value,
        seen: &seen,
        count: &count
      ) {
        return true
      }
    }
    return false
  }

  static func focusAXTextField(_ el: AXUIElement, matching target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let values = [
      axAttr(el, kAXIdentifierAttribute as CFString) as? String,
      axAttr(el, kAXTitleAttribute as CFString) as? String,
      axAttr(el, kAXValueAttribute as CFString) as? String,
      axAttr(el, kAXDescriptionAttribute as CFString) as? String,
    ].compactMap { $0 }
    if role == kAXTextFieldRole as String, values.contains(target) {
      return AXUIElementSetAttributeValue(
        el,
        kAXFocusedAttribute as CFString,
        kCFBooleanTrue
      ) == .success
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where focusAXTextField(child, matching: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func openAXPopup(_ el: AXUIElement, value target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let value = axAttr(el, kAXValueAttribute as CFString) as? String
    if role == kAXPopUpButtonRole as String, value == target {
      return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where openAXPopup(child, value: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func openAXPopup(_ el: AXUIElement, identifier target: String, count: inout Int) -> Bool {
    guard count < maxNodes else { return false }
    count += 1
    let role = axAttr(el, kAXRoleAttribute as CFString) as? String
    let identifier = axAttr(el, kAXIdentifierAttribute as CFString) as? String
    if role == kAXPopUpButtonRole as String, identifier == target {
      return AXUIElementPerformAction(el, kAXPressAction as CFString) == .success
    }
    if let children = axAttr(el, kAXChildrenAttribute as CFString) as? [AXUIElement] {
      for child in children where openAXPopup(child, identifier: target, count: &count) {
        return true
      }
    }
    return false
  }

  static func startWatcher() {
    DispatchQueue.global(qos: .utility).async {
      Thread.sleep(forTimeInterval: 2.0)
      if hasVisibleWindows() {
        run(label: "boot")
      } else {
        log(
          "swiftui-dump skip empty-window pid=\(ProcessInfo.processInfo.processIdentifier)"
        )
      }
      let req = requestPath()
      var last = ""
      while true {
        if !hasVisibleWindows() {
          Thread.sleep(forTimeInterval: 0.25)
          continue
        }
        if let body = try? String(contentsOfFile: req, encoding: .utf8) {
          let label = body.trimmingCharacters(in: .whitespacesAndNewlines)
          if !label.isEmpty, isAction(label) || label != last {
            if !isAction(label) {
              last = label
            }
            var dumpLabel = label
            if label.hasPrefix("press-button:") {
              let spec = String(label.dropFirst("press-button:".count))
              let parts = spec.split(separator: ":", maxSplits: 1).map(String.init)
              let identifier = parts.first ?? ""
              let description = parts.count == 2 ? parts[1] : ""
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let pressed = pressAXButton(
                app,
                identifier: identifier,
                description: description,
                count: &count
              )
              log(
                "swiftui-dump press-button id=\(identifier) description=\(description) result=\(pressed ? "ok" : "not-found")"
              )
              dumpLabel = "press-button-\(identifier)-\(description)"
            } else if label.hasPrefix("press:") {
              let target = String(label.dropFirst("press:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let pressed = pressAXButton(app, matching: target, count: &count)
              log("swiftui-dump press target=\(target) result=\(pressed ? "ok" : "not-found")")
              dumpLabel = "press-\(target)"
            } else if label.hasPrefix("toggle-id:") {
              let spec = String(label.dropFirst("toggle-id:".count))
              let parts = spec.split(separator: ":", maxSplits: 1).map(String.init)
              let identifier = parts.first ?? ""
              let occurrence = parts.count == 2 ? Int(parts[1]) ?? 0 : 0
              var seen = 0
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let toggled = toggleAXSwitch(
                app,
                identifier: identifier,
                occurrence: occurrence,
                seen: &seen,
                count: &count
              )
              log(
                "swiftui-dump toggle-id id=\(identifier) occurrence=\(occurrence) result=\(toggled ? "ok" : "not-found")"
              )
              dumpLabel = "toggle-id-\(identifier)-\(occurrence)"
            } else if label.hasPrefix("toggle:") {
              let target = String(label.dropFirst("toggle:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let toggled = toggleAXSwitch(afterLabel: target, in: app, count: &count)
              log("swiftui-dump toggle target=\(target) result=\(toggled ? "ok" : "not-found")")
              dumpLabel = "toggle-\(target)"
            } else if label.hasPrefix("activate:") {
              let target = String(label.dropFirst("activate:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let activated = activateAXElement(app, matching: target, count: &count)
              log("swiftui-dump activate target=\(target) result=\(activated ? "ok" : "not-found")")
              dumpLabel = "activate-\(target)"
            } else if label.hasPrefix("select:") {
              let target = String(label.dropFirst("select:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let selected = selectAXRow(app, matching: target, count: &count)
              log("swiftui-dump select target=\(target) result=\(selected ? "ok" : "not-found")")
              dumpLabel = "select-\(target)"
            } else if label.hasPrefix("menu:") {
              let target = String(label.dropFirst("menu:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let activated = activateAXMenuItem(app, matching: target, count: &count)
              log("swiftui-dump menu target=\(target) result=\(activated ? "ok" : "not-found")")
              dumpLabel = "menu-\(target)"
            } else if label.hasPrefix("field:") {
              let spec = String(label.dropFirst("field:".count))
              let assignment = spec.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false)
              let selector = assignment.first.map(String.init) ?? ""
              let value = assignment.count == 2 ? String(assignment[1]) : ""
              let parts = selector.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
              let identifier = parts.first.map(String.init) ?? ""
              let occurrence = parts.count == 2 ? Int(parts[1]) ?? 0 : 0
              var seen = 0
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let changed = setAXField(
                app,
                identifier: identifier,
                occurrence: occurrence,
                value: value,
                seen: &seen,
                count: &count
              )
              log(
                "swiftui-dump field id=\(identifier) occurrence=\(occurrence) result=\(changed ? "ok" : "not-found")"
              )
              dumpLabel = "field-\(identifier)-\(occurrence)"
            } else if label.hasPrefix("focus:") {
              let target = String(label.dropFirst("focus:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let focused = focusAXTextField(app, matching: target, count: &count)
              log("swiftui-dump focus target=\(target) result=\(focused ? "ok" : "not-found")")
              dumpLabel = "focus-\(target)"
            } else if label.hasPrefix("popup-id:") {
              let target = String(label.dropFirst("popup-id:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let opened = openAXPopup(app, identifier: target, count: &count)
              log("swiftui-dump popup-id target=\(target) result=\(opened ? "ok" : "not-found")")
              dumpLabel = "popup-id-\(target)"
            } else if label.hasPrefix("popup:") {
              let target = String(label.dropFirst("popup:".count))
              var count = 0
              let app = AXUIElementCreateApplication(pid_t(ProcessInfo.processInfo.processIdentifier))
              let opened = openAXPopup(app, value: target, count: &count)
              log("swiftui-dump popup target=\(target) result=\(opened ? "ok" : "not-found")")
              dumpLabel = "popup-\(target)"
            }
            Thread.sleep(forTimeInterval: 0.85)
            run(label: dumpLabel)
            try? FileManager.default.removeItem(atPath: req)
          }
        }
        Thread.sleep(forTimeInterval: 0.25)
      }
    }
  }
}

// Runs when the C constructor calls ss2_swiftui_dump_start().
@_cdecl("ss2_swiftui_dump_start")
public func ss2_swiftui_dump_start() {
  let path = ProcessInfo.processInfo.environment["SS2_HOOK_LOG"] ?? "/tmp/ss2-hook.log"
  let line =
    "ss2-swiftui-dump loaded pid=\(ProcessInfo.processInfo.processIdentifier) arm64e\n"
  if let h = FileHandle(forWritingAtPath: path) {
    h.seekToEndOfFile()
    h.write(line.data(using: .utf8)!)
    try? h.close()
  } else {
    FileManager.default.createFile(atPath: path, contents: line.data(using: .utf8))
  }
  SS2Dump.startWatcher()
}