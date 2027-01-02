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

## Versioned C Appearance enum option metadata — 2027-01-02

Starting from clean `45aa2e256a440923359bdab11cc05a89e9dc8b2a` on macOS
27.2.1 build 26B131, added
`ss2_appearance_enum_option_count_v1` and
`ss2_appearance_enum_option_v1`. They expose Theme and Accent option tokens
plus the stable numeric value IDs already used by the typed C reads. The
Rust `Theme` and `AccentColor` enums own option order, public tokens and wire
values; the C client now maps current values by looking them up in this API
instead of carrying a second token switch.

- Hypothesis: exposing the existing public enum options from the same Rust
  definitions will let non-Slint clients build pickers and decode typed reads
  without duplicating mappings.
- Gates: preserve existing enum getter symbols and values; enumerate 3 Theme
  and 9 Accent options with stable token/value pairs; reject unknown field and
  out-of-range index; leave a short token buffer untouched; match the current
  C read token against `ss2 get`; pass locked workspace, C ABI and treemap
  checks; perform no setting writes.
- Results: the focused Rust option test passed (1/1); locked workspace check
  passed with existing Slint and dead-code warnings; linked C client printed
  all 12 options and matched current typed Theme/Accent values with the CLI;
  C ABI contract checks passed 9/9, treemap checks 9/9, and generated-data
  check passed. Rust exercises unknown field/index and short-buffer
  nonmutation; the linked C consumer checks unknown field/index and all options.
  No UI or full-registry choice parity is claimed; no Settings
  value was written.
- Changed source: `appearance.rs` centralizes stable wire values and option
  order; `cabi.rs` exports caller-buffer descriptors; `ss2.h` documents their
  versioned contract; the C fixture consumes the option API directly.

SHA-256:

```text
crates/system-settings-core/src/appearance.rs 519c4cf8ed5404bb06c23675eca5622dafcccfdb175dc744a0a6408fbbfe9f73
crates/system-settings-core/src/cabi.rs       3face93aec92cbd32364371f08d3c571fcdc2cf4d0299c756f62aece7f883df0
include/ss2.h                                 0205af3292258ae8f642f71099a0d7fe994d18337edf7179d3288f1c684583df
tests/cabi_error_client.c                     0bf3d8111325bca08bec3e1111fdd3dc417e5e62123f17d4eda8c1bba83a3ad2
scripts/test_cabi_client.py                   4b2ff53c63602d388b58e3a7b90116826088ab8d278801cfb5f80ee3c637f8c4
scripts/test_cabi_contract.py                 6355919b8c3de2455ff412a057778e5f7c566244c8b808c61cb9ff7450f6977f
docs/ARCHITECTURE.md                          fc94be9d51d569781e8bba85b1b4238f5d4be5e8ffa79babb7674cecc56d95c7
README.md                                     5b327017be998fb6ac3a3b57e43679c77f0198b28adaf127706b3ab4e0a5e5e1
docs/AGENT-PROGRESS.md                        e94c1ceb35915767d5e4fb3def8816d23ecb4d3aacfd6c04aca9f972bbed157a
```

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

## General read parity for an external C client — 2027-01-02

Starting from `0f0b59aa2f196796309f4c3ed993bf42fc8e120b`, the first linked
General read probe failed: `ss2_get("general", "model", ...)` could not find a
General pair, while `ss2 get general model` printed every General field. Source
inspection confirmed that the CLI already used `general::get()`, and the C ABI
looked up fields through `catalog::get_pairs()`.

Added General pairs to that existing catalog path, including hosted pane rows
and serial masking. The CLI now honors its optional key filter while preserving
its explicit `--reveal` behavior. The C fixture verifies the unknown-page error
receipt, reads `general/model`, and checks the C serial result is the masked
token. The macOS harness compares its model line byte-for-byte with
`ss2 get general model` and verifies the CLI serial is masked too.

- Build target: macOS 27.2.1, build 26B131 (`sw_vers`).
- Hypothesis: routing both C reads and CLI presentation through `general::get()`
  and the shared catalog pair conversion removes the observed API drift.
- Gates: C `model` equals filtered CLI `model`; C and CLI serial are masked;
  unknown-page rejection still returns the expected error; the locked workspace
  check and targeted ABI/treemap tests pass; no settings stores are written.
- Results: `cargo check --locked --workspace` passed; 3 focused C ABI Rust
  tests passed; `scripts/test_cabi_client.py` passed; C ABI contract checks
  passed 3/3; treemap/atlas checks passed 8/8. The C fixture output was exactly
  the same model token as filtered CLI output. No Settings UI was used.
