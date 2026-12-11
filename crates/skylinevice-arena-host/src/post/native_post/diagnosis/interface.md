# Native post-frame interface and parent deltas

Design decision for the two implementation cards: **one native frame state**, owned by temporal implementation `t_58f7ef37` in new `native_post/frame_contract.rs`; output implementation `t_82a5ac51` consumes it from `output_record.rs`/`blur_record.rs` without editing that shared module. Integration `t_5e1f6e10` owns chain/mod wiring after both land. This document fixes semantic fields and transaction rules; concrete resource types must wrap existing vkcore/root/REGULAR_TARGETS leases rather than introduce another registry. It is not a compiled Rust API or an installed recorder.

## State contract (all fields explicit, no global console-context mirror)

```text
PostFrame {
  frame: FrameKey(device_epoch, native_recording_generation, view_identity),
  gates: SelectedPostGates(title_field_values, source_read_sites),
  temporal: { title_mode, native_mode, capability_snapshot },
  camera: { title_camera_identity, scheduler_index, generation,
            leased_T_P_K_publications, depth_transform_inputs },
  resources: BorrowedFrameResources,
  state: mutable PostState,
  services: { mounted_effects, prepared_list_raster, native_raster,
              compute, target_access_tracker, frame_commands },
}
PostState {
  scene: PostTuple(A,B,C,D,E,F,G),
  staging: optional PostTuple(A,B,C,D,E,F,G),
  working: TargetRef,                    // BF0E1D0, never ordinary overlay
  selected_primary: TargetRef,           // stable saved RSP+100 identity
  selected_companion: optional TargetRef,// saved RSP+160
  selected_secondary: optional TargetRef,// E7BBB68, not primary companion
  hdr_context_target: optional TargetRef,// BF1A5B0 on its exact predicate
  temporal_state: TemporalFrameState,    // sibling's 176B/208B/56B contract
  exposure: ExposureFrameState,          // independent j and resident bank
  scratch_banks: leased level/mask/LUT/working resources,
  constants: semantic native CPU/ring publications,
  inherited_blur_bindings: exact semantic/view/generation/lease snapshot (ACE3726D),
  committed_events: ordered event/publication receipts,
}
TargetRef {
  engine_view_identity, backing_identity, publication_generation,
  leased_native_root, leased_typed_view,
  normalized_subresource_range, format, extent, effective_view_usage,
}
BufferRef {
  engine_root_identity, publication_generation, leased_native_buffer,
  byte_offset, byte_length, stride, initialized_ranges,
}
PostTuple {
  A: optional colour wrapper TargetRef, B: optional writable companion,
  C: optional sampled override, D/E/F: corresponding other triplet,
  G: optional source wrapper override,
}
StageSelection {
  current_mount_readiness_identity, effect_identity, technique_hash,
  selector_ordinal, relative_recipe, exact_selected_stage_identity,
  native_lowering_policy, resource_path_reflection, fixed_attachment_state,
}
ResourceAccess {
  exact_resource_generation, normalized_image_or_buffer_range,
  shader_stage, original_ResourcePath, native_descriptor_binding,
  role(read/write/query/attachment_load/attachment_store), initialized_requirement,
}
PostResult {
  final_world_target: TargetRef,
  written_coverage, ordered_event_receipt,
  escaped_tuple_and_effect_leases, submission_dependencies,
}
```

PostFrame can no longer be `Copy` or a metadata-only immutable two-field record. State must be mutated by ordered selected events under one recording owner (e.g. mutable frame argument); don't hide independently re-looked-up title pointers behind a Mutex while foreign producers mutate them. A clone shares leases but cannot fork independently mutable tuple/publication state. Event receipts name actual recorded command segments, not only a frame counter.

Acquire root/view/generation/range in one owner service snapshot. A title wrapper is not a native Vulkan view and a native opaque PassHandle is not a title pass layout. Validate native view usage separately from backing usage. Keep current mount readiness in stage selection/cache keys; a same-address reload must invalidate old joins. Lookup original hash/stage against current catalogue; the local 1.0 numeric stage ordinal is evidence, not the live mount selector.

## Selection/event protocol

