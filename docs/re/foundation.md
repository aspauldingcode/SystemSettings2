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
declaration check were added to CI alongside generated treemap checks.

The linked `tests/cabi_error_client.c` was compiled against the built
`libsystem_settings_core.dylib` and run successfully. It submits an unknown
page, which `ss2_apply` rejects before dispatching any store operation, then
checks both the copy API and legacy pointer return `unknown ss2_apply page`.
This is an independent C consumer proof for one error receipt only; it does not
prove typed registry/read/write parity. GG-00 remains open.

Commands for that proof:

```sh
cargo build --locked -p system-settings-core --lib
cc -Iinclude tests/cabi_error_client.c -Ltarget/debug -lsystem_settings_core \
  -Wl,-rpath,"$PWD/target/debug" -o target/cabi_error_client
target/cabi_error_client
nm -gU target/debug/libsystem_settings_core.dylib
```

`nm` showed `_ss2_last_error`, `_ss2_last_error_copy_v1` and
`_wallpaperkit_last_error`. The dylib and executable are local build outputs;
they are represented in this ledger by hashes and are not committed.

### Pass evidence

- Starting revision: `dbae0c7f4eae41f8dee60fe41d33aa8abc8d4834` (clean tree).
- Build target: macOS 27.2.1, build 26B131 (`sw_vers`).
- Chosen dependency: GG-00 / Foundation API contract (GitHub issue #54 remains open).
- Hypothesis: the post-unlock pointer could be freed by an unrelated thread; a
  versioned copy function plus per-thread storage can preserve both legacy
  symbols and memory safety for concurrent callers.
- Gates: preserve old signatures; document size/status behavior; exercise
  size query, short/full copy and concurrent mock callers; compile/link an
  independent C consumer; run the locked workspace check; do not reach stores.
- Results: `cargo check --locked --workspace` passed; three focused C ABI Rust
  tests passed (2 copy/concurrency and 1 legacy-pointer isolation); the C ABI
  source/header check passed 3/3; the treemap/atlas regression check passed
  8/8; both C fixtures compiled; the separately linked C error client ran and
  exited 0. Its only attempted operation was the safe unknown-page rejection.
  No settings store was read or written.
- An intermediate generated-data check correctly rejected adding unresolved
  API-scope language to a historically `verified` feature note. That note was
  restored to its bounded claim; current source/build evidence is recorded in
  this pass section instead. The final generated-data check passes.
- `cargo fmt --package system-settings-core -- --check` still reports existing
  formatting differences in untouched crate code and pre-existing regions of
  `cabi.rs`; the new blocks were adjusted to rustfmt's requested layout.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs b5c1afefabde6f6ce2b227a79e962d73dc05e1525f659615cda84735408113f3
include/ss2.h                          92dbe68d113ea81525dea478c706c7ec57961992e77daf23b69aa898f96b37b0
scripts/test_cabi_contract.py          3c153ce90010120ddea19dc94cd38a91fbd9159ce5f9206c915c1c9c788ccc3c
tests/cabi_header_smoke.c              a15db4a224b13ff4f3822d6abceeddc3af8fa01c066d200c07048e868981848d
tests/cabi_error_client.c              a2ca924f2db7746dfedfacfd8335e8d64f3e75858b1e622baa72377d2f389c80
docs/progress.json                     d77a4c8d51e860a0eef99b10cd1b5b550937899821b13ef177392b03ddf98518
docs/re/foundation.features.json       b638a974e36783af3423cbd28b367e406fa638abe9a9e1242be0fbd9dc3a7fa7
target/debug/libsystem_settings_core.dylib 675722663007c76e8282d1b2a90b2f544aa25ef2c04dc85400762e0b5134f4fb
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