- Slint source still reads `general::get()` directly; this is source-path
  alignment only, not a runtime Slint comparison or whole-product acceptance.

The first failed probe was useful regression evidence: before the fix, the C
client exited 5, and the CLI returned all General keys despite a requested
single key. Both checks now pass. The integrated error fixture remains under
`tests/cabi_error_client.c`; its repeatable macOS harness is
`scripts/test_cabi_client.py`.

SHA-256 for this checkpoint:

```text
crates/system-settings-core/src/catalog.rs 241c20a3fa5678d284aca6bfab853e1bbefcb3abdd32d497ea85283ac495d082
crates/ss2/src/main.rs                     2aaeed72297d7c43c437e730e434ef9cdaf7c5166e4dca11b539109e6ad4aee6
tests/cabi_error_client.c                  4a821f1cb9efb8d142bfe1dad02feed57e305b4c300e7c85cd8c3b9f3d58f6e2
scripts/test_cabi_client.py                fce0fa719a67d1e38e38b03a932043cdcc24d567c4e72dd372a1a8d89ec734b9
target/debug/libsystem_settings_core.dylib de9b641b5bef73e9a66d060cfe929ea5ee206445e625b3c0b548ccfc021a20e5
docs/progress.json                         b912a30a795f9d077fa26b925c7e97b2825cf6d2fc51d06edca1457e23e240f8
docs/re/foundation.features.json           e660b166563c287de0dd54fe59aee8f7f8304f324075c2ac40293f0b7cecc918
```

## Typed C catalog enumeration — 2027-01-02

Starting revision: `b6d656756d8c52752d417e9f2141ebc844afe654` (clean tree),
macOS 27.2.1 build 26B131. The independent C consumer could read selected
General values, but there was no typed C surface for catalog traversal. Added
versioned `ss2_catalog_count_v1` and `ss2_catalog_item_v1`, backed by the same
cached sidebar-ordered `CatalogItem` registry used by the CLI and Slint source.
The v1 descriptor exposes section, subsection, key, label, typed access and a
sensitive flag with caller-owned output buffers. It is metadata discovery only;
it does not define typed setting values, defaults, bounds, runtime capabilities,
or authorization workflows.

The linked C fixture enumerated 525 descriptors and its full `--catalog-all`
output matched `ss2 catalog` byte-for-byte; the 11 General rows matched too.
Rust checks cover descriptor size negotiation, no writes to short buffers,
metadata/flags and out-of-range indices. The existing independent C read/error
checks also passed. This establishes registry metadata parity between C and
CLI on this build. It does not establish runtime Slint parity or current-build
acceptance for pane behavior. No Settings store was read or written by the
catalog enumeration itself.

- Hypothesis: a versioned C descriptor over the shared catalog can give a
  non-Slint consumer stable metadata without duplicating the feature registry.
- Gates: 525-row count and complete enumeration; C output equals full CLI and
  General catalog output; size-query and short-buffer behavior; typed access
  and sensitive flags; out-of-range status; locked workspace check and scoped
  deterministic tests.
- Results: `cargo check --locked --workspace` passed; the focused descriptor
  Rust test passed (1/1); C ABI contract tests passed (4/4); the linked C/CLI
  harness passed; treemap checks passed (8/8); `treemap_data.py --check`
  passed. The harness reported 525 descriptors. Added a macOS CI job to run the
  focused Rust test and link/compare the independent C client. Build output
  contains existing keyboard dead-code, clashing CFString declaration, and
  Slint deprecated/ineffective-property warnings.

SHA-256:

```text
crates/system-settings-core/src/catalog.rs       d36d87ef04cfc47cf62a15affdc4dab228f52b563b146f6e8a64123a07942023
crates/system-settings-core/src/cabi.rs          a97e9abeda5ec9ca966b195f05808ab6fcda97b1ebb540ecf4033dd0aa3bc74d
include/ss2.h                                    1074f5620b2fc0313092662f891f8d2c619b6f834b7e6c89956d699e139dd0d0
scripts/test_cabi_client.py                      3da5f18eca6e682251744b1255a9b545c4bbbf9b81bfa7eab7c5186deb046063
scripts/test_cabi_contract.py                    dc5c6ecd42692e2eb9add9f9bdf1b7f4792a9027a4b507a4cba70935940d00a1
tests/cabi_error_client.c                        a91bedc4f05e4e18fe0c745adf5567cf22195a30da56cef38f62b1693b7b1783
docs/progress.json                               7befbf302bd07462fe728780efd35cd17a74956cc116463df1860802487bdfb5
docs/re/foundation.features.json                 e914337f241250a3ee4cef5bcaf2de9e8beecb14850a8a538d7f89c393f73b94
.github/workflows/treemap.yml                    6a1cf7a5b1bd16642542051771a88bf2de4eade9c6140e71fddc2e11e32539ae
target/debug/libsystem_settings_core.dylib        c7dd6e889ca778b9d82aa34d64f608842c4d99f6e50a78c0057c56ba5f2a9a4b
```

