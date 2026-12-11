# Consumer ABI and exclusive file handoff

Task `t_b41a619e`, coherent runtime `7cefa165`. Read [constructor-joins.md](constructor-joins.md) first: The composite two-input ABI and the matching type30 payload class are recovered; heterogeneous predecessor types, required CPU producer lifetimes and admission ordering are **not** closed. The signatures below settle integration ownership; they are a proposed Rust-internal interface, not guest ABI, compiled code, live implementation or an invented lease producer. No new scene/effect/resource/upload catalogue is authorized.

## Disjoint ownership

All paths below are under `crates/skylinevice-arena-host/src` unless qualified.

| Worker/card | Exclusive files | Public seam it supplies | Must not edit |
|---|---|---|---|
| `t_fe76605a` jobs | `prim/native_geometry/world_job.rs`, its tests; `world_list.rs` and list tests; new `sched/native_world_jobs.rs`, `sched/native_world_state.rs` and their tests | phase decoder, concrete `NativeJob`, transactional concrete `NativeListSink`, logical scope and receipt accounting, job registration list | world_proxy/world_visibility, row180, shared installer/mod/lib wiring |
| `t_98395d52` proxy + selection | `prim/native_geometry/world_proxy.rs`, its tests; existing `world_select.rs`, `world_material.rs`, `world_item.rs`, `world_raster.rs` and their tests only for coherent input/identity joins; row180 `sched/startup_row180_passtables.rs` admission extension | typed proxy prepare/execute, same-publication selection/material join; existing FXDB owner's admitted keys retrieval | world_job/world_list/world_visibility, archive publication owner files without parent coordination, shared installers |
| `t_540dd45f` visibility | `prim/native_geometry/world_visibility.rs`, its tests; new `sched/native_world_visibility.rs` and tests | mode/lane/ordinal state and real mode2/activePathA resource/indirect-output producers, explicit leases/barriers | proxy/job/selection/material files, native_lighting/native_post/RT |
| `t_ecf3cb67` integrator | `native_geometry/mod.rs`, host `lib.rs`/startup_output module wiring and existing job-facade registration wiring | joins the three concrete providers once; no duplicate source registries | sibling-owned implementation files except conflict resolution with owner |
| `t_f72de62d` parent | shared installer/symbol lists, version rebinding and stage integration; archive semantic/full FXDB publication insertion points | exact named installer byte checks and load-event wiring; runs all tests/build/stage/boot after gate | silently replacing the implementation acceptance by handled/skip |

`startup_row180_passtables.rs` is a hotspot: only `t_98395d52` owns its Tables/retain/admission edits. Parent may wire the existing mount's snapshot into this provider but must not concurrently rewrite Tables. Archive publication locations are `startup_output.rs:1513–1555` and `abi/startup_full_effect_mount.rs:178–260`; they are not permission for the proxy worker to edit those files uncoordinated. Parent must apply any needed extension there. The complete writer synchronization rule is still a research prerequisite, not delegated as an unexplained guard.

Existing `0a9cc928` has selection/material/publication and resource decoder changes overlapping the proxy assignment. Workers start from exact7cefa165, selectively replay **their files**, and cite which hunks they reused; do not merge legacy context-mirror geometry or two complete divergent owner trees.

## Interface dependency direction

```text
row180 Tables/readiness -> world_select -> world_proxy -> world_job -> sched/native_world_jobs
world_item/root owners -----------------> world_proxy
world_visibility -----------------------> world_proxy + world_job
BindTables / FrameRing / existing with_submission -> world_job recording adapter
```

`world_visibility` must not depend on `world_job` or private `world_proxy` structs. Keep shared profile logic in existing `world_select::ProfileState`, not duplicated per job/proxy. The job borrows that single state through all scopes and both traversals; phase-save is consumable, nested remap is outermost-depth shared. Source-specific exits disable fallback as mapped, not generic save/restore of all fields.

## Required logical values

