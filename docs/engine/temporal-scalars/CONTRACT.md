# Native temporal scalar pair — t_e0ac3219

## Scope and authority

STOP checkpoint: this work is not merged or runtime accepted. Per the operator's December11 direction, task t_2c1ac814 must first merge integ/r267 into main, then this implementation must be rebased/replayed under the sole camera-family owner. No boot/frame PNG exists from this worker.

Original development base `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; imported ONLY scalar-buffer evidence from `b580751b46f1b2dfd934f91318c8d6031bf3d7c4` as `04b9c0f9`. Original ELF SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Numerical/gate authority is now `source-evidence/README.md`, especially lines26–68. Existing evidence was moved without regenerating payloads; its historical embedded paths/receipts refer to its original location, not a new verification run.

This change owns the native camera source and leased adapter, NOT the temporal recorder, compute admission, PostFrame, chain, installers or integration acceptance. None of those parent-owned files changed. No title/GPU/window/test execution. The parent must perform the integration below and execute the authored regressions. Successful private check/build does not establish normal resolve or T5.

## Producer behavior

* `CameraSnapshot` coherently captures C[0,718), including row inputs through714 and the separate P mode716. Original T/P numerical assembly is reused, unchanged.
* `Run::activate_camera` captures actual image, worker TLS identity, phase/view identity, selected CPU camera, separate u8 TLS[-144]/TLS[-3F8] and their **u16 sum**, callback-cell presence, requested activation and actual recording generation. Worker TLS identifies native services, not a fabricated guest renderer context.
* The source row update happens **before** attempted GPU publication, iff camera!=null && requested && callback_present, independently of P716 and recording availability. Exactly52 bytes are constructed with the proved sign-XOR/MUL/HADD/FMA recipe. No row tail is read or synthesized as game data. Missing callback/no update preserves the actual prior row; there is no initializer/zero fallback.
* Original CPU row storage is global: `ROW_SOURCES` holds the last source event per `(image,row)` across native service contexts. Source serials are globally monotonic and non-reused. CPU data only is shared. Each native owner uploads/cache-pins its own immutable ring slice, avoiding another ring's unflushed upload. A different worker's write invalidates an old pair's new-dispatch admission, but cannot overwrite its pinned contents.
* P is captured only AFTER an actual successful `CameraPublisher::publish_tp` publication, from the effective **primary/gfx class3 Bound::Transient** and the same coherent camera snapshot. Dedup preserves its prior source event, not the current camera's label. The full480 bytes remain at P base0; no offset rewrite of160/1A0.
* Ordinary T/P publication requires716==1. The alternate040A7040 producer is not implemented or called. Review found its possible same-semantic binding effect is not established by this ordinary numerical owner. Thus an active716!=1 event withdraws **future** P admission rather than treating an old ordinary slot as proof of that alternate route. Row source updates still occur. Existing acquired/accepted leases are untouched. A subsequent ordinary activation forces a real new P publication even if bytes match the old slot.
* Expected P-upload failure withdraws future P admission while preserving the CPU row event and all prior accepted leases. A temporal observer/mount failure is logged once and withdraws adapter lookup; it does not prevent unrelated native camera CPU/T/P/K work. Actual GPU-publication errors retain their existing error return.
* MainView resolves camera IDs from the current full-effect registry when available, not an old OnceLock/init registry. The pre-full initial resolver remains only for early startup. The independent entry-cut cache is not modified or used by MainView.

## Exact parent activation hook

Use the existing `ArenaBindTables.camera` of the selected native logical binding destination. BEFORE its next native activation, acquire the source-attested current mount/device identity and configure:

```rust
use crate::native_mainview::temporal_scalars::{MountedScalars, MountIdentity};
// SAFETY: all four fields are from the actual serialized mount/logical-device owners.
let mount = unsafe { MountedScalars::acquire_live(selected_effect, MountIdentity {
    mount_generation,
    readiness_publication,
    device_epoch,
    device: actual_device.handle(),
}) }?;
mount.validate_readiness(&actual_selected_readiness)?;
binds.camera.configure_temporal(mount.clone())?;
```

`selected_effect` is actual TAA2/TAA2U selection, not a reference catalogue ordinal. `acquire_live` acquires ONE current FullEffectCatalog Arc, its exact selected readiness, and both semantic registrations (class0/hash314B8C17 and class3/hash07487391); validation re-queries the current publication. Numeric mount generations/device epochs are supplied by the owning parent, as for its existing unsafe `TemporalMount::attest`, never fabricated in this module. Hold existing lifecycle serialization across acquire/configure/activation/dispatch. The ring must belong to that same logical-device epoch. Recycled device handles do not justify reusing an epoch.

The parent does NOT guess the worker TLS, phase pointer, camera or source recording. The native activation stamps those itself. Configuration resets P's byte filter only when a real new scoped publication is needed; it never relabels an old unscoped publication. Missing configuration remains MissingPublication at resolve.

## Consumer acquisition and lifetime hook

Obtain the actual logical row selector from the native selected activation/consumer gate, separately from scheduler/history/exposure indices. A pair's source events retain the original selectors; different selectors with the same sum address the same logical row, as stock does.

```rust
let scope = binds.camera.temporal.recording_scope(
    frame.frame.segment.recording, frame.frame.segment.ordinal,
)?;
let pair = binds.camera.temporal.acquire(
    &mount, scope, actual_row_selector, &binds.tables, &mut constants.ring,
)?;
mount.validate_readiness(&actual_selected_readiness)?;
// BEFORE any dispatch command, retain exact source and mount leases into its real segment.
pair.retain(&binds.camera.temporal, &mount, scope, &binds.tables, rec)?;
```

Acquisition checks mount/device/publication, selected source row, effective native P/source event, initialized lengths and descriptor bounds. The row/P source camera identities and serials are intentionally independent; do NOT enforce equality. Preserve both in parent receipts. `pair.validate(...)` rechecks the owner/global source event and the actual effective P binding immediately before dispatch. The acquired pair freezes the consumer segment ordinal; a pair from another segment refuses. A later source event can only invalidate NEW recording admission, not erase an accepted prefix.

This is an upload-producing acquisition. Call **`ArenaConstantRing::flush()` after acquisition and before submitting that command segment**. Retain all exact pair/descriptor/ring leases until actual GPU completion. Existing ring retirement remains with ArenaConstantRing/FrameCommands; this module neither submits, waits, aborts, retires nor rolls back any recording. Never retire an accepted prefix because an unsubmitted suffix failed. Host writes occupy a fresh descriptor-aligned, nonCoherentAtomSize-aligned slice with fully initialized padding. Submission ordering plus the existing coherent/noncoherent ring rules apply; a lease is not a barrier or a flush receipt.

The persistent `uploads` and P binding intentionally pin slice contents across recordings. FrameRing's `take_page` uses `Arc::get_mut` on the **page lease**, so retirement alone cannot recycle a live slice. Do not clear the row cache per frame or reupload arbitrary current-camera bytes. Source replacement/mount withdrawal drops only owner references; already acquired/recorded leases still pin their original pages. The CPU global row store holds no GPU slices.

## Explicit pair -> parent private BufferRef pair

Exported type is **`TemporalScalarPair`**, with exactly:

* `camera_row() -> &Arc<TransientConst>`; source `row_event()`; initialized game interval`0..52`; descriptor length64; complete allocation padding is explicitly zeroed but is NOT title data. The original shared class0/TableA288B slot is never rebound by this owner.
* `projection() -> &Arc<TransientConst>`; source `projection_event()`; initialized interval`0..480`; descriptor length480 with shader base0. Original reads`160..1E0` remain unchanged.
* `selector()`, `mount_identity()`, `scope()` retain the selection/domain/use identities.

Add **one private named pair** in parent-owned frame_contract/temporal_record, for example:

```rust
struct TemporalScalarBufferPair {
    camera_row: BufferRef,
    projection: BufferRef,
    source: TemporalScalarPair,
}
```

For each member `c`, `event` and exact descriptor length(64 or480):

* BufferRef native buffer=`c.slice.buffer`, offset=`c.slice.offset`, length=64/480, stride=0 (raw bytes). `NativeBinding::Buffer.shader_offset=0`, format=None. Do not shorten P to its consumed tail or add160 to its descriptor base.
* Native lifetime lease MUST be `c.clone()` coerced to Lease (or an owner containing the whole sealed pair), not a newly looked-up buffer/page. Parent retains the pair/mount and validates it as above.
* Engine identity for diagnostics is the actual producing CPU camera `event.activation.camera`; source identity is `(event.serial,event.activation.image,event.activation.selector.row())`, not a magic semantic ID, fake GPU address or offset-only discriminator.
* PublicationKey.device_epoch=`pair.mount_identity().device_epoch`; owner_instance=`event.serial`; generation=`c.generation`. Carry source event and slice generation independently. The selected camera/view/index need not equal the other member's independently retained last binder.
* Existing `BufferFacts::attest` at checkpoint89127f6b promises an **exact whole-buffer creation size**. FrameRing's public RingSlice exposes a guaranteed usable range, not its private page's whole VkBuffer creation size. **Do not falsely attest `offset+range` as that whole size.** In your owned compute.rs add a distinctly named ring-suballocation attestation constructor (or refine the fact contract to accept a proven usable bound): validate this exact leased RingSlice and use checked`offset+slice.range` as its guaranteed bound, usage=`VkRingMemory::USAGE`, allocation/publication generation=`slice.generation`. Existing compute consumers only need a proven descriptor bound. If retaining the exact-whole-buffer fact contract, obtain actual creation facts from the ring owner instead; never query an unrelated registry or fabricate a page size. This is a concrete parent-owned fact-adapter delta, not a missing numerical/source proof.
* Mint initialized/readiness facts for exactly the selected descriptor interval only after the actual ring host writes are flushed/ordered for this real recording. Row's52B data + explicit zero alignment pad authorize64B descriptor coverage; P's packer fully writes480B. Do not treat mount generation, registration, a lease or allocation capacity as content readiness.

In parent `TemporalStep::Resolve` requirements, match complete ResourcePath including user_sgpr==2: row `USER2+0`, P `USER2[290]`. Use selected final manifest/remap binding numbers. Do not send these through `sources.common`; USER0 common joins remain distinct. Require every actually selected scalar path and validate source pair plus readiness every record, including pipeline-cache hits. Keep existing before-dispatch refusal until the actual pair conversion is installed.

## Lifecycle

* Per-native-owner unpublication: `binds.camera.temporal.withdraw()`; stops new lookups, preserves all external leases.
* Title image reload/shutdown: `withdraw_image(actual_image)` removes that image's shared CPU rows, then withdraws this owner. Apply normal parent lifecycle withdrawal to every affected service. Other source pairs become inadmissible because their exact shared row was withdrawn, but retain their immutable GPU slices through completion.
* Mounted full publication/readiness replacement, numeric generation change or device epoch change requires a newly acquired/configured mount. Old pairs cannot authorize new work. No fixed source IDs are cached.

## Checks and review boundaries

Private absolute target only: `D:/SkylineVice/.worktrees/t_e0ac3219/target/check`. Final commands were `cargo check -j2 -p skylinevice-arena-host --lib --tests` and `cargo build -j2 -p skylinevice-arena-host --lib`, both exit0. Actual full logs remain at `target/temporal-scalars-check/check-postreview.log` and `target/temporal-scalars-check/build-postreview.log` in this preserved worktree. No separate receipt JSON/ZIP was produced after the STOP direction. Build/check are real; regressions are authored/typechecked, NOT executed. Parent command after integration: `cargo test -p skylinevice-arena-host --lib native_mainview::temporal_scalars::tests -- --nocapture` (parent verifies the filtered tests really ran; worker must not run them).

Official Vulkan documentation consulted for host synchronization/noncoherent atoms: KhronosGroup/Vulkan-Docs `chapters/memory.adoc` and `chapters/synchronization.adoc`, fetched from the official source repository after docs.vulkan.org returned403. Cached under workspace `.Vulkan-Encyclopedia/docs/github.com/KhronosGroup/Vulkan-Docs/chapters/`. The relevant memory atom/flush and submission-host-write sections substantiate alignment, explicit flush and no-overwrite requirements. No new Vulkan allocator, descriptor or submission implementation is introduced.
