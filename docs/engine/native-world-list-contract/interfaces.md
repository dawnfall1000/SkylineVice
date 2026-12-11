# Native ownership and API seam

**Proposed interfaces, not compiled/installed implementation.** These types are logical values; do not allocate them in the title or reproduce renderer memory at `fs:-0x28`. A title pointer below is an identity/input read through the existing checked TitleMemory facility. No second scene, effect, resource or upload registry is created.

```rust
// Newtype names and signatures are this handoff's design, not recovered C++ symbols.
struct WorldListCall<'a> {
    phase: TitlePhaseIdentity,
    job: u32,
    list: BorrowedTitleList<'a>, // capacity/count/entries, owner lifetime held through traversal
    kind: u32, view: u32, queue_view: u32, input: u32, slice: i32, extra: u32,
    masks: ListMasks, lod_gate: bool,
    selection: ListSelection, // Single or PrepareThenExecute (stock selector2/3/6)
}
struct ListMasks { required_class: u32, forbidden_class: u32,
                   required_pass: u16, forbidden_pass: u16 }
enum ListSelection { Single, PrepareThenExecute }
struct TechniqueProfiles { current: ProfileId, fallback: Option<ProfileId> }
struct NativeSelectionScope {
    profiles: TechniqueProfiles,
    phase_saved_profile: Option<ProfileId>, // legacy signed -1 = absent, not ID255
    geometry_predicate: GeometryPredicate, effect_predicate: EffectPredicate,
    // Native logical CPU-selection values, not an addressable old TLS layout:
    list_stage: ListStage, current_item: Option<u32>, active_camera: TitleCameraIdentity,
    visibility: VisibilitySelection,
}
struct VisibilitySelection { lane: i32, mode: u32, ordinal: u32 }
enum ListStage { Single, Prepare, Execute }
struct ProxyInvocation {
    source: TitleObjectIdentity, proxy: TitleObjectIdentity,
    vptr: TitleVtableIdentity, entry_ordinal: u32,
    params: DecodedDrawParams, // exact typed fields in lists.md, no stock callback pointer
}
fn run_world_list(call: WorldListCall, state: &mut NativeSelectionScope,
                  renderer: &mut ExistingNativeRecording) -> Result<ListReceipt>;
fn dispatch_proxy(inv: ProxyInvocation, state: &mut NativeSelectionScope,
                  renderer: &mut ExistingNativeRecording) -> Result<ProxyReceipt>;
```

`dispatch_proxy` is one shared typed native operation by verified actual slot-6 target/address-point family, not a series of per-callsite native arms. Its classification comes from `proxies.tsv` and `indirects.tsv`. Validate the vptr through the title image/relocation map and bounded memory reads. Constructor identity establishes layout, not live coverage. An unknown receiver is a named missing owner, never a successful stock call. A native no-effect receipt must correspond to an original explicit empty branch, not an unlinked pipeline or discarded work. Counters separate filtered entries, CPU-selected entries, explicit no-effect branches, owner refusal and recorded/submitted GPU work.

## State and callback ownership