- **PhaseSource** (`world_job`): `{image, queued_fn_va, phase_address, render_bank:i32, phase_slot:u32, record_address, list_address, queue_view:u32}`. Decoder uses the original table expression in `constructor-joins.md`; record/list pointers remain real title addresses. Native pass ID/ordinal is not an input. Addresses are read through checked `TitleMemory`, arithmetic checked with original width/signedness preserved. Bank validation is not a new game-state refusal; invalid/unreadable native memory is diagnosed at the actual read.
- **TitleProducerBorrow<'a>**: a *capability*, not a bool/pointer placeholder. Only a proven CPU owner/fence may create it. It guarantees list/proxy/resource/child immutability and liveness through each selected capture and synchronous deferred replay. No `unsafe fn new` whose only caller promise is 'copied Vec' is acceptable. Until the writer-side frontier is closed there is no production constructor for this capability. GPU leases have a different lifetime.
- **ProxyCall<'a>** (`world_proxy`): `{source_identity, proxy_identity, vptr_identity, entry_ordinal, params:world_list::DrawParams, stage:world_list::StageContext, producer_borrow:&'a TitleProducerBorrow, profile_state:&'a mut world_select::ProfileState}`. Pointer identities are diagnostics/lookup inputs; owned outputs must not dereference them after the capability expires. The public dispatch accepts actual vptr+30 identity with constructor provenance; membership in33 candidates alone does not establish a callable stock method or live type.
- **VisibilityState** (`world_visibility`): actual `{lane:i32, mode:u32, ordinal:u32}` plus real producer-selected LOD/meshlet choice, never substituted job/list/profile IDs. Lane is8/4/6 for jobs69/70/71 when `!B3F4EB0`; visibility begin mode2 work is not optional because classic raster happens to be available.
- **ResourceKeyInput** (`world_proxy`): `NotSelected` versus `Selected {key:u64, origin:RegistryDefault|Type30Override}`. Zero is a selected value. Decoder also returns an explicit unresolved heterogeneous receiver error with node/payload/vptr/site; not a silent fallback. It must not claim resource readiness. The native resource owner resolves the opaque key to the actual bound resource/slice/format and a generation/completion lease.
- **OwnedDrawInput** (`world_proxy`): complete owned data needed to build `world_raster::DrawInputs`, including actual chosen group/item/material, selected technique+relative pass, coherent `world_item::GeometryPacket` and vertex declarations/layout, index extrema proof, model/camera/fixed state, `BindTables::Snapshot`, `UserDataShadow`, inline-root bindings, samplers, viewport/scissor and leased targets. Temporary byte slices in `DrawInputs` are borrowed from this packet only during prepare. Scalars/camera/fixed/LOD are recovered engine choices, not zero/default fill.

## Method/operation ownership

Use the existing checked types wherever possible rather than introducing a second family of raw pointer records. The following operation names are the agreed module surface; implementing workers may adjust private helper names, not transfer ownership.

```text
world_job::resolve_phase_source(image, TitleMemory, JobRef) -> Result<PhaseSource>
world_job::native_jobs() -> Result<Vec<(u32, Arc<dyn NativeJob>)>>
world_job::run_owned_list(PhaseSource, TitleProducerBorrow, ProfileState,
                          VisibilityProvider, ProxyProvider, ExistingRecording) -> Result<WorldReceipt>

world_proxy::prepare_proxy(ProxyCall, VisibilityProvider, ExistingRootEffectResourceServices)
    -> Result<ProxyWork>
world_proxy::execute_proxy(OwnedProxyWork, ExistingRecording) -> Result<ProxyReceipt>

world_visibility::begin_phase(PhaseSource, actual_visibility_selection, ExistingRecording)
    -> Result<VisibilityScope>
world_visibility::prepare_item(VisibilityScope, actual_item_selection, producer_borrow,
                              ExistingRootServices) -> Result<VisibilityWork>
world_visibility::finish_phase(VisibilityScope, ExistingRecording) -> Result<VisibilityReceipt>

row180::owned_world_profiles(image, effect_address)
    -> Result<(OwnedEffect, Arc<AdmittedProfileKeys>)> // identical readiness/publication
```

`ProxyWork` variants must distinguish `OriginalNoEffect {site, operands}`, `OwnedClassicDraws {inputs}`, `OwnedVisibilityWork {resources, operations, completion}`, and `OwnedDeferredWork {owned_inputs, ordering}`. A missing owner/output is an error with original site+required publication, never an empty variant. `044960C0` is a trap-stub gap, not OriginalNoEffect. No `StockCallback`/`ResumeAt` variant. Prepared GPU inputs may outlive the CPU borrow only after every needed CPU byte is owned and all resources are leased; do not carry a bare child/outer pointer into deferred work.

The baseline `WorldRaster::prepare` (`world_raster.rs:710–720`) accepts device, lowered WorldPass, image, fixed tables, slot resolver, memory, FrameRing and `DrawInputs`. It produces `PreparedWorld { submission }`, **not a recorded draw**. Its classic path requires the actual index range proof and declarations; `world_item::Selection::ProvenPathAUnreachable` must come from the engine predicate, not be set to make the classic service accept data. Required mode2/PathA work gets its own supported native output; it cannot be relabelled classic or omitted. Use existing `submission::with_submission` to record the prepared work with the existing draw/command owner. Preserve actual target/resource transitions and FrameCommands/resource leases through completion.

World receipt counters separately count: filtered entries, visited proxy invocations, explicit original no-effect branches, prepared classic draws, recorded draws/dispatches, submitted command batches, native missing-output failures. `ListReceipt` counts are not GPU counts. Do not increment recorded/submitted on selector/material error or from a handled facade status.

## Job and sink transaction contract

Implement the existing `NativeJob::run(&self, &mut JobCtx) -> Result<()>`; no new per-callsite native thunk. Register exact queued callback VAs, not native pass ordinals. Open/close the real native JobScope and keep central serial/completion ownership intact.

Use `world_list::run_title_world_list` with a fresh header/entry read **for each** traversal. On base7cefa165 its stage sink receives the original WorldListCall metadata even when traversal snapshot was refreshed: fix it so `begin_stage` and the traversal see the same stage-local snapshot (the parent already flagged this on t_ecf3cb67). No immutable snapshot reuse across a barrier without an independent stability proof.

