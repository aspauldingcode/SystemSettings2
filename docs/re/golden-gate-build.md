# Golden Gate build evidence (GG-00)

Baseline: **macOS 27.2.1, build 26B131**, arm64 (Apple M1),
SIP disabled for RE. This file records the current-build compiler, helper and
Nix-package checks for the build-repair gate. It does not certify runtime
settings behavior.

## Toolchain identity

| Component | Identity |
| --- | --- |
| OS | macOS 27.2.1 (26B131) |
| CPU | Apple M1, arm64 |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25), LLVM 23.1.5, host aarch64-apple-darwin |
| C toolchain | Apple clang 21.0.0 (swiftlang/llvm b6f042d4515f), target arm64-apple-darwin27.2.0 |
| macOS SDK | 27.2 (`/Applications/Xcode.app/.../MacOSX.sdk`) |
| Nix | Determinate Nix 3.24.2, Nix 2.35.3 |

## Defect 1 — variadic `open` denied by rustc 1.100

`crates/system-settings-core/native/objc_rt.rs` declared libSystem `open` as a
fixed three-argument function. rustc now links std against the real variadic
prototype and rejects the mismatch:

```text
error: invalid definition of the runtime `open` symbol used by the standard library
  --> objc_rt.rs:59:5
   = note: expected `unsafe extern "C" fn(*const i8, i32, ...) -> i32`
           found    `unsafe extern "C" fn(*const i8, i32, i32) -> i32`
```

Fix: declare the C prototype (`pub fn open(path: *const c_char, oflag: c_int, ...) -> c_int;`)
and keep passing the mode at the single `enroll_lock` call site.

Verified:

```text
rustc 1.100.1 helper builds (stmgmt, aamgmt, tidmgmt, usermgmt, trackpad-demo): OK
cargo check --workspace: Finished `dev` profile ... in 1m 14s
```

## Defect 2 — Nix helpers shipped unsigned

`nix build .#ss2-helpers` exited 0 while `codesign -d` reported **no signature**
and an invalid entitlements blob. The flake signed with nixpkgs `ldid`, which
fails on this macOS (`ldid.cpp(852): _assert(): false`, exit 1), and Nix
`runHook postFixup` let the build continue. Unsigned helpers are not entitled:
Touch ID identity lists, Screen Time and user operations see an unentitled
process.

Fix: sign with `/usr/bin/codesign --force --sign - --timestamp=none
--entitlements <plist>` in `postFixup` and in `ss2-sign`, and make `postFixup`
assert that the resulting binary carries `com.apple.private.*` entitlements.
Ad-hoc codesign preserves the private entitlements on this host; `ldid` is no
longer on the helper signing path.

Verified:

```text
nix build .#ss2-helpers -o result-helpers       exit 0
codesign -d --entitlements :- .../ss2-tidmgmt    com.apple.private.biometrickit.* +
                                                 com.apple.private.AuthorizationServices ...
codesign --verify --verbose=2 .../ss2-stmgmt     valid on disk; satisfies its Designated Requirement
```

## Full Slint package

`nix build .#system-settings -o result-ss2` completed (buildPhase 35 s, exit 0).
`result-ss2/bin/system-settings` is the wrapper script; the executable is
`bin/.system-settings-wrapped`, which `codesign -d --entitlements :-` shows with
the Bluetooth, Wi-Fi, `com.apple.private.tcc.allow` and AuthorizationServices
entries, and `codesign --verify --verbose=2` reports valid on disk. The
`SS2_*_HELPER` variables point at the signed helpers in the same store path.

## Restricted entitlement: Screen Time (2026-11-30)

`ss2-stmgmt enable on` exits **137** (SIGKILL) on Golden Gate 27.2.1. Isolated:

| Signature | Entitlements | Result |
| --- | --- | --- |
| ad-hoc (current build) | full `stmgmt.entitlements` | SIGKILL at exec |
| ad-hoc | `com.apple.private.screen-time` only | SIGKILL at exec |
| ad-hoc | none | runs; XPC returns `ScreenTimeSettingsServiceClientError 0` |
| Developer ID Application (G6EJA4DJKW) | full `stmgmt.entitlements` | execs; SIGKILL on `setScreenTimeEnabled:error:` |

So the private Screen Time entitlement is now AMFI-restricted: it cannot be
carried by an ad-hoc or ordinary Developer ID signature. Touch ID, Apple
Account and user helpers still run with their private entitlements. Screen
Time **reads** work through `ss2 get screen-time`; **writes** are blocked until
Apple grants the entitlement or AMFI is bypassed at boot
(`amfi_get_out_of_my_way=1`, requires reboot). Do not strip the entitlement and
report the clean `error 0` denial as success.

## Open build work

| Item | State |
| --- | --- |
| `nix build .#system-settings` full Slint package | **passes**: buildPhase 35 s, helpers re-signed; wrapped binary carries entitlements |
| `nix run` launch smoke on Golden Gate | open |
| Entitled-helper runtime smoke (Touch ID list, Screen Time read) on Golden Gate | open |
| Clean-machine build (no host state) | open |
| Store prove scripts on 27.2.1 | **PASS** 2026-12-06 — see `docs/re/golden-gate-prove-2026-12-06.md` |

Runtime acceptance for Touch ID, passwords, Screen Time and account helpers
stays with their section issues; this gate only proves the binaries build and
carry their entitlements. Store round-trips for menu-bar / date-time /
language / login-items GET / airdrop-handoff / desktop-dock / keyboard prove
scripts landed on this host.
