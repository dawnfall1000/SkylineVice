# Batch 2 — compute image preparation (High 5)

Task `t_5095f189`, based on `integ/r267` at `f9ee39fc`.
Diagnosis: `review-batch1.md`, High 5. No contradiction with the cited finding.
This repairs existing compute consumers; it introduces no ELF cut, export, or new engine name.

## Implementation

- `startup_reader_draws::prepare_compute_images` builds a view-range plan instead of classifying all views of a VkImage as storage. Mip/layer boundary partitions get the union of their real sampled/storage accesses.
- `ComputeSampledGeneral` represents a sampled descriptor whose layout must be GENERAL. Both descriptor writers map it to GENERAL without losing SHADER_SAMPLED_READ. GENERAL propagates through overlapping view components because a descriptor has one imageLayout for its whole view; disjoint views of the same image keep independent layouts.
- `startup_reader_chokes::use_compute_image` prepares only the selected mip/layer region, clears only uninitialized sampled-aspect runs, then records synchronization2 barriers with the actual access union. A first storage use on another mip never counts as initialization of a sampled source. Owner-requested attachment creation clears are preserved.
- `startup_reader_image_access::ImageTracker` wraps the existing shared SubresourceTracker. It retains coupled depth/stencil layout state but tracks defined contents per aspect, so clearing depth does not initialize stencil. Whole-image adoption, retirement and ranged declaration operations still use the same registry/lifetime key.
- `NativeBinding::Image::dimensions` carries full backing mip/layer counts separately from the view range. Binding constructors propagate the actual owner geometry (texfamily, C26, placed volumes, mounted TXD, keyed/deferred targets, or fixed single-level native resources). Existing fixture constructors carry their allocation geometry. This mechanical propagation accounts for the wider file list; inferring backing dimensions from a view endpoint would be incorrect.
- Queued first-initialization metadata is snapshotted without draining the whole image and retained by the image tracker. Partial initialization therefore preserves the creation clear/format for later untouched mips even after the queue drops its already-partly-written image. Overlap regions select a sampled source for initialization metadata even when the storage descriptor was listed first.
- Direct ComputeSampled/ComputeStorage uses of `use_image` also use the ranged path. REMAINING counts are resolved from backing dimensions. Graphics/copy attachment policy outside those compute uses is unchanged.

## Vulkan reference check

Consulted official KhronosGroup/Vulkan-Docs source chapters `synchronization.adoc`, `descriptorsets.adoc`, `clears.adoc` and `commonvalidity/image_layout_transition_common.adoc`; cached locally under `.Vulkan-Encyclopedia/docs/github.com/KhronosGroup/Vulkan-Docs/` (ignored).

- VkImageMemoryBarrier2 access scopes are limited by the specified subresourceRange and access masks.
- VkDescriptorImageInfo.imageLayout applies to subresources accessible through the view; GENERAL does not change descriptor access type.
- VUID-VkImageMemoryBarrier2-image-03320 requires both depth and stencil in a layout transition without separateDepthStencilLayouts. Clear ranges/defined coverage still use the actual requested aspect.
- Clear commands require TRANSFER_DST and valid mip/layer bounds.

This change does not establish safety of intra-dispatch sampled/storage data races; shader ordering remains the algorithm's contract.

## Verification

Allowed worker checks completed:

```
CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target cargo check --release -p sv-prim --tests
CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target cargo check --release -p skylinevice-arena-host --tests
CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target cargo check --release -p sv-prim -p skylinevice-arena-host --tests
```

All returned exit 0. Final combined check finished in 48.17 s; warnings remain in the surrounding tree. `git diff --check` passed.

Ten GPU-free Rust regressions are authored and type-checked across `startup_reader_image_access.rs` and `startup_reader_first_init.rs`: disjoint sampled/storage mips; overlap/access union; first sampled read sharing an image with a write; disjoint layers/aspects; transitive view overlap; storage-first descriptor ordering; partial first-clear coverage; whole-image transition after ranged use; REMAINING/bounds resolution; and queued creation-metadata lookup without a whole-image drain (`startup_reader_first_init.rs`).

**Director gate (not executed by this worker):**

```
cargo test --release -p sv-prim compute_images_ -- --test-threads=1
```

Expect ten matching tests. Follow with the batch's Vulkan synchronization-validation/dispatch integration gate. No cargo test, GPU/window fixture, or title boot was run by this worker. No installer changed, so no staged PE audit was needed.

## Integration hotspot

`crates/skylinevice-arena-host/src/vkcore/startup_compute_items.rs`: one descriptor-layout match arm admits ComputeSampledGeneral. Preserve this arm when merging compute-item recording changes from sibling tasks.
