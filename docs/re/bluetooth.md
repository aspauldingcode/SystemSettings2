# Bluetooth — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.BluetoothSettings`.

## Catalog

- `Bluetooth.appex` (`CFBundleExecutable = Bluetooth`, legacy
  `com.apple.preferences.Bluetooth` / `Bluetooth.prefPane`).
- Links public `CoreBluetooth.framework` + private `CoreBluetoothUI.framework`.
- Entitlements include `com.apple.bluetooth.{internal,settings,system,xpc}`,
  `com.apple.private.bmk.allow`, and — notably —
  `com.apple.private.tcc.allow: [kTCCServiceBluetoothAlways,
  kTCCServiceBluetoothPeripheral, kTCCServiceAccessibility]`. This is the
  first concrete evidence in this repo of the `com.apple.private.tcc.allow`
  pattern the entitlement/TCC track (project plan Track 2) is built around:
  a process holding this entitlement array is pre-authorized for those TCC
  services without ever prompting the user or writing a `TCC.db` row via
  the normal consent flow.

## Power control — dlopen, zero C/ObjC/Swift, inconclusive live result

`IOBluetooth.framework` (public) exports (via the dyld shared cache — no
standalone Mach-O on disk since Big Sur, confirmed with `nm`/`otool`
failing "No such file", but `dlopen`/`dlsym` still resolve at runtime)
the same private C functions `blueutil` uses:

- `IOBluetoothPreferenceGetControllerPowerState() -> int`
- `IOBluetoothPreferenceSetControllerPowerState(int)`
- `IOBluetoothPreferencesAvailable() -> int`

Tried live from a `python3 ctypes` probe (same dlopen/dlsym technique
`skylight.rs` uses, callable from pure Rust with zero compiled C/ObjC):

```
BEFORE:   IOBluetoothPreferenceGetControllerPowerState() = 0
set(0); sleep 1.5
AFTER OFF: = 0
set(1); sleep 1.5
RESTORED:  = 0
system_profiler SPBluetoothDataType -> State: On   (the whole time)
```

**Inconclusive — not claiming this control works.** The preference
getter never moved off `0` even though `system_profiler` reported the
radio staying `On` throughout, and the setter produced no observable
effect either way. Two live hypotheses, neither confirmed yet:

1. The calling process (bare `python3` here) has no `kTCCServiceBluetoothAlways`
   grant, so `bluetoothd` silently no-ops the preference write/read for
   an unentitled caller — consistent with the TCC entitlement spotted
   above. A process built with `com.apple.private.tcc.allow` (which,
   per the Battery/`pmset` finding, would need a real Apple signature to
   be honored — ad-hoc `ldid` was shown invalid on this host) or a
   process with a genuine user-granted `kTCCServiceBluetoothAlways` row
   might behave differently.
2. `IOBluetoothPreferenceGetControllerPowerState` is a known-stale/legacy
   API on modern macOS (several `blueutil` issue threads report the same
   symptom on recent OS versions) and the real live state now lives
   entirely server-side in `bluetoothd`, reachable only over
   `com.apple.bluetooth.xpc`.

## Next steps (not done this pass)

- Frida-attach `bluetoothd` (now installed via nix: `frida`, `frida-trace`)
  and trace `com.apple.bluetooth.xpc` around a real Settings-driven toggle
  to see the actual XPC selector/payload.
- Try the same `dlopen` probe from a binary that has been granted the
  `Bluetooth` TCC row via a real one-time System Settings prompt (Privacy
  & Security -> Bluetooth), to isolate hypothesis 1 vs 2.
- GhidraVibe: `Bluetooth.appex` arm64e is in `ss2-tahoe-25F80/SS2.gpr`.
  Strings name `_nearbyDevices`, `inquiryStateChangedHandler`, and
  `_showUnpairAlert`. Nearby inventory is crate-backed via
  `IOBluetoothDeviceInquiry` (`ss2 get bluetooth nearby`). Forget is
  crate-backed via `-[IOBluetoothDevice remove]` (class responds). Nearby
  uses CoreBluetooth `CBCentralManager` (Settings'
  `inquiryStateChangedHandler` / `_nearbyDevices`). Unsigned `cargo run
  -p ss2` is CB state=3 and falls back to Classic inquiry (0 devices).
  An `ldid`-signed ss2 with `com.apple.private.tcc.allow` /
  `kTCCServiceBluetoothAlways` scanned 43 BLE devices (STARDUST, Alex’s
  Apple Watch, Room A/C, …). Settings Nearby showed `j855020` in the
  same session.

## Connect / disconnect / forget — live 2026-09-03

OpenRun Pro by Shokz (`C0:86:B3:6F:97:7A`) was powered on.

1. Settings Show Detail → Connect → AX `Connected - battery.50 60%`.
   Crate `device.C0:86:B3:6F:97:7A=…|connected|Headphones`. Profiler
   listed `Services: 0x800019 < HFP AVRCP A2DP ACL >`.
2. `ss2 set bluetooth disconnect C0:86:B3:6F:97:7A` (ldid-signed) →
   crate not-connected; Settings AX `Not Connected`; profiler dropped
   Services.
3. `ss2 set bluetooth connect C0:86:B3:6F:97:7A` → crate connected;
   Settings AX `Connected - battery.50 60%` again.
4. Settings Forget This Device… opened `UnpairAlertModifier`:
   “Are you sure you want to forget “OpenRun Pro by Shokz”?” /
   Forget Device / Cancel. Cancel left the accessory paired and
   connected. Crate `forget()` refuses this address. Settings'
   `CBController deleteDevice:completion:` needs an approved App ID
   (entitled probe: `CBErrorDomain -6773` / `App ID not approved`).
   Product unpair is `-[IOBluetoothDevice remove]`. A same-radio
   `SS2-BT-PROBE` advertiser did not appear in Settings Nearby. Do not
   forget OpenRun.

## Crate

`crates/system-settings-core/src/bluetooth.rs` reads live controller and
paired-device inventory from `SPBluetoothDataType` and preference flags /
`PersistentPorts` from `/Library/Preferences/com.apple.Bluetooth.plist`.
Power writes call `IOBluetoothPreferenceSetControllerPowerState` through
`dlopen`/`dlsym`. Discoverable writes call
`IOBluetoothPreferenceSetDiscoverableState` the same way; restore **off**.
Connect/disconnect call `IOBluetoothDevice`
`openConnection`/`closeConnection` the same way. An unentitled power
setter is a no-op; the ldid-signed probe with `com.apple.bluetooth.*`
plus `kTCCServiceBluetoothAlways` flipped profiler `State: On → Off →
On`. Live Settings showed Bluetooth On, Discoverable Off, and My Devices
`OpenRun Pro by Shokz — Not Connected`, matching the crate. Auto-seek
keyboard/pointing both true in the Bluetooth plist.

The loctable dump was collapsed to the real controls (power, discoverable,
address, chipset, My Devices, connect/disconnect/forget, Nearby, serial
ports, setup-assistant auto-seek).
