# Coherent world resource owner implementation handoff

Task `t_f5999ba5` → integration prerequisite `t_b41a619e`.

## Revision and scope

Base is exact coherent runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. Only source-contract commits `67590045ffc3d4b7154565bfc7d1166550142455` and `ecda5f54487479ff33ba51c188281cc2fa7e8438` were cherry-picked (local equivalents `acdcf74d`, `9947c683`). Neither context-import parent `e9b5436a` nor legacy `ed3e0a2b` was imported. Runtime changes are in the existing misc and texfamily owners, their private refresh/CPU-lock/regression support, and the existing host initial uploader. No new resource catalogue, loader, installer, composition, world-proxy, world-visibility, world-state, title hook, main-tree or canonical-IDB edits.

These are owner services and an upload callback, **not installed world capture or recorded work**. CPU borrow issuance, selected/null protocol, recorder binding, submission ordering and GPU retirement remain explicit integration work. The existing downstream task graph retains those gates.

## Structured buffer service

```rust
startup_prim_misc::acquire_structured_read(
    image: usize,
    auxiliary: usize,
    expected_root: usize,
    initialized_bytes: u64,
    sinks: StructuredReadSinks, // Primary | PrimaryAndSecondary
) -> anyhow::Result<OwnedStructuredRead>
```

This fifth argument is mandatory; the earlier progress comment showing four arguments is superseded. The actual native job/recording producer supplies the secondary-recording selection. No console TLS access or mirror exists in this API.

One `with_owner` closure checks the auxiliary → expected root relationship, Structured layout, stride80, offset0, nonempty whole-record range, root size and actually written initialized prefix. Count-store and rotating-prefix roots are not immutable seeded sources and are rejected by this read API. The result captures the exact `Arc<OwnedBuffer>`, root allocation generation, alias publication generation, separate content revision, byte range and supplied sink requirements. Fields are private; public accessors are `buffer`, `root_generation`, `alias_generation`, `content_revision`, `offset`, `bytes`, `stride`, `sinks`.

This is not `retain(aux)`: it does not increment a counter, and dropping it never looks an auxiliary address up again. Removing the alias/root lookup can proceed while an old allocation lease survives. Global generation allocation survives last-alias OWNER reset. Existing re-created aliases with a surviving plain root use copy-on-publication when its allocation is shared, instead of silently publishing stale bytes or overwriting an earlier lease. Persistent-mapped/count-store/rotating roots retain their existing mapping policy and do not swap a buffer behind an unchanged host pointer. Live texel views and legacy counter-only alias leases cannot be moved to another allocation by this path. Private backing-refresh writes update initialized-prefix/content revision; a backing-refresh allocation replacement also changes allocation generation.

The Arc is an allocation lease, not a memory barrier or proof that arbitrary GPU writers cannot touch it. The original closed world parameter producers seed their immutable record arrays; do not invoke generic guest refresh on every draw. Existing copy/destination consumers still require their actual producer/recording ordering.

## Sampled image service and queued content

```rust
startup_prim_texfamily::acquire_sampled_read(
    image: usize, record: usize, expected_backing: usize,
) -> anyhow::Result<OwnedSampledRead>
```

One bank closure resolves ordinary native record, expected backing, Sampled role, same exact image Arc, backing generation, record's backing-generation tag, a distinct view-publication generation, format, valid subresource range and generation-matched initial-content receipt. It never uses `streamed_binding`, a placeholder, a bare token, or an independent second backing lookup. Missing record/backing/receipt and mismatched generations are errors, never successful null/default resources.

Public accessors: `image` → `&Arc<NativeImage>`, `backing_generation`, `view_generation`, `view`, `format`, `range`, `view_type`, `content`. `InitialContent` has private fields and exposes only `backing_generation` and `upload_dependency` → existing opaque `sv_vkcore::vk_upload_ring::UploadPoint`.

A receipt means **queued**, not completed. It is returned only by the actual registered tracked uploader and is atomically joined to backing publication; legacy fixture callbacks returning `Result<()>`, a layout cell or a nonzero generation cannot create one. New view publications have distinct identities even over an unchanged backing. Retirement, re-description, streamed replacement/invalidation and a staged CPU-lock writer withdraw initial receipts. A declined CPU lock does not invalidate one. Later mutable CPU-lock uploads do not regain *initial immutable* world-read admission; no mutable-content completion was invented. The closed curve producer uses immutable initial data. Any future mutable source requires its own revision/ordering protocol, not reusing the initial receipt.

Fresh and rebuild producers pass their actual new backing generation to `mint_for`; descriptor-heap `SlotOwner.generation` preserves that argument and `Record::new` stores it. The sampled acquire equality is therefore supported by both real producer paths, not only the isolated test registry.

## Initialized-prefix rule

`seed_contract` treats nonborrowed cfg+8 as conservative source capacity, not bytes to copy. Capacity ≥ descriptor-tight chain supplies exactly the chain. The existing exact-mip0 exception remains limited to one layer/a volume or a single-mip description; partial chains and packed mip0 arrays with incompatible layer-major offsets remain rejected. Borrowed storage, tail/layout/shape/depth/block restrictions, short spans and address/size overflow checks remain. Excess source tail is never read, including the later CPU seed retention.

The 128×1 kind0 curve descriptions therefore accept fmt36/R16 (capacity100, footprint100), fmt22/RG16 (400 →200), fmt0A/RGBA16 (1000 →400), all byte counts hexadecimal. The uploader still requires the normalized tight length and preserves layer-major source offsets when splitting levels; it now checks split arithmetic overflow.