## C client cross-section read parity — 2027-01-02

Starting revision: `4fb894be5d7a1aa9fa97154c6f0db537bf82617c` (clean tree),
macOS 27.2.1 build 26B131. The C fixture already checked General model and
masked serial reads against the CLI. Added a read-only `--appearance-theme`
path to the linked fixture and byte-compared its `ss2_get("appearance",
"theme", ...)` result with `ss2 get appearance theme`.

- Hypothesis: the non-Slint C read API and CLI agree for a second section backed
  by a different existing module, without adding another value implementation.
- Gates: C and CLI theme output match exactly; prior General model/masking,
  unknown-page error receipt, and complete 525-descriptor catalog checks stay
  green; C header/ABI contract checks pass; no host settings writes.
- Results: the macOS linked-client harness passed and reported 525 descriptor
  matches plus General model and Appearance theme parity; all four C ABI
  contract checks passed; `git diff --check` passed. Theme was read from the
  existing host state and not changed. This is a cross-client read check, not
  live Settings two-way acceptance or Slint runtime proof.

SHA-256:

```text
tests/cabi_error_client.c      edd2fddeaaf92e4077517ede4f69942a2cc44f0c7a7382347f80cdfa40db22e1
scripts/test_cabi_client.py    681351fb022cbaa833a7cef5333628af11f893c3dce1401a12c79a4505ec2bea
README.md                      d0f0117e327e3766c4df85cf93fdbd719089f9a486c5a194eb88694136f8969a
docs/AGENT-PROGRESS.md         18814432a3669889c5e00e28ce64be3bbb2d56b8ff2be4f4f623769e7f635007
```

## Shared Appearance enum C contract — 2027-01-02

Starting from clean `077a2c23bfdb1aa85b06fdd081c01e59292eaec2` on macOS 27.2.1
build 26B131, consolidated the typed theme and accent reads into
`ss2_appearance_get_enum_v1(field, out_value)`. Stable field IDs are Theme=0
and Accent=1; each field retains its own stable value codes. The specific
`ss2_appearance_get_theme_v1` and `ss2_appearance_get_accent_v1` functions now
delegate to this dispatcher for compatibility. The dispatcher reads the
existing shared `appearance::get()` snapshot once and selects the corresponding
Rust enum encoding.

- Hypothesis: one versioned field/value dispatcher can serve both typed C
  reads while preserving existing field-specific symbols and avoiding
  duplicated retrieval logic.
- Gates: field IDs are fixed and documented; each generic result equals its
  compatibility wrapper and CLI token; unknown field returns `unsupported`
  without modifying output; all prior 525 catalog/read/error/masking checks
  pass; no settings write.
- Results: `cargo check --locked --workspace` passed; focused field-ID and
  unknown-field test passed (1/1); C client verified generic/wrapper equality
  for theme and accent, matches both CLI tokens, and passed the existing 525-row
  catalog, General, error and masking checks; C ABI contract tests passed
  (8/8). No settings were changed.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs  82021dd125024d62b493b0b6495bf04c8e35391c71a20cb120e79baf1afcaed7
