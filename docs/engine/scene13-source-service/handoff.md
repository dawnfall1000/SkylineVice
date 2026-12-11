# Scene13 reveal source service — t_473028bf

## Delivery and scope

Baseline contains coherent `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`, checkpoint
`7e19b9fd407f8db28ba97acb4c6ac3ffa75d558a`, and source closure
`c65dd5cd92f087e4e3fa3f607290d3c33eaf0831`. This implements the diagnosed existing
scene registry/retirement seam only. It does not implement the shadow transform,
image-content producer or consumer integration. No duplicate image, resource
registry, guest record, loader, context, heap index or constant upload was added.

## Exact public API

Module: `sv_frame::startup_scene_registry`.

```rust
pub fn acquire_scene13_source(output_generation: NonZeroU64)
    -> anyhow::Result<Scene13SourceLease>;
pub fn validate_scene13_source(source: &Scene13SourceLease,
    expected: Scene13SourceIdentity) -> anyhow::Result<()>;

impl Scene13SourceLease {
    pub fn identity(&self) -> Scene13SourceIdentity;
    pub fn primary(&self) -> &Scene13SourceView;
    pub fn storage(&self) -> &Scene13SourceView;
    pub fn lease(&self) -> Arc<SceneTargetBatch>;
}
```

`Scene13SourceIdentity` is Copy/Eq with public fields:
`owner_index: usize` (13), `output_generation: NonZeroU64`,
`resource_publication: NonZeroU64`, `source_selection_publication: NonZeroU64`,
`primary_token: usize`, `storage_token: usize`.

`Scene13SourceView` exposes actual `image: vk::Image`, `view: vk::ImageView`,
`format: vk::Format`, `extent: vk::Extent2D`, `range: vk::ImageSubresourceRange`,
`samples: vk::SampleCountFlags`, `effective_usage/backing_usage: vk::ImageUsageFlags`,
`backing_identity: NonZeroU64`. The primary is R32_SFLOAT, COLOR, mip0 count1,
layer0 count1, TYPE_1, effective SAMPLED. Storage is the distinct STORAGE view of
that same image and range. Both share the resource-publication backing identity.
The realized recipe is checked against owner13's actual producer fields;
`AttachmentBinding` lacks usage, so effective usage comes from this exact checked
`SceneTarget::describe/create` recipe, not an invented backing-usage inheritance.

Every coherent acquisition gets a fresh selection ID; capture it **once** in the
consuming native frame snapshot, and retain that same lease/identity for all18
reveal stages. A second acquisition is a different selection even for unchanged
allocation. Allocation/publication ID is minted on creation, independent of raw
addresses and output generation. Both counters are nonzero and refuse exhaustion,
never wrap. `validate_scene13_source` compares the expected consuming snapshot
against the captured selection AND the current owner publication/Arc under the
registry lock; mismatched owner/output/selection/resource/cells are rejected.
There is no second lookup to obtain a lease for an independently acquired view.

`PublishedSceneTarget::new(output_generation: u64, inputs: ([u8;14],u32,[u32;4],u32),
publication: [usize;3], target: Arc<SceneTargetBatch>) -> Result<Self>` stamps the
immutable allocation/publication identity. The two existing struct construction
sites now use this constructor. The normal creator still refuses replacing a live
publication; after logical retirement, its null-cell creation path allocates a
new batch/publication instead of mutating the old allocation.

## Parent call order / remaining real responsibilities

1. Obtain actual output generation from the native parent frame/output snapshot.
2. Acquire scene13 once; save `identity()` with that frame snapshot. Construct the
   existing host `Access` from `primary()` facts and `lease()` (same owner Arc).
   Use `storage()` for the real CS280 producer's companion when selected.
3. Obtain **separate actual content generation and completion dependency** from
   CS280/retained-produced-generation recorder and the existing image tracker.
   Source selection is not content initialization, a label, a CPU return, an
   original CB-refresh receipt, or permission to clear the image. No readiness
   field is minted by this service.
4. Validate against that saved selection before preparing new work. Retain the
   source and all prepared resource leases before encoding and through actual
   shared FrameCommands submission completion/abort handling. Both views use one
   image history, with writer→sampled-reader and later reader→writer ordering;
   a lifetime lease does not establish those dependencies.
5. After logical withdrawal, new acquisition/validation rejects the old owner.
   Previously encoded/submitted recordings keep their Arc until actual completion.
   Normal startup/device quiescence excludes concurrent title cell publication;
   the device must outlive every recording's resource lease. This service does not
   introduce a reset or bypass device quiescence.

## Exact installed retirement seam

Existing installer `installers/rt/attach_ps5_scene_retire.py`, existing export
`skylinevice_retire_startup_scene_group`, existing CUTS/_SPAN_DIGESTS only. No
new top-level installer lists/exports. Site uses existing `SceneRetireCutsSite12`
(ELF064E7137); rejoin is existing `SceneRetireCutsAnchor3` (064E71B1).

Independent original-ELF disassembly confirmed:

