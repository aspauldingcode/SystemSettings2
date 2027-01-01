# Foundation — engine

No Settings pane. The crate is the product.

Verified 2026-09-02 as Appearance, Wallpaper, and General hub hit 100%:

| Piece | Evidence |
| --- | --- |
| SIP | `csr_get_active_config` → disabled on this host. `ss2_sip_is_disabled`. Inject refused if SIP on. |
| CFPreferences global | Appearance get/set via `SetValue`+`Synchronize` CurrentUser/AnyHost (cfprefsd flush before quit) + distributed/Darwin notify. |
| CFPreferences current-host | ByHost `com.apple.screensaver` `idleTime`. |
| Notify | `notify.rs` theme/color/scroll/wallpaper. |
| C ABI | `libsystem_settings_core.dylib`: `ss2_*`, `wallpaperkit_apply_all_spaces`, `wallpaperkit_last_error`. |
| Hook | `libsystem_settings_hook.dylib` constructor log + `CFPreferencesSetAppValue_hooked`. Listen-only. |
| Proto | Slint nav is general / appearance / wallpaper only. |

No orphan ABI. Hook is not the apply path.

## C ABI error-copy contract — 2027-01-01

The legacy `ss2_last_error()` returned a pointer into one global mutable
`CString` after releasing its mutex. A later call from another thread could
replace and free that allocation while the C caller still held the pointer.
The source now keeps last-error state per thread and retains the legacy
symbols. New callers can use `ss2_last_error_copy_v1(out, out_len, required)`
for a caller-owned copy, with an explicit required-size result and no partial
copy on a short buffer.

Focused crate tests exercise size query, short/full copy, eight synchronized
mock callers and the legacy pointer across a second thread. This is source and
unit-test evidence only; it does not establish the built dylib's exported
symbol set or full Rust/CLI/Slint parity. A C header smoke fixture and static
declaration check were added to CI alongside generated treemap checks. GG-00
remains open.

### Pass evidence

- Starting revision: `dbae0c7f4eae41f8dee60fe41d33aa8abc8d4834` (clean tree).
- Build target: macOS 27.2.1, build 26B131 (`sw_vers`).
- Chosen dependency: GG-00 / Foundation API contract (GitHub issue #54 remains open).
- Hypothesis: the post-unlock pointer could be freed by an unrelated thread; a
  versioned copy function plus per-thread storage can preserve both legacy
  symbols and memory safety for concurrent callers.
- Gates: preserve old signatures; document size/status behavior; exercise
  size query, short/full copy and concurrent mock callers; compile a C header
  consumer; run the locked workspace check; do not call settings APIs.
- Results: `cargo check --locked --workspace` passed; three focused C ABI Rust
  tests passed (2 copy/concurrency and 1 legacy-pointer isolation); the C ABI
  source/header check passed 3/3; the treemap/atlas regression check passed
  8/8; C header smoke compile passed. No live settings code was exercised.
- `cargo fmt --package system-settings-core -- --check` still reports existing
  formatting differences in untouched crate code and pre-existing regions of
  `cabi.rs`; the new blocks were adjusted to rustfmt's requested layout.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs b5c1afefabde6f6ce2b227a79e962d73dc05e1525f659615cda84735408113f3
include/ss2.h                          92dbe68d113ea81525dea478c706c7ec57961992e77daf23b69aa898f96b37b0
scripts/test_cabi_contract.py          35d909d6475f75c8e1ca35da5d1f2041b7ed65f85c22c749b333603fa432f0c3
tests/cabi_header_smoke.c              a15db4a224b13ff4f3822d6abceeddc3af8fa01c066d200c07048e868981848d
docs/progress.json                     4a58cb7a07fc06af3b014a13d692a3476400ffd0f55dc6e2875a9a1e7c4e47fd
docs/re/foundation.features.json       d5947a96c93b1e2208a83160f7c8467bc04ffba3dbb144ac50098c14cd55c2a0
```

## Golden Gate source build — 2027-01-01

Source revision `d48a557ae61cbd0822d0c70d3e6158258cd46117` was checked on macOS
27.2.1 with rustc `1.98.0` from the repository Nix development shell:
`nix develop --command cargo check --locked --workspace` passed. The output
included existing Slint deprecated/ineffective property warnings, two keyboard
dead-code warnings, and a nix-wrapped hook compiler cross-target warning. This
is source compilation only; it does not establish a GUI launch, helper package,
or live Settings acceptance. The prior full package record (rustc 1.100.1,
SDK 27.2, five helpers and `nix build .#system-settings`) is separate historical
evidence and was not rerun in this pass.