- Retain the stock title CPU scene/LOD/material/list producers only after proving the selected transitive call graph is CPU-safe. The source CPU objects and original transform/LOD/material/bucket/item selection remain authoritative. Do not fabricate a scene or preload unrelated geometry.
- Native entry replacements for jobs69/70/71 resolve the title phase table and explicit inputs in `lists.md`. Their body must not replay stock begin/end/list/renderer pre/post around a dummy context. Keep scheduler ordering, resource accesses and constant updates in existing native job/recording services.
- `GeometryPredicate` is a closed semantic variant with producer inputs (e.g. visibility bitset, material-mask parameter, explicit material-type17 predicate), not a guest function pointer. `EffectPredicate` includes the proved selected-effect equality. Preserve null/absent as no extra predicate and preserve each producer's scope/restore. Missing producer join is an error distinct from predicate false. See `00312650` sequence in `proxies.md`; mask fallback uses defaultPart even when TLS part override selects another material.
- Per-entry callbacks are semantic operations: null/known CPU predicate and batch-scissor transition. Implement `0648E750` as native state; do not invoke its renderer tail. Distinct batch callbacks from other list callers require their own contract and are not aliases merely because cb1 uses the same ABI.
- CPU leaf transform/origin getters enumerated in `proxies.md` can continue stock with their actual receiver/out arguments. Mixed proxy bodies, `028AC9A0`, MD/material/draw methods and renderer-facing camera helpers cannot. A CPU slice inside a mixed body is re-expressed from the recovered inputs, not entered by an interior jump.
- Native scope teardown runs on success, explicit empty branch and failure. Profile restoration follows the exact producer: phase sentinel default2 versus saved current, fallback disabled; proxy registered reset versus saved current; nested remap outermost depth only. Do not use a generic restore-everything RAII token where stock intentionally drops fallback.

## Effect selector and material/item pipeline

```rust
// Extend the EXISTING row180 FXDB/effect owner, not a parallel catalogue.
struct EffectSelectorInput {
    effect: OwnedEffectIdentity, // readiness/publication generation included
    profiles: TechniqueProfiles,
    kind: u8, // normalized by the correct caller's rule
}
fn select_technique(input: EffectSelectorInput,
                    profiles: &AdmittedProfileKeys) -> Result<Option<SelectedTechnique>>;
struct SelectedTechnique { selector: u8, first_pass: u16, pass_count: u8 }
fn select_explicit_pass(effect: OwnedEffectIdentity, selector: u8,
                        variation: u32) -> Result<OwnedPassSelection>;
```

`None` means a legitimate stock `ff` miss or zero-pass technique. Missing profile input, invalid source layout, unsupported name rewriting and missing native pass link are distinct. Only selector miss invokes permitted fallback; failure to lower/compile/bind a selected shader never triggers another CPU technique. Profile-key admission is tied to effect load/publication until late-registration policy is established. The first-match ordered hash join and byte bound are specified in `techniques.md`.

- `0009B250`: normalize signed caller kind <=7 by +8 then low8. `00301320`: read item+0x40 bias bit39 first, add bias, then normalize and low8. `00316600`: incoming normalized low byte directly. These are separate adapters into the same selector service, not separate registries. `00312A10` column16/17 availability probe must disable fallback and must not run console preparation.
- For a selected technique traverse relative pass `0..count` in order; feed `(binding, selector, relative_pass)` into `984c0e8f`'s context-independent `world_material` service. Existing `OwnedEffects::resolve` owns readiness and checks pass range/link. `011DE090` callers already supply selector+variation; resolve explicitly without selecting profile again. Native `+C78` handles stay opaque identities.
- Retain CPU model transforms, selected group/item/LOD/material, exact geometry path and required meshlet/visibility work. Acquire group/item through `world_item`, coherent leased root/layout generation, then existing native raster pipeline. No render readiness check may substitute another item/material. Classic indexed support does not close raw/meshlet/active Path A.
- Existing material transaction restores touched binding/constant/sampler/epoch state on failure, invalidates pending pass/recipe and keeps committed fixed state as defined. Never rewind ring slices retained by earlier draws. Preserve ordering of fixed-state application/restoration around each pass, camera K delta semantics and resource completion leases.

## Static proof versus installation checks

This handoff settles the above native state/API shape and exact decoder/selector arithmetic. It does not mark any owner installed. Integrator checks actual ELF symbol binding and hook bytes, exact queued aliases, admitted profile rows and native mode2 owner, constructor/publication joins for unresolved indirects, shader reflection/raster submission and required lighting/post outputs. Then fresh boundary coverage must close the milestone path before a normal unattended title boot. Fixtures/CPU handling returns are not scene acceptance. Keep rejected operations explicit instead of falsely incrementing draw receipts.
