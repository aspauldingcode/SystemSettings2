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

Artifacts: `artifacts/view-dumps/<label>-<epoch>-<pid>-swiftui.txt`

Helpers with no visible windows skip consume/dump so they cannot overwrite
the Settings dump or swallow a `toggle:` request. Window visibility is
read on the main thread. Action labels (`toggle:`, `press:`, …) may
repeat; dump filenames include the pid.

The watcher can also navigate a uniquely named button or toggle a switch
paired with an adjacent label, then dump the resulting state:

```bash
printf 'press:Advanced…\n' > /tmp/ss2-dump.request
printf 'press-button:DNSServersList:Add\n' > /tmp/ss2-dump.request
printf 'toggle:Low data mode\n' > /tmp/ss2-dump.request
printf 'toggle-id:ProxySignInToggle:1\n' > /tmp/ss2-dump.request
printf 'popup:Notify\n' > /tmp/ss2-dump.request
printf 'activate:Known Network Name\n' > /tmp/ss2-dump.request
printf 'select:TCP/IP\n' > /tmp/ss2-dump.request
printf 'menu:Manually\n' > /tmp/ss2-dump.request
printf 'field:ProxyServerTextField:0=127.0.0.1\n' > /tmp/ss2-dump.request
printf 'focus:192.0.2.1\n' > /tmp/ss2-dump.request
printf 'popup-id:ConfigureIPv6Picker\n' > /tmp/ss2-dump.request
```

Use toggle requests only inside the normal backup → one control → snapshot →
restore loop. Button matching is exact and restricted to `AXButton`; toggle
matching is exact and selects the first `AXSwitch` after that label in the
same group, which matters when multiple switch/label pairs share one group.
Use `press-button:<AXIdentifier>:<AXDescription>` when repeated Add/Remove
buttons need both attributes to disambiguate them.
Use `toggle-id:<AXIdentifier>:<zero-based occurrence>` for repeated switches
that share both labels and identifiers, such as proxy credential toggles.
`popup:` opens only an `AXPopUpButton` whose current value matches exactly;
follow it with `menu:<menu item>` to select an exact `AXMenuItem`. This avoids
`activate:` reopening a different popup that already has the same value.
`activate:` is a recovery/exploration fallback for rows represented as static
text: it tries the matching element and then its nearest pressable ancestors.
For an `AXOutline` sidebar, use `select:` instead: it finds the exact label,
ascends to its `AXRow`, and sets `AXSelected=true` (falling back to `AXPress`).
`field:<AXIdentifier>:<zero-based occurrence>=<value>` sets an exact
`AXTextField` value. The occurrence disambiguates repeated proxy server/port
fields; use it only inside the normal backup/restore probe loop.
`focus:` focuses an exact text-field identifier or current value so genuine
keyboard events can exercise SwiftUI's edit binding.
`popup-id:` opens the exact `AXPopUpButton` identifier when several controls
share a current value such as "Automatically".

## arm64e Swift linking

The final dylib must be linked by `swiftc`, not by passing a compiled Swift
object to `clang -dynamiclib`. On Tahoe 26.5.1 the latter produced malformed
Swift class metadata authentication: System Settings died before `main` in
`libobjc readClass()` / `map_images` with `PAC_EXCEPTION`.

The build script uses the Swift driver for the final link and applies the same
deployment target to its C constructor object. A successful injection logs
`ss2-swiftui-dump loaded` before the delayed boot dump.

## What it dumps

1. **NSView** tree (host window)
2. **SwiftUI** `NSHostingView` / platform hosts → `Mirror` of `rootView` (modifiers, column views, cell hosts)
3. **AX** tree on the host PID (includes ExtensionKit remote pane content — Light/Dark/Liquid Glass/etc.)

Pane bodies live in **appex** processes behind `NSRemoteView` / `_EXHostView`. The dumper notes that; AX is how you see their controls from the host inject.