include/ss2.h                            f694f6b2f47381d48409a52f5d85ae4678e09a5592934343aecc1f16af3e510a
tests/cabi_error_client.c                64ba1c709f5aa067d75365616f2e1b8ad8e3d174ecc9f7c21a05df5f087f67db
scripts/test_cabi_client.py              d73ea698a9e1ae8fc209102bbe855b4d0dda577cb7c603bf3df61adb7638ff54
scripts/test_cabi_contract.py            381efd80232578cd5d834217fed12727353b6e715dd5cd3e06982fa6e6400189
docs/ARCHITECTURE.md                     8283eaa7d8dd1fd49046007b1b019a896a9a6b12722074aa2322f1112f4d5bd0
README.md                                f086650028ccf3a1cc9e688df0e488226dcf5d3312bb692b11a04262c1fbf8de
docs/AGENT-PROGRESS.md                   b2415a55bcda084158b442f15cee61aac419bbb3663a8a2d877e0ae544f73f50
docs/re/foundation.features.json         2bc40821678be412d99a609611f9498f18f1d6c9ff6b1d007abbfa7fff97df05
docs/progress.json                       d34631bff63f8f126f8de780e24ef3b845695276d804f050fc7a1e79170722fe
```

## Typed Appearance accent C read — 2027-01-02

Starting from clean `15fb18e667ab018d4b1e32c60b86fe45af991f74` on macOS 27.2.1
build 26B131, added `ss2_appearance_get_accent_v1(uint32_t *out_accent)` over
the existing Rust `appearance::get().accent` enum. The stable v1 wire values
are Multicolor=0, Blue=1, Purple=2, Pink=3, Red=4, Orange=5, Yellow=6,
Green=7, Graphite=8. The independent C consumer maps the value to the existing
public token and matches `ss2 get appearance accent`. Null output is rejected
and reports the typed invalid-argument category.

- Hypothesis: the non-Slint client can read a nine-option Rust enum through a
  stable typed C contract and preserve the same public token as the CLI.
- Gates: Rust mapping test covers every enum variant; C token mapping equals
  the CLI; null output is rejected with invalid-argument; prior typed theme,
  General read, error receipt, sensitive masking and all 525 catalog rows stay
  green; no preference writes.
- Results: `cargo check --locked --workspace` passed; all nine accent mappings
  passed (1/1 focused Rust test); linked C client passed and matched accent
  and theme tokens, General model, masked serial, error receipts and the full
  525-entry catalog; C ABI contract tests passed (7/7). The tested accent was
  only read. This is one more typed read contract, not full Appearance or
  runtime Slint acceptance.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs  abc0198ff2b5f9ed527653c09542ac07211db351a1866d9ac980fbb4f8ebe6ae
include/ss2.h                            f8ecf5c4e718f0f47d04df1b5488866290b00fe579b3f327c41b3981e91a6b46
tests/cabi_error_client.c                39f5caa7f3fd105914af177d029af1c57c39f57271844c4fc1a18c17f49eb857
scripts/test_cabi_client.py              d73ea698a9e1ae8fc209102bbe855b4d0dda577cb7c603bf3df61adb7638ff54
scripts/test_cabi_contract.py            08b8e4fd2679efe9641f10bee9eefad6e829e7568a0a010c2ed64c6eced87fc0
docs/ARCHITECTURE.md                     29682b00e2c2f17647618ef5a7e4b8a0dbf2b0a2a839dcca5e3353b4be9baf4f
README.md                                b2ab29765cfc74741e561e939476d8b8d374b6549f6eddb89cf0243b8ecbd71f
docs/AGENT-PROGRESS.md                   258a367cd50ad5cb067ec91463184326883d6c41a06513a6efbce5ceb797342d
docs/re/foundation.features.json         a254a5f6a0ce8ef120fe58be068905c64a92c22ae4b8a96b7e5cb515927134ba
docs/progress.json                       59ff47d790304925cf808f0f14e70cd08fd51787677b773307f22bd4f0f8e24e
```

## Typed Appearance theme C read — 2027-01-02

Starting from clean `a1173b2c396d82e5a8ba59fedeed62362c96780e` on macOS 27.2.1
build 26B131, added `ss2_appearance_get_theme_v1(uint32_t *out_theme)` over the
existing Rust `appearance::get()` result. The versioned enum is Light=0,
Dark=1, Auto=2; the C consumer maps it back to the existing public token and
compares it with `ss2 get appearance theme`. A null output pointer returns an
error and sets `SS2_ERROR_INVALID_ARGUMENT`. This is a read-only, single-field
typed API example. It does not add value/default/bounds descriptors for the
remaining registry.

- Hypothesis: a typed versioned C read can consume the existing Rust enum and
  produce the same public token as the CLI without a duplicated preference
  implementation.
- Gates: pure Rust enum mapping test covers all three values; linked C client
  output matches the CLI exactly; null pointer rejection carries the typed
  invalid-argument code; existing 525-row catalog, General and Appearance
  string-read parity, and error receipt stay green; no settings writes.