1. Parent supplies actual selected view/gates, source camera/scene publications, output extents and actual regular-target leases. Numeric gate values are frame input, **not an unresolved static algorithm** and not a loading-state constant. Never force off an enabled feature.
2. Evaluate recovered CFG in code order, including out-of-line branch tails. `P(S)`, source overrides, private blur tuples and stable selected output are different events. The PO table's sequence partitions are not basic blocks. Optional no-work is valid only on the stock predicate; native missing data is not stock no-work.
3. For each selected draw/dispatch/copy, resolve exact mounted technique/recipe/stage and select a complete access set. Join `stage-contracts.tsv`/`semantic-routes.tsv` with `spirv-accesses.tsv`; do not bind every declared key, and do not infer accesses from a name alone. Constants have their own leased byte publications and upload visibility.
4. Check initialized coverage for every actual read, including attachment LOAD and lowerer-introduced preservation reads, on **backing+generation+overlapping range**, not merely unequal engine pointers. A partial write does not initialize untouched pixels. A read of M[first-1] in blur analysis requires an earlier selected writer in the same event graph or a valid external publication; allocation is not that writer.
5. Record through existing compute/raster services. Commit tuple/CPU-publication changes only when the corresponding operation was actually recorded; retain submitted prefixes across failures. Stage failure invalidates pending recipes/slots so a later successful draw cannot reuse failed state. Do not rewind constants/descriptors still leased by recorded prefixes.
6. Export a PostResult only after the actual final-normalization branch initializes its selected destination, or prove that the branch intentionally retains a previously initialized same-generation destination. Missing active temporal owner on the smaller-dimension arm is **not** a fabricated copy-success receipt.
7. Finish with the existing ordered UI/composition callback. Composition loads the selected world target and samples independently written UI on0113D213;0113D9D4 reverses v205's role. No post recorder redirects the world into AFAEDF8 to evade the missing world producer.

## Initialization and lifetime requirements

- Root creators and aliases are recovered, including blur banks03FCFED0:1004..1116, private wrapper pair1117..1152, BF0F208947..968, scene04236B30, working03868D10, ordinary overlay05307AC0. Creator success gives storage/identity, **not initialized colour pixels** unless it supplied actual data or a proven clear.
- Blur bank first five colour levels and their next-five aliases share backing by construction; mask roots/aliases are separate. Preserve creator extent halving, per-level mip/range and engine formats. In ordinary bank T roots BF0F220, companions BF0F250; mask BF0F280/BF0F2B0 (format36h). Second colour bank BF0F2E0/BF0F310; its mask half is deliberately zero on the post modes recovered here.
- Exposure BF03728+38/+40 are16B zero-initialized buffers, +48/+50 raw writable aliases; separate +58 structured buffer initializes four floats1.0. Its2x2 RGBA32F images+8/+10 initialize `[1,1,1,1,6500,0,6500,0]` twice each. These initial contents must come from the owner, not a lazy first-frame parity guess. See exposure-join.md and temporal sibling for lifecycle/CPU publication authority.
- Source sampling, storage aliases, ring constants, fixed configuration/effect readiness and geometry/list leases all last through the native command segment's real completion. CPU owner removal/rebuild withdraws publication immediately but does not free leased storage early. Parity, job return and retail labels are not native completion.
- Frame-to-frame reuse needs previous GPU writers **and readers** complete or a valid ordered dependency. Exposure complement1-j is read by temporal before late overwrite; even recipe15 with no feedback read requires WAR ordering after those readers. Track all common-SRT bindings too, not only the late dispatch.

## Synchronization requirements (interface, not a validated barrier implementation)

Keep one access graph on actual native ranges. Required dependency classes:
- upload/initial-fill write → sampled/storage/constant read;
- selected compute storage-write → later sampled/storage read;
- colour attachment write → later fragment/compute sampling;
- previous sampled/storage reads → reuse write (execution/WAR ordering);
- post colour write → composition destination LOAD plus blend read/write;
- UI attachment writes → composition sampled UI read;
- pyramid level analysis/mask writes → subsequent level/synthesis reads;
- native queue crossings require semaphore dependencies and ownership transfer when the resource's queue-sharing mode requires it.

Read the current official synchronization/render-pass/resource-lifetime specifications when selecting exact Vulkan stage/access/layout masks. No `UNDEFINED` transition may be used to discard contents required by LOAD or a preservation read. Dynamic rendering LOAD/STORE is not a dependency between scopes. Attachment feedback aliasing requires the actual supported feature/contract; pointer inequality does not establish nonaliasing. These are native implementation requirements, not PS5 access-code translation by number. Parent must use the existing tracker rather than a second post-only tracker.

