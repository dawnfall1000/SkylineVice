# Gameplay GPU resources: implementation handoff

Task `t_d86dc2a5`, 2026-12-10. Baseline **f9b7c12d** (resource resolver on the later renderer branch), not docs-only main `461e7a9d`. Apply this task's commits on that baseline or reconcile only the named resource files into integration. Inheriting the baseline does **not** approve its stock-renderer/context-mirror execution path. Discovery's native boundary decision and B0–B8 gates still apply.

## Ownership: extend the existing layer, do not add another loader

| Operation | Existing owner used by this change |
|---|---|
| Archive/path identity, title allocation and placement | Stock title archive/CPU producers; native `sv-stream-bridge::ampr_provider` window and IOCP below the title's lanes. Kyty handles path/package resolution, not GPU/unified-memory ownership. |
| Buffer allocation, native VB/IB lookup | Shared `sv-vkcore` allocator and registered `startup_prim_rawview::resolve_root` owners. Root address is an engine root, not its auxiliary view or filename. |
| Placed TXD upload and decoding | `startup_txd_ingress`, `startup_txd_views`, existing TXD surface planner/CPU detiler and upload owners. Compressed BC blocks stay compressed; format interpretation/components use the existing shared mappings. |
| Streamed texture publication | Engine `0133FEE0` producer → `startup_streamed_texture::on_view` → texfamily registry → existing renderer upload queue. Source CPU pages are copied before the producer returns. |
| Upload staging and queue | Existing `UploadArena` leases/`UploadQueue`, through host `startup_streamed_texture_upload` and `with_eager_texture_upload`. No new queue, scene loader, draw-time archive read or static geometry rebuild. |
| Memory, access and completion | Shared `vk_memory`, reader access tracking, `FrameCommands`, lane completion ledger and `NativeImage` Arc ownership. |

Source identifiers remain `(executable namespace, engine root/backing/view-record address)`; an address is not a permanent generation identity. Native `NativeBacking.generation` distinguishes allocations, and returned leases bind handles/ranges to their actual native owner. Archive codecs remain with existing title/native streaming producers; this patch does not claim a new archive codec or decipher an unknown asset format.

## Changes in this patch

1. **Coherent texture lookup.** `streamed_binding` captures view metadata, backing Arc and residency state in one registry read. Its view/range and returned `Arc<NativeImage>` come from that snapshot. It never resolves a second generation just to obtain a lease. Acquisition can linearize before a concurrent retirement: that old snapshot remains valid, while subsequent acquisitions see withdrawal/republication.
2. **Bounded suffix views.** Each immutable `NativeImage` memoizes streamed sampled views by `first_mip`; all use its fixed format/shape/layer range and end at `image.mips`. Concurrent requests for the same suffix serialize creation. At most `image.mips` suffix views exist for an image. Ordinary `make_view` remains unchanged, including its fresh-view allocation-failure cleanup. Views die before their owning image, after its final lease.
3. **Content withdrawal.** `invalidate_streamed_content` removes residency and native backing atomically, withdraws ordinary record aliases to that backing through the existing detach path, and preserves the embedded streamed-view fallback registration. It notifies the existing retirement observer and drops the native backing after unlocking. Already-acquired leases survive; new lookups cannot acquire an ordinary alias to withdrawn content. Separate ordinary aliases need the engine/native view producer to describe them again after replacement; they are not silently rebound to guessed ranges.
4. **Copy-on-publication.** Zero-byte releases, unsupported layout/format cases and failed uploads withdraw prior content. Every served `0133FEE0` content publication also starts a fresh native generation and uploads current resident bytes. Shape, source pointer and native allocation generation alone cannot prove that source bytes are unchanged. This conservative policy avoids returning stale texels on a nonzero same-address replacement and avoids overwriting an image still used by a recorded draw. It is at a content producer, **not** at draw lookup. Performance optimization requires a proved source-content revision/overlap invariant, not another address cache.
5. **No empty image on an unverified layout.** Layout planning precedes device allocation. A missing layout is explicit unserved content, not a repeatedly allocated real image with no texels. Allocation/upload errors retain their real failure path and bounded observations.
6. **3D source spans.** `TxdLayout::source_mip_spans` uses the existing detiler's per-array-layer/per-depth-slab addressing, with checked bounds. The streamed reader copies every occupied slab, not just array layer zero, and checks source address arithmetic. Full-allocation, single-sample volumes at **D=0**, with an exact verified footprint/format/layout, can use existing 3D images and tight volume copies. The new method is exercised against all cases in the existing independent Kyty tiler oracle by an authored regression test.
7. **Fixed-size telemetry.** `startup_streamed_texture::upload_stats()` exposes cumulative saturating counts: calls, zero-byte content releases, layout/allocation/read/upload failures, accepted upload mips and bytes. Accepted upload counts are **not completion counts**. Unreadable-source log dedup uses format/tile identity rather than a continually growing set of source addresses. Existing entity-resolver missing/placeholder diagnostics remain bounded and unchanged.
8. **Lifetime snapshots.** `startup_prim_texfamily::streamed_registry_stats(image)` reports registered states/view records/native images/native allocation bytes/cached suffix views/placeholder images. It does not count retired images held by upload/frame leases. Pair it with `sv_vkcore::vk_memory::stats(device)` after completion collection; free pooled capacity is not a live-resource leak. Diagnostic snapshots are not an atomic transaction across all counters or all concurrent producers.