- Whole checked span `[064E7137,064E71B1)` is122 bytes, ELF file offset064EB137.
- SHA256 `86191e9d036553310c798895df3c30acd5f0c9dfa34220e621ebaefec57f4ce5`.
- Overwrite exactly one7-byte instruction `488b1df232a305` (`mov rbx,[BF1A430]`).
  The carrier16-byte fingerprint splits the following11-byte store and is NOT
  the overwrite width. Cold replay resumes at713E, preserving that whole store.
- Native success validates exact source alias/root cells, then under SCENE_TARGETS
  lock clears previous-depth BF1A428, writable BF1A430, primary C042D08, in that
  order; logically takes only owner13. It has NO outstanding-lease refusal.
  The old registry owner is dropped after releasing the registry lock.
- Previous depth cut70D1 still rejoins7137. Native success sets EBX=0 flag-free
  and joins71B1. The preceding depth clear happens in the service before its pair,
  not as an `_emit` neighbor store after the API call. Cold stock path is unchanged.
- Complete span hashes are checked before any patch, not only the first instruction.

## Verification actually performed

All commands used private `CARGO_TARGET_DIR=<this worktree>/target/private-check`:

- `cargo check -p sv-frame --lib --tests`: exit0.
- `cargo check -p skylinevice-arena-host --lib --tests`: exit0, repeated after final
  functional changes. Pre-existing warnings remain.
- `cargo test -p sv-frame --lib --no-run`: exit0; linked real Windows test executable
  `target/private-check/debug/deps/sv_frame-21b6c94ac6dddc30.exe`. LNK4098 warning
  about MSVCRTD/defaultlib conflict remains. Executable was NOT run.
- Direct read-only original ELF disassembly/hash audit: matched122-byte span,
  seven-byte overwrite,11-byte next store and exact71B1 end.
- `git diff --check`: exit0.
- Independent read-only Reviewer-Claude review: no blocking bug; independently
  checked original bytes, branch/rejoin safety, same Arc/usage and fixtures.
  Its only in-scope wording nit (retire cell-order comment) was corrected.

**No test execution, GPU, window, title, boot, main-tree or wk-r57 changes.**

## Authored parent-run regressions (not executed here)

GPU-free Rust fixtures, each exact name is below. Parent supplies its normal
`SKYLINEVICE_RUNTIME_SYMBOLS` resolved-symbol environment and private build target.
Run each filter with `--exact` and verify one test ran:

```text
cargo test -p sv-frame --lib startup_scene_registry::source13_tests::scene13_rejects_stale_owner_output_selection_and_same_address_replacement -- --exact --nocapture --test-threads=1
cargo test -p sv-frame --lib startup_scene_registry::source13_tests::scene13_primary_is_sampled_not_storage_and_ranges_are_exact -- --exact --nocapture --test-threads=1
cargo test -p sv-frame --lib startup_scene_registry::source13_tests::scene13_publication_ids_are_nonzero_and_never_address_derived -- --exact --nocapture --test-threads=1
cargo test -p sv-frame --lib startup_scene_retire::tests::scene13_logical_unpublish_keeps_recording_lease_and_unrelated_owners -- --exact --nocapture --test-threads=1
```

The pure fixtures compare synthetic handles only (never passed to Vulkan), test
identity/address-reuse and precise role/range negatives, and exercise the SAME
production logical-unpublication primitive/clear order with a unit Arc lifetime
model and unrelated registry entries. That model does not claim GPU completion.

GPU-free Python installer fixture (requires capstone and original pinned ELF):

```powershell
$env:SKYLINEVICE_ORIGINAL_ELF='D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
python tools/title-startup/tests/rt/test_ps5_scene13_retire.py -v
```

It checks complete122-byte span/instruction boundary/preceding-depth store,
rejects a mutation at every byte before any patch, and disassembles actual emitted
cold replay/native rejoin/reject routes. It never loads a DLL or executes x64.

Existing opt-in real-device lifetime fixture **extended**, parent only:

```text
cargo test -p sv-frame --lib startup_scene_retire::tests::scene_retire_rtx_5080 -- --exact --nocapture --test-threads=1
```

The added scene13 section creates real owner images, acquires the public API,
checks view role separation, rejects mismatches without clearing the depth cell,
retires while source/recording leases remain, rejects old acquisition, recreates
with a fresh publication and different live image, and uses Weak to prove old
allocation lifetime. It does not submit content work or claim a content receipt.

## Vulkan reference

Official `KhronosGroup/Vulkan-Docs/main/chapters/resources.adoc` consulted directly
(rendered docs fetch returned403; direct official source succeeded), SHA256
`1421fa304781658a8d9ce8df39ebb4c36639202e02b49cd553bbedec4f197c09`.
VkImageViewUsageCreateInfo overrides inherited usage; destroy-view VUID01026 and
destroy-image VUID01000 require submitted users to complete before destruction.
These are API requirements, not a validation-layer result. Relevant normalized
summaries are cached in `.Vulkan-Encyclopedia/docs/docs.vulkan.org/refpages/`.