## Exact parent/shared-installer deltas — publish only, not applied by this card

| Parent-owned target | Required delta / exact seam |
|---|---|
| `native_post/chain.rs`, table/entry/mod | Integrate both implementation modules with shared mutable frame state and actual selected event ordering. Preserve explicit missing output failures. Correct diagnostic text: ordinary compositor **loads/writes world** while **sampling UI**, not samples PO16/20/25/27's universal colour. These partitions also contain depth, LUT and feedback writes. Do not replace required writes with Skip. |
| Frame producer / native mainview boundary | Supply camera/real scene tuple, same-generation depth/motion/scene roots and prepared-list service. PO1606479FE0 uses actual phase-list entries/camera restore; no fixed invented shader. Source row/filter proof: README PO16 seam. |
| Lifecycle installer around0626AB70 | Exposure j XOR at0626AB94 is unconditional within that callback; TAA vslot17 call0626ABD4 only nonnullB3D2138 && B3D2140==0. Use the temporal sibling's typed lifecycle events, never submission-driven rotation. Preserve other game-visible producer changes without executing renderer-context bodies. |
| Resource init/rebuild/withdraw | Invoke native resource publications at stock producer boundaries; withdraw/rebuild the matching owner generation on the exact callback. BF03728 creator029936B0/destructor03865E40 is not01FED3A0. The temporal diagnostic owns reset/shutdown scheduling details. |
| Regular output/composition | **No replacement installer** at05307B86. Existing startup_output adoption intoREGULAR_TARGETS stays; startup_arena_regular_composition acquires that primary lease; startup_composition retains LOAD/STORE and blend ownership. Publish actual final destination+dependency and retain its lease. Do not add a target registry or compositor. |
| BF0BFB0 console-only transfer0384BF6F..C07B | Replace index publication with semantic selected-image/view lease available to actual consuming native stage; buffer is1×4B, not264B. No native descriptor-heap-index ABI. Getter08CF62E0 exports buffer-descriptor indexE76B398, **not** the image index in those4B; do not identify external script users from this getter alone. |
| Shader transformer (outside this card's write scope) | Selected Blur PS26/27/30/31 fail coherent Wave64 lowering, with exact opcode/site in receipt. Parent owns a diagnosed transformer patch or reuse of a later verified implementation. No feature disable, dummy stage or unproved lane-local replacement. Other inventory failures matter only if actually selected; all failures are enumerated. |

## Explicit readiness/failure surface

Return named `MissingPublication`, `GenerationChanged`, `UninitializedRead`, `SelectedShaderUnavailable`, `AliasedAttachmentReadUnsupported`, `ListLifetimeUnavailable`, or the existing output refusal with event/site/resource provenance. These refuse native incorrect work, not stock CPU state shapes. An optional stock branch that genuinely does nothing produces `NoWork(original_predicate)`, not a successful output write. `blocking-frontiers.tsv` enumerates outstanding proofs; parent integration cannot mark those branches executable merely because the structural diagnosis is published.

## Authored-regression requirements for implementers (not executed here)

- Raw0 prepass only; kernels0/6 valid bank, null/zero bank, separable1/3/4/5/7, depth-aware2/8, mask/entity4, raw vignette bytes; every exact P point and no-P draw; two late calls use scene not staging.
- Distinct scene/working/selected/UI resources; stable saved selected destination survives arbitrary direct+indirect mutations and sight G override. Equal identity branch is no self-copy; different identity same backing/range still detects aliasing.
- Render/output extent match/mismatch; mode1 resize gate vs mode6; HDR/transient/TLS equality gates; secondary and explicit v205 destination; no universal primary assumption.
- BF0BFB0 semantic publication without copied heap index;1×4B count/stride, independent buffer/image indices.
- Read/write coverage for CS935, exposureCS48/49 and mask pyramid; no all-zero image fallback. Complement1-j temporal WAR precedes overwrite; resize/reload withdraws generation without releasing in-flight leases.
- Failed selected shader/descriptor/pipeline/list prepare leaves no output receipt; later successful unrelated draw cannot reuse stale attempted state; completed prefix leases survive abort. Parent runs tests/GPU/title later, not these workers.