## Exact parent wiring hunk

At base `crates/skylinevice-arena-host/src/abi/startup_arena_composition.rs:90`, add the tracked callback beside the legacy registration:

```diff
     startup_prim_texfamily::register_initial_upload(texfamily_initial_upload::upload);
+    startup_prim_texfamily::register_tracked_initial_upload(texfamily_initial_upload::upload_tracked);
     startup_prim_texfamily::register_cpu_lock_upload(texfamily_initial_upload::upload_cpu_locked);
```

The worker deliberately did **not** apply this reserved shared-file change. Tracked registration takes precedence, so the legacy adapter can remain for independent fixtures. `submit_levels` returns the exact successful `q.submit` point after the existing layout publication. Existing staging leases and target Arc stay in the queue's real submission; rejected batches keep their leases. Barrier, access scopes, layout choices and completion rules are unchanged. No vk_upload_ring source modification was needed.

### Admission/recording obligations (not supplied by this patch)

1. Under the real world CPU borrow, copy key/origin, semantic and selected root/aux facts and acquire both required resources. No raw guest pointer may be deferred. Release that borrow before any queue work/wait.
2. Do not equate any acquire success with submitted draw work. The real recording owner must consume the image's opaque upload dependency and prove actual uploader queue ordering and any queue-family/secondary transfer before shader admission. `UploadQueue::is_complete(point)` is scoped to the issuing queue and its last `collect`; it is not an implicit cross-queue wait. No semaphore/value pair may be fabricated from a numeric generation. Until this integration exists, reject world admission rather than claiming readiness.
3. Carry the returned buffer `sinks()` through preparation. Bind/clear the same selected buffer semantic in primary and, when selected by the native producer, secondary recording. Clone the exact lease into each actual completion owner. Secondary sink existence/predicate is source-proved; its historical ACB name is only an inference. The image is primary-only.
4. Check selected effect stage/resource kind and the exact 1D curve format/extent/range. A semantic ID alone is not shader-read admission. Use existing raster/access services, not another resource map.
5. All required acquisitions finish before changing any binding state. If image acquisition fails after buffer acquisition, drop the unrecorded buffer lease and leave no partial binds. Abort after an accepted recording prefix must retain that prefix's real leases.
6. CPU map/root removal and native allocation lifetime are separate. Drain actual recording leases before native device destruction; an ash Device handle clone is not a device-lifetime owner.

## Authored regressions and verification

Seven new Rust tests are authored. They are **compiled, not executed** by this worker:

- CPU: two curve-prefix/chain tests, including all three original multichannel capacities, short/borrowed/address-overflow/partial-chain refusal.
- Host CPU: two source-order/split tests, including array layer-major offsets, mip0-only zero remainder and overflow/oversized request refusal.
- Explicitly ignored offscreen GPU: coherent structured read/expectedroot mismatch, logical retirement, same-address and OWNER-reset generations, old Arc/bytes survival, failed-second-resource rollback; surviving-alias COW and persistent-mapping policy; actual queued image-upload receipt, missing/stale receipt, expected backing, view re-publication, backing replacement and exact old-Arc survival. The image test uses a real UploadQueue-issued point, not a test-only point constructor. It requires the validation layer and checks messages after its private device teardown. These allocation/receipt tests are not a production draw/RAW/WAR/submission-order or whole-chain validation fixture.

`consumer-selection-regressions.json` additionally supplies twelve concrete selected-state/sink vectors for the reserved consumer implementation: active-null Hit versus DefaultMiss, disabled/not-requested, legal key0/full-width collisions, first matching zero override, pair rollback, both enabled buffer sinks and primary-only image. Those vectors are not connected to a production consumer API yet; parent must wire them into its actual capture/bind regression, not claim this worker tested title selection.

Executed in this worktree only, native private target `D:/SkylineVice/.worktrees/t_f5999ba5/target`:

```text
CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_f5999ba5/target cargo check -q -j1 -p sv-prim --lib --tests --features fixture-support
CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_f5999ba5/target cargo check -q -j1 -p skylinevice-arena-host --lib --tests
CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_f5999ba5/target cargo build -q -j1 -p sv-prim --lib
```

These checks/build returned exit0 (existing baseline warnings remain). An initial parallel fresh SDL CMake build hit `generate.stamp` restoration failure; retrying the private cache with `CMAKE_BUILD_PARALLEL_LEVEL=1` and `-j1` completed. No shared wk-r57, Rust test execution, GPU fixture, window, audio or title boot was used. Cached official Vulkan synchronization text was consulted for the timeline-feature requirement; production synchronization semantics were not changed.

Integration owner commands, **not run by this worker** (set the integration-approved target/cache and assert the exact filtered counts):

```text
cargo test -p sv-prim --lib startup_prim_texfamily::seed_contract_tests:: -- --nocapture
cargo test -p skylinevice-arena-host --lib world_seed_order_tests:: -- --nocapture
cargo test -p sv-prim --lib world_structured_read_ -- --ignored --nocapture --test-threads=1
cargo test -p sv-prim --lib --features fixture-support world_sampled_read_receipt_coherence_and_generation_reuse -- --ignored --nocapture --test-threads=1
```

Two independent Reviewer-Claude passes reviewed production diffs. Corrections applied: global owner-reset-safe generations, COW rather than new retained-root STOP, separate allocation/content identities in refresh paths, mapped-root no-swap policy, staged-only invalidation and streamed receipt withdrawal. The final mapped-root correction and additional fixture cleanup were compiled after review, not independently re-reviewed. No unconditional approval or full integration verification is claimed.