Producer updates and destruction still follow the title's valid CPU-object lifetime/serialization contract. This patch makes **consumer acquisition versus retirement** coherent; it does not introduce a concurrent-producer transaction protocol or authorize a destructor to race an active title method.

## Rendering worker interface

Use the existing public resolver facade once per preparation owner's diagnostic epoch:

```rust
use sv_prim::entity_assets::{EntityAssetResolver, log_diagnostic};
// image = executable/registry namespace; item fields and view_record come from title producers.
let vb = resolver.resolve_mesh_root(image, vertex_root, &mut log_diagnostic)?;
let ib = resolver.resolve_mesh_root(image, index_root, &mut log_diagnostic)?;
let sampled = resolver.resolve_texture(image, view_record, &mut log_diagnostic)?;
```

- Root result: `Result<Option<RootBacking>>`, containing **buffer/base/size/generation/lease together**. Apply checked offsets to that same range, not a re-resolved root or naked VkBuffer. VB/IB resolution alone does not decode a vertex declaration or meshlet selection.
- Texture result: `Result<Option<StreamedBinding>>`, containing **view/format/image Arc/subresource range/placeholder/placeholder_reason together**. Regular sampled texfamily views retain their existing facade path. Never acquire a view with `streamed_sampled_view` and independently call `resolve_backing` for its lease: the raw legacy triple carries no ownership. `streamed_binding_quiet` is crate-private; external consumers use the public facade or `streamed_binding`.
- A null optional reference returns `None`; unresolved non-null geometry is a named failure, not a fake cube. `placeholder=true` is a diagnostic fallback, **not B3 acceptance**. Do not emit another per-draw log for failures the facade already reports.
- Before recording handle use, call `commands.retain(frame, root.lease.clone())?` / `commands.retain(frame, sampled.image.clone())?` on the **existing active FrameCommands**. Retain independently in every consuming lane/recording. Stamp-based owners may use `startup_frame_completion::retain_until` with the actual consuming stamp instead. Retaining on one lane says nothing about another lane.
- Resolver `reset`/`cleanup` clears diagnostics only. It must not retire shared loader resources. Only the producer/destructor unpublishes them; GPU completion drops the final consumer/upload leases.

## Upload visibility and queue synchronization

The existing host uploader reserves owned ring staging, fills/flushes it, records per-mip image copies and transitions, then submits under the renderer queue lock. `UploadCopy::Image` retains its destination Arc through its own timeline point. Native image publication occurs only after that callback succeeds; CPU I/O completion alone is not upload visibility.

Fresh generations mean uploaded mips were never sampled or written in that image. Their old layout is `UNDEFINED`, transfer destination is written, then their actual sampled subresources transition to `SHADER_READ_ONLY_OPTIMAL` with transfer-write → shader-sampled-read visibility. Untouched mips stay undefined and are excluded from the sampled view. The whole-image reader layout is published only for a complete image; partial upload is explicitly published as partial through the existing upload observer. Do not issue a whole-image transition based on a partially initialized range.

