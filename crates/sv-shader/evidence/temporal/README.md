# Source-pinned selected TAA2/U shader adapter

**Current correction:** see [DEPTH-ASPECT-CORRECTION.md](DEPTH-ASPECT-CORRECTION.md).
`TRANSFORM` is now `taa2-original-cfg-typed-v3`. Main2640/2646 USER2+70 and
prepare2644 USER2+20 carry `DepthAspectFloat` for their actual input176+08 / BF1A428
DEPTH-only Float view. Main USER0+C0 / USER2+10 remain separate Uint stencil views.
No generic numeric/aspect admission is relaxed. The v3 compile-only receipts are in
`depth-aspect-correction/`; no v3 lowering/validator/test/GPU acceptance is claimed.

**Prior optional-history correction after 4de2ce67:** see
[OPTIONAL-HISTORY-CORRECTION.md](OPTIONAL-HISTORY-CORRECTION.md).
Main sampled USER2+50 remains universally `SourceSelectedFloat`, requiring the recorder's
actual real-R8-history or reset existing-black-owner proof on each publication. Storage230
remains exactly R8_UNORM. That correction's v2 compile-only receipts are separate.
The historical 44-module receipts below and `file-manifest.json` describe the original
v1 release, not v2 or v3 validation.

## Scope and dependencies

`sv_shader::temporal` implements the source-specialization prerequisite for temporal recorder task `t_58f7ef37`. It does **not** implement the normal temporal recorder, CPU producer, resource owner, installer, chain wiring or T5 integration. No renderer-context mirror was imported. No fixture or original shader payload is distributed.

Base: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. Selective prerequisites:

- shared shader checkpoint `1add05e67745fab3d7fce232fd291bfa557e05bb`;
- sole typed-format owner `ee04805abfacfa7f2f6f53d889d15dc4e368290e`;
- original-ELF/static temporal diagnosis `0764a16e872d95bb7cb6d1d15c0a48f5810a002a`.

The original ELF identity, selected SGA wrapper/code fingerprints, original CFG and CPU binders are in `crates/skylinevice-arena-host/src/post/native_post/temporal_access_evidence/`. These six archived sources are a **reference catalogue, not live 1.002 stages**. Admission checks the entire code SHA256 **and** pinned exact StageInput metadata SHA256, stage/family, recipe, effect, wave and workgroup. A hash, metadata, or source-version mismatch returns the existing typed `sv_shader::Unsupported`; ordinal/name matching is insufficient.

## Executable API

```rust,ignore
use sv_shader::temporal::*;

// identity is supplied by the actual mounted readiness owner, including archive/member identity,
// selected effect/technique/relative recipe and publication generations. metadata_sha256 is also
// checked against the adapter's independent six-source catalogue, not just this caller's digest.
let mounted = Arc::new(MountedTemporalLease::new(identity, actual_readiness_owner_arc));
let selected = adapt(&stage_input, mounted.clone(), Some(&immutable_a208), &options, &device)?;
// Pass None for non-main recipes: their real A/B/local bindings are checked in the recorder,
// and must not be fabricated as a main-resolve A snapshot.

selected.verify_context(&mounted, &current_device_identity)?;
selected.verify_bound_a(&uploaded_a208, &actual_cpu_binding_publication)?;
// For an immutable cached pipeline with a fresh numeric A upload:
selected.verify_variant(&fresh_uploaded_a208, &fresh_cpu_binding_publication)?;
```

`DeviceIdentity` carries the actual logical-device epoch and a SHA256 identity for its final **enabled** features. This is cache/admission identity, not feature enablement or a feature-check waiver. `MountedTemporalLease` retains the real opaque catalogue/readiness owner Arc; `verify_context` rejects a different publication, retained owner or device identity. Image/resource leases are separate consumer obligations.

`SelectedTemporalProgram` is immutable. Borrowed accessors expose:

- `lowered()`: actual final SPIR-V, descriptors, workgroup and wave policy;
- `identity()`: source/metadata/transform/module/manifest/cache fingerprints;
- `variant()`, `constant_a()`: canonical source-proved predicates and unmodified main A snapshot;
- `required_bindings()`: final declarations and actual descriptor-load/query/texel-read/write/buffer access counts;
- `accesses()`: actual final instruction word offset/opcode/native binding;
- `original_to_native()`: original reflection binding → selected dense native binding, with full ResourcePath and kind/detail join (including static sampler identities);
- `pc_relocations()`: all retained original instruction PCs → specialized PCs, original/relocated branch targets, fixed edge decisions, black-X replacements and byte-equality receipts for unselected instructions.

The cache fingerprint includes source bytes, exact metadata, mount/archive/member/effect/technique/recipe/readiness, transform identity and transformed ISA, canonical variant, options, final descriptor types/formats/access shape, actual emitted module digest, wave/subgroup policy and device epoch/enabled-feature identity. Resource allocation generations stay in per-record leased resource proofs. Numeric A values may vary within a canonical variant, but every fresh upload must match its actual CPU binding publication.

## Original instruction specialization

For main stages, the variant is derived from exactly 208 immutable A bytes: `A68!=0`, `Aa4!=0`, `A48!=0`, `A60==0`, `A64!=0`. Current-input/reset fields are canonicalized away when entity is disabled. Non-main stages have no main-A variant.

Only the diagnosed original branch edges are specialized. Optional false removes sampled50 **and** storage230; optional true retains the original VCC pixel predicate. Integer output removes float210 or integer250 mutually exclusively, without changing packed RGB9E5 encoding arithmetic. Entity/current gates remove only the proved unreachable input regions. Entity-disabled paths still write 1D0/1F0. On the source-proved existing-Float-black packed route, only the exact 30/F0 `image_load X` instructions become predicated raw-zero `v_mov_b32`; the original valid black X and OOB result are both zero. No fake integer black resource is bound. Other numeric/address instructions remain in source order and byte-identical; A60's numeric uses remain raw and unmodified.

The adapter traverses specialized instruction reachability before reflection, compacts the reachable source stream, relocates **every** retained branch, rebuilds/validates its CFG, then reflects/lowers it. All removed descriptors are absent from actual final variable declarations, descriptor loads, image queries, reads, samples and stores, not filtered from metadata after emission.

### Last-binder admission limit (explicit, no silent workaround)

`nested/DIAGNOSIS.md:30–39` says setupA refreshes packed/stencil/current-entity bindings only when original input60==1; other values preserve the previous binder. A64 alone is not proof of the actual binding. `TemporalBindingPublication::new(publication, a208, route)` records the same-publication A digest and actual CPU packed route (`Unused`, `RealUintPair`, `ExistingFloatBlack`). `verify_variant` refuses a route/A disagreement. The consumer must carry real last-binder state and prove applicable input60 domain / A64 correspondence; it must not claim all inherited states supported from A64 alone. This obligation was routed to the existing CPU/recorder owner `t_58f7ef37` (comment292), whose scope already includes last-binder publication. No unproved operation is silenced to admit such a frame.

## Selected numeric types and formats

No shared format-owner files were edited. The adapter consumes the existing `ReflectOptions.comp_hints` (`Comp::Uint`) and `storage_formats` (`StorageImageFormat`) API. Actual final `OpTypeImage` numeric types/formats are parsed independently of those requests and checked against the recipe; mismatches fail before returning a manifest. `FormatProof` includes both the parsed emitted format and a typed `ViewFormatRequirement` for consumer admission; sampled packed formats reuse the shared enum without turning them into storage descriptors.