- Results: `cargo check --locked --workspace` passed; focused enum mapping test
  passed (1/1); linked C client passed with 525 catalog rows, General model,
  string and typed Appearance theme reads, masked serial and error checks;
  C ABI contract tests passed (6/6); treemap checks passed (8/8); generated
  data check passed. The live value was only read, not changed. This is not
  two-way Settings or runtime Slint acceptance. Its GitHub workflow was queued
  at the prior checkpoint and later completed successfully before this pass.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs  2ed5d1f2fad88da11aadf1fc8bc877ed710518e9b8cfa5478219e8e790124e1f
include/ss2.h                            c20861c9f1f25e1078840e55f497ca0783d7ae45437603b26a96e93e478d00aa
tests/cabi_error_client.c                e7af3b410c073ff0ac2fccc5bce82564d604cd0c2f0b4ab9281f05dbc2def49b
scripts/test_cabi_client.py              725f454d3f047cf23351a2c0344922bca73b6b55938a834743718da99096aa34
scripts/test_cabi_contract.py            9d0a6c1760c3717b4b5b791339c5fbb592aad0459eab7c706a77b41d8d894675
docs/ARCHITECTURE.md                     353fdc99525b4ea504b2bcfd7fe8e47b82e4facdf20cc6bbda57efce1a1ede03
README.md                                ec9cbd7628a7aa7d0494b43241ee42e909f683b8952de6f5110a69f25ca0c31c
docs/AGENT-PROGRESS.md                   4cb67e82a7c7591c9b8e8e96e46d998c4893473751be93cec6c465a27d54e07e
docs/re/foundation.features.json         a72e2916da6dbd7f7e32b60d448aba9f8e5f729a53c5979b120c06e6eee78a89
docs/progress.json                       692f907883b5438928daf5fc5101f0b5fd3d253176669d0596dd43d08850e810
```

## Typed C error category — 2027-01-02

Starting from clean revision `14d0a6b91f78c6f0daf38b2701d165c88c58c046` on
macOS 27.2.1 build 26B131, the C ABI exposed only return status plus an error
string. Added `ss2_last_error_code_v1()` with stable coarse categories
(`none`, `invalid argument`, `unsupported`, `read-only`, `operation failed`,
`buffer too small`), preserving the existing error string and symbols. Backend
errors map to `unsupported` only for the core's `Error::Unsupported`; other
backend errors remain `operation failed` with their string detail available.

- Hypothesis: callers can branch on a versioned stable category while retaining
  the existing detailed error text and ABI.
- Gates: header and Rust declaration agree; Rust mock covers category
  transitions and successful clear; linked C consumer observes unsupported,
  read-only and short-buffer categories; prior string receipt and catalog/read
  parity remain green; no setting is changed.
- Results: focused Rust error-category test passed (1/1); C ABI contract checks
  passed (5/5); focused Rust copy/error and concurrent-caller tests passed
  (1/1 each). The linked C client passed and still matched all 525 descriptors,
  General model, Appearance theme, and masked serial against the CLI; it
  observed unsupported, read-only, buffer-too-small and cleared-success codes.
  Treemap checks passed (8/8); generated data check passed. An initial C
  harness run failed because its read-only check replaced the prior error
  before receipt comparison; moving that assertion after the receipt check
  fixed the fixture. A generated-data check also caught a stale payload after
  updating the feature note; regeneration and the final check passed. All C
  operations were rejects or reads; no host setting was written.

SHA-256:

```text
crates/system-settings-core/src/cabi.rs  fbdbf5145e787e7040a1b9b8b3aa38bc00f819c78f01231061104820cf4daec9
include/ss2.h                            507de42bd371b903438389544b57f3660929cba52430be07abaf2ab1d3e12dec
tests/cabi_error_client.c                ea7ac5ce2c67df72cba4ddff01a1708d2c45568682cead13e068b07b53f29673
scripts/test_cabi_contract.py            3b091768c3590c26684616b790e89d323c9f00cc4f01c1e61fc1ba89171d953d
docs/ARCHITECTURE.md                     209d365ab19e89b57fe1faae5c7b78ca13095e3ff6f3b7686d1ddbe92a7e2839
README.md                                8513dcc63f93851697a2aa5e81c9724e7e00afbdeb9be394938c3ea5ecbf5c9a
docs/AGENT-PROGRESS.md                   b8abac74960156e24f702a2d35fda4f989f8b908e757b540260af2094405f4d0
docs/re/foundation.features.json         8916fd3b5ab6737290a16d816bb881c68fe90c885538de401d8f4c7a7433830b
docs/progress.json                       4cfd2fbb01edb38f2ff443fe22e6c1f7875151ef8737d794a45937e97f70c2f6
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