This path uses the existing renderer queue, not a new transfer family. A future different-queue consumer needs a real semaphore dependency and, where required, queue-family ownership transfer; neither `Arc` nor a CPU-ready flag supplies that dependency. Buffer consumers declare their actual vertex/index/storage/indirect accesses through the existing access owner. B5 still requires integration-level synchronization validation, including attachment STORE→LOAD and compute/build consumers.

Authoritative semantics consulted from official `KhronosGroup/Vulkan-Docs` source `chapters/resources.adoc` and `chapters/synchronization.adoc`, cached locally in `.Vulkan-Encyclopedia/docs/github.com/`: image destruction VUID `vkDestroyImage-image-01000`, view destruction VUID `vkDestroyImageView-imageView-01026`, and per-subresource layout transitions/UNDEFINED discard rules. No zero-VUID execution is claimed here.

## Exact remaining format/layout limits

- **Streamed cube chains**, including 64 KiB-rounded records and partially resident face ordering, are still not proved. Existing placed/eager TXD cube support is a different contract.
- **Volumes with D>0** are refused before accepting even an exact footprint. An original `16×16×8`, five-level RGBA16F mode-9 layout and a reduced `8×8×4`, four-level layout can share a footprint but have different tail origins. Footprint equality is not allocation-base-level evidence. A new regression covers the collision.
- Format **0x0B** storage geometry is still unproved. Ambiguous reduced 2D footprints retain their named existing refusal. Missing source bytes may publish only a completely read contiguous mip tail, never zero-filled guessed texels.
- Root/view producers not yet registered by their actual native owners remain unresolved. This patch does not invent a filename/hash loader, geometry, material, camera, shader or scene schema.

If any of these occur in the actual SARC0001-first-view scene, B3 remains blocked until its producer contract is recovered/implemented. A checkerboard or a fixture does not discharge that gate.

## Verification and downstream execution

Executed by this implementation worker (GPU-free, private build output):

```bash
export CARGO_TARGET_DIR="$PWD/target"
export CARGO_BUILD_JOBS=1 CMAKE_BUILD_PARALLEL_LEVEL=1
cargo check --locked -p sv-prim --tests --features fixture-support
cargo check --locked -p sv-stream-bridge --test txd_tile_oracle
# Whole-host compilation and final diff gate are recorded in the handoff receipt.
```

**Tests are authored/compiled, not executed here**, per project worker policy. Integration/QA must execute on this exact revision, in its private cache:

```bash
cargo test --locked -p sv-stream-bridge --test txd_tile_oracle -- --test-threads=1
cargo test --locked -p sv-prim --lib startup_streamed_texture -- --test-threads=1
cargo test --locked -p sv-prim --lib --features fixture-support streamed_resource_tests -- --nocapture --test-threads=1
cargo test --locked -p sv-prim --lib --features fixture-support entity_assets -- --nocapture --test-threads=1
```

Use the installed SDK's `VK_ADD_LAYER_PATH` and require `VK_LAYER_KHRONOS_validation` to be active for GPU acceptance; a missing layer must not count as zero-VUID verification. New fixtures cover suffix oscillation, concurrent suffix creation, alias withdrawal, old/new identity reuse, replacement between snapshot and finalization with different ranges and Weak lifetime checks, and repeated native allocation publication/retirement. They create real images but **do not submit GPU work or load retail assets**. The oracle spans test uses existing independent tiler vectors, not title scene evidence.

The already-created `t_f72de62d` integration and its QA child own the normal-startup/selected-save scene witness, actual VB/IB/TXD upload/readback/consumer joins, per-lane GPU completion, repeated title load/unload, validation and memory soak. Preserve baseline revisions and boundary gates; capture the actual window. Discovery prepared SARC0001 but did not observe its scene, so this implementation cannot report that its visible assets are uploaded correctly. No rendered-world, real-scene soak, GPU-completion or stable-FPS result is asserted by this document.
