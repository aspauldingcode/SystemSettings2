# Injected SwiftUI view dump

System Settings is **arm64e**. The Rust `cdylib` is arm64-only and dyld rejects it.
Use the Swift dylib:

```bash
bash crates/system-settings-hook/native/build-swiftui-dump.sh
```

→ `target/debug/libss2_swiftui_dump.dylib`

## Inject

```bash
unset DYLD_INSERT_LIBRARIES   # don't leak into helpers
osascript -e 'tell application "System Settings" to quit' || true

env DYLD_INSERT_LIBRARIES="$PWD/target/debug/libss2_swiftui_dump.dylib" \
  SS2_HOOK_LOG=/tmp/ss2-hook.log \
  SS2_VIEW_DUMP_DIR="$PWD/artifacts/view-dumps" \
  SS2_VIEW_DUMP_REQUEST=/tmp/ss2-dump.request \
  "/System/Applications/System Settings.app/Contents/MacOS/System Settings" &
```

Boot dump writes automatically after ~2s. Trigger another:

```bash
open "x-apple.systempreferences:com.apple.Appearance-Settings.extension"
sleep 1.5
echo appearance > /tmp/ss2-dump.request
```

Artifacts: `artifacts/view-dumps/<label>-<epoch>-swiftui.txt`

## What it dumps

1. **NSView** tree (host window)
2. **SwiftUI** `NSHostingView` / platform hosts → `Mirror` of `rootView` (modifiers, column views, cell hosts)
3. **AX** tree on the host PID (includes ExtensionKit remote pane content — Light/Dark/Liquid Glass/etc.)

Pane bodies live in **appex** processes behind `NSRemoteView` / `_EXHostView`. The dumper notes that; AX is how you see their controls from the host inject.