| Selected role | Shader numeric / native format obligation |
|---|---|
| Main USER0+C0, live USER2+10 | Uint **stencil-only** views; combined backing format alone is insufficient |
| Main live30/F0 | Uint R16_UINT / R8_UINT; absent for source-proved black variant |
| Main selected250 | Uint R32_UINT, raw RGB9E5 packed bits |
| Main1B0 | **Float** sampled primary; integer history uses RGB9E5 alias of the same mutable R32_UINT backing (or exact producer-selected scene fallback) |
| Main150 | Float R8_UNORM, never infer Uint from the historical symbol name |
| Main50 | Float X, source-selected real R8_UNORM history or actual existing opaque-black reset default; prove the selected owner from fresh raw A64 even when entity is disabled |
| Main230 | Float R8_UNORM |
| Main1F0 | Float RG8_UNORM, unconditional output |
| CS2641 storage40/60 | Uint R16_UINT / R8_UINT |
| CS2642 sampled0/20 | Uint R16_UINT / R8_UINT |
| CS2642 storage60 | Float RG8_UNORM |
| CS2644 storageC0 | Float R8_UNORM |

Main stages use Wave32 (dispatch modifier8001), workgroup8×8. CS2641/2642 use Wave64 (modifier1), workgroup16×16. CS2644/2645 use Wave64, workgroup8×8. Main output layouts contain **4** storage bindings without optional history, **5** with it, never six. Final storage writes in all44 selected modules have zero `OpImageRead` preservation dependencies. Generic partially-masked RGBA is unchanged and still reads old data; typed partial RG likewise still reads its real omitted channel. Full R/RG writes rely on the sole shared physical-format lowering, not a local competing mask map.

The consumer still checks actual enabled features/capabilities, effective sampled/storage usage, exact numeric class/aspect and view format, identity storage swizzle, extent/subresource/rectangle, content generation, initialization, accepted-segment dependencies and GPU lifetime. No allocation, Arc or view publication is an initialization witness. Full-physical-channel stores waive only a **nonexistent-channel preservation read**, never a real earlier read.

## Reproduction and receipts

Run `reproduce.py` with native-Windows absolute paths:

```text
py -3.12 crates/sv-shader/evidence/temporal/reproduce.py --source-dir D:/.../in-complete --validator D:/VulkanSDK/1.4.363.1/Bin/spirv-val.exe --target-dir D:/.../private-temporal-build --out D:/.../private-temporal-receipts
```

It checks exact local wrapper hashes, runs private default/fxdb `cargo check --all-targets` and builds/runs only the offline lowering example. The example visits20 canonical variants of each main stage (all integer/optional crossed with applicable entity/current/reset combinations), plus CS2641/42/44/45. The script runs external `spirv-val --target-env vulkan1.3` on all44 modules and independently parses final types/declarations/operations to join every actual access with the emitted manifests. There is no shader interpreter, unit-test invocation, GPU, window or title execution.

Actual receipts: `receipt.json`, `variants.tsv`, `required.tsv`, `accesses.tsv`, `remap.tsv`, `relocation.tsv`, and tracked build/check/lower/validator logs. Module binaries and original source wrappers remain local; they are not committed. All44 actual modules validated. Required/remap rows938, actual access rows7345, instruction relocation rows59126. `file-manifest.json` seals canonical Git blob bytes, not Windows checkout newlines.

Seven new regressions were authored and typechecked, **not run**: three module tests (raw-A/canonicalization, typed source mismatch, relocation/backedges), and four integration tests (full R/RG no-read, partial RGBA/RG reads retained, nonboolean raw-A semantics, opt-in real-source matrix covering variant/A/binder/metadata/source/device/readiness mismatches). Parent commands, when authorized:

```text
cargo test -p sv-shader temporal::tests
cargo test -p sv-shader --test temporal_access
set SV_TEMPORAL_STAGE_DIR=D:/.../in-complete
cargo test -p sv-shader --features fxdb --test temporal_access temporal_actual_source_matrix_variants_bindings_metadata_and_device_identity -- --ignored --exact
```

The ignored test's full name is `temporal_actual_source_matrix_variants_bindings_metadata_and_device_identity`; use that exact name with `--exact` (or omit `--exact`). No passing test or runtime semantic-equivalence claim is made by this prerequisite.