The sink owns semantic predicates, scissor transitions, typed dispatch, resource barrier between prepare/execute, scope end and abort. It must:

1. Preserve exact CPU entry filters, callback order, gated proxy+121 LOD byte forwarded to params+8, params preserved bytes, batch closure and profile scopes.
2. Save only incoming native state it actually touches. On begin/transition/end/barrier failure, unwind logical pass/profile/visibility/scissor/binding changes consistently; preserve earlier recorded GPU leases and committed work, never rewind the ring over them.
3. Keep same-profile fallback rules and consume the shared phase-save at the mapped finisher. Do not initialize the list with the exit default2.
4. Do not retain guest proxy/child pointers past the proved CPU fence or merely pin a mapped address. Deferred native work captures owned inputs while the borrow is live and preserves source order.

## FXDB admission and material publication

Extend **existing** Tables in row180; never a second catalogue. Snapshot per original **effect materialization** event, not once per mount, per draw or lazy named retain. `profile-closure.md` defines the common registrar/admission owner, the four omitted pre-mode0 registrations, and the required stream-order transfer into lazy readiness. Real native seams are identified in constructor-joins.md. Each snapshot is tied to image, init/full catalog identity and publication generation, then to the exact effect readiness and source effect address. Current/fallback profile IDs refer to the real registry rows, not techniques.

`SelectedTechnique` must be checked against the same source address **and** readiness publication before `MaterialPlan`, `WorldPass::lower`, or `WorldRaster::prepare`; pointer equality of opaque pass handles alone is insufficient on address reuse. Preserve same-column fallback only on a real FF miss, not zero-pass, invalid selector, unavailable snapshot or unlinked shader. Rows registered after that effect's load remain FF; no live refresh/backfill. Current baseline late-tail/empty-name behavior and identity joins are corrected in `0a9cc928`, not7cefa165; replay those fixes and author the regressions before consuming selection.

Unresolved writer ordering cannot be solved with count double-reads, acquire fences over ordinary foreign writes, or accepting torn rows. Invalid count>155 is a named invalid source, not clamping. Missing admission must not block unrelated native effect publication; it is an error only when a consumer requires that unadmitted selection.

## Parent installer/version requirements

`consumer-hook-plan.tsv` is generated from original bytes. It distinguishes exact callback registration from shared hook evidence and globals. These are **requests**, not applied patches or claims that a resolver exists.

- Whole jobs69/70/71 use the existing central queue dispatcher. No new entry detour is necessary just to select them. Exact callback aliases are at the same VA only; no other queued tail alias was proved.
- Job67 is a separate queue edge (`011F9F10`) absent from baseline `JOB_TABLE`; its producer and consumer owner must be registered before claiming deferred/visibility closure. Parent may coordinate its owner with visibility/job workers; no skip-only success is acceptance.
- Existing shared hooks: `RenderJobWorkerCallJobBody=08BD23B0` (15-byte complete window), `RenderJobWorkerContextPrologue+18=08BD1FE9`, tail `08BD23BF`, plus restart/drain windows. Parent must retain the central no-context prologue/tail contract; never resume mixed renderer pre/post around the new job.
- Existing mount aliases `CaptureLiveMountedFxdbLogicalSize=0854807D` and `HandOffLiveMountedFxdbReadResult=085480CB` must resolve to original-byte checked windows on the selected eboot. The latter installer's16-byte window ends on a prefix byte; do not independently replay it as complete instructions or add a new hook there. Reuse its existing owner/callback.
- Profile globals need named version-resolved symbols: `g_RetailTechniqueGroupCount=0E3F2080`, `g_RetailTechniqueGroupRows=0E3F2090`; phase table requires new named `WorldPhaseRecordTable=0D4B61A8`; render-bank input is **existing** `RetailUpdateThreadBufferIndex+4=0E6B6FEC`, not base+0. Queue cell is `RenderJobQueue=0E6B70A0`.
- An ELF hash mismatch, missing symbol, mismatched hook bytes or unproved alias must not be repaired by carrying these1.0 numeric VAs into another eboot. Use the existing version-aware symbol resolver, check original bytes at resolved addresses, and respect installed-prologue ordering. Parent owns `retail-1.0-symbols.tsv` and installer lists; this task edited neither.

## Research frontier / release gate

The API cannot provide a truthful production TitleProducerBorrow or the complete type30 two-resource binding pair yet. A mount-wide snapshot is not the selected design: `profile-closure.md` supplies the exact shared-registrar/per-effect event protocol and missing bootstrap, which require production wiring. `type30-closure.md` closes the reflected source writer and primary structured-buffer owner; `scheduler-closure.md` closes graph dependency/counting edges without inventing a universal render exclusion. Continued prerequisites are routed explicitly in `continuation-handoff.md`. Their exact missing writer/publication joins and evidence are enumerated in constructor-joins.md. The machine receipt says `full_consumer_contract_closed=false`. This is not a documentation-only success being used to release downstream implementations; task t_b41a619e remains incomplete until those source facts are closed or the parent explicitly routes continued targeted analysis. No gameplay, nonempty title submission or downstream owner installation is claimed.
