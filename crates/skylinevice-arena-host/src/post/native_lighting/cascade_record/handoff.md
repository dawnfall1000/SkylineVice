# Shadow implementation handoff — t_4528b905

**HISTORICAL CHECKPOINT — superseded by [delivery.md](delivery.md).** Implementation is now complete for the supported paths; the prior CS124/reveal source/service blockers below are closed. Follow delivery.md for current hooks, admission, frame joins and verification. The text below preserves the earlier attempt only.
Baseline7cefa165 + prerequisite9a803cf3 + actual GPU owner52b93036; private branch wt/t_4528b905.
No main tree, legacy mirror, wk-r57, native_post, geometry, RT or installer edit.

## Implemented code

- `shadow_arguments.rs`: checked800-byte25x32 allocation, distinct list/counter/
  intermediate sizes, aliases/content generations, storage alignment,4-byte
  indirect offsets and12-byte slot reads.18 reveal slots never shrink25-slot
  initialization; untouched20-byte padding is not initialized by host code.
- `shadow_quads.rs`: context-free0298FF80/029905F0 arithmetic over actual selected
  scene rows and decoded game camera (TLS-20, not rendererTLS-28). Four numeric
  planes64bytes per quad, source append order and350 clamp, source sincos/radius
  policy, x86 rsqrt estimate/refinement and FMA order; radius normalization uses
  unscaled mixed-vector squared length before multiplying radius. No AABB or
  ready-label payload substitution.
- `cascade_record.rs`: real shared-allocator storage owners/aliases, shared
  FrameRing plane/4-byte scalar uploads, mounted selected effect/selector/
  variation + original stage/header/code pins, actual PreparedTiledBindings
  dispatch/dispatch_indirect recorders and normalized range/lease declarations.
  The full plane owner is22400bytes; logical authored prefix iscount*64. Tail
  zeroes reproduce original out-of-range fetches, including count0. They are
  not additional authored clipping planes. VkBufferView-owning Arc is retained,
  not merely the ring page that owns its VkBuffer.
- Separate `PreparedInitialization`→`ArgumentsInitialized` for range70 clear,
  then `PreparedClassification`→`ArgumentsProduced` for later source-ordered
  work. Native one-shot CAS admission prevents rewriting an in-flight allocation
  or reusing an old receipt; a failed suffix remains poisoned, never completed.
- Exact18-way reveal behavior, PPPC9..17 plane loads, checkerboard8x16 variants,
  per-variant list reads/writes, primaryBF0/BE8 alias + actual packed-scene output,
  distinct COMPUTE-write→DRAW_INDIRECT read barriers and shader-storage hazards.
- Directional async-other finalization uses actualRTDistantShadow4/5 CS1143/1144,
  Base/BVH8 selection, independently selected slot0/selected-slot behavior,
  real produced directional pixels or original optional-context fallback, actual
  BE8 selected mip and8x4 grid. It is not replaced with a blit or a reveal skip.
- Fresh outputs use non-Copy minted `OutputPublication` capabilities. Receipts
  carry exact native resource/backing, epoch, recording command segment and
  queue family. `ShadowResult` includes both writable and real sampled aliases.

## Corrected prerequisite facts and blocking dependency

Independent cross-family review proved **CS123 and CS124 are sequential**:
0644C9C0 calls0643B3A0 (123) then0643BEE0 (124 at base+1), followed by paired
125/128 or126/129,127 between reduction/list, and optional130 whenowner+292==1.
They are not interchangeable raster/RT classifiers. The implementation therefore
requires exactly123→124→reduce→127→matchinglist→source-selected130; it cannot
issue ArgumentsProduced if124 is omitted. Clear121/122 is a separate earlier
receipt. CS123's USER2+10 planes and80-byte constants USER2[140]+0 count+4C must
match the exact Arc<QuadUpload> consumed by PPPC reveal.

**The prior CS124 dependency is now closed against actual GPU owner52b93036.**
`PreparedCompute::prepare_balance` calls the actual checked SelectedPipeline/
ClassifierN1 adapter for USER2+B0, verifies its immutable transformed identity,
frame/scene publication, exact native numeric/remap/count slices,512/12 push
strides and real descriptor order. It supports nonempty numeric source records
with present textures OR the proved all-source-textures-absent no-array variant.
The ordinary original-ISA `prepare(BalanceCost)` still refuses bypasses. Its
selected list descriptor atUSER2+620 must have the recovered UINT owner hint.

New exact entry (device limits come from the actual shared renderer pool):

```rust
unsafe PreparedCompute::prepare_balance(
    frame: interface::FrameIdentity,
    mounted_publication: NonZeroU64,
    source_selector: u16,
    selected: &Arc<record::SelectedPipeline>,
    classifier: &record::n1::ClassifierN1,
    groups: [u32;3], packet: BindingPacket,
) -> Result<PreparedCompute>
```

Prepare sorted LightUploads and source texture0 Access snapshots via the sibling
`ClassifierN1::upload`; build/cache its SelectedPipeline using the exact finite
texture count (empty map ONLY when all source texture0 identities are absent).
Use actual reflected descriptors/push_layout, not hardcoded binding numbers.
Each array element has a separate corresponding InputUse at the array path.
Mutable textures require actual native image/view/format, range, whole dimensions/
extent, content generation, lease and WrittenDependency matching the ClassifierN1
Access. The whole recorded batch preflights produced tracker state for EVERY
selected mip/layer: a receipt cannot seed a layout or justify UNDEFINED discard.
Immutable mounted TXD elements use `MountedSample::from_classifier_access(frame,
&Access)`; it captures the real upload graphics family and retains the actual
source snapshot. Only the existing sampled-role/SAMPLED-usage compute-read owner
bypasses the mutable tracker, with no fabricated frame-write receipt. Foreign
families/writable mounted use are refused.

**A new source diagnosis is required before complete reveal admission.**
Independent review found the original brief closed argument/storage outputs but
not all native sampled-index producer inputs. Personally checked original CS137
PC2CA0 and CS138 PC1A44 load common-constant+218 into s22, shift it by5, then fetch
an image descriptor through USER0+10. BC56297B binds engine bufferB9AAE60; its
actual represented image producer/refresh is not closed. See
[`reveal-index-frontier.md`](reveal-index-frontier.md) for precise original PCs,
shader SHA256s, CPU binding and constructor evidence and exact resume input.
This is NOT an irrecoverable-source claim. The worker's finished diagnosis is
incomplete; no dense native table/index mapping is invented to hide that fact.

`PreparedCompute::prepare` now explicitly refuses original dynamic descriptors
BEFORE its binding callback/pipeline creation. There is NO unsafe array admission
escape hatch: a finite SampledArrayProof count/order alone is not index provenance.
The18-way reveal recorder and checked argument consumers remain implemented, but
complete reveal stays unadmitted pending that new source-pinned producer adapter.
The CS124 N1 adapter does not solve this different common-constant+218 input.
The zero-light/no-current-numeric publication also remains a named sibling API
frontier until the actual existing numeric owner binding is supplied; no dummy
allocation, ready label, omitted stage or gate-off fallback is manufactured.

Composite raster/caster geometry and actual mainview installation are NOT
claimed here. EnabledGI/RT data must arrive as complete actual reflected native
bindings with their producer receipts; there is no gate-off fallback.

## Parent integration hooks

Register only after merging the GPU sibling:

```rust
pub mod cascade_record;
pub mod shadow_arguments;
pub mod shadow_quads;
```

The parent alone owns mod.rs/passes.rs/installer wiring; these files were wired
only temporarily for compilation and are reverted before this handoff commit.

1. Capture the actual source-selected scene-row/camera/owner flags. Build planes
   using build_quads + source-select_policy (sincos callback returns sin,cos).
2. Allocate `ClassifierOwner::allocate(device,memory,extent,publication,queue_family)`
   using a fresh native generation. `field(0x10..0x60)`, `StorageBuffer::binding`
   and `input` expose exact backing aliases; no Rust token is published to title.
3. `QuadUpload::prepare` and `reveal_scalars` use the existing FrameRing. Bind
   constants/images/samplers through the existing BindTables adapters in the
   `PreparedCompute::prepare` reflection callback (BindingPacket). A legitimate
   ring slice is required, not guessed pointer pushwords. Actual CPU numeric
   constants/camera/helper images and normalized storage-view usage are inputs.
4. Prepare all selected stages/resources before commands. `PreparedInitialization`
   is recorded at its original range70 point. Later `PreparedClassification`
   consumes its real receipt and source ClassificationSelection. CS123/124 are
   mandatory;124 now uses prepare_balance. Full reveal still needs the new index producer join.
5. `PreparedReveal` consumes the exact ArgumentsProduced owner and same quad
   upload. The two output revisions come from `next_output_publication` and
   cannot equal old inputs or each other. `PreparedDirectional` independently
   handles the original async-other arm with its actual sampledBE8 alias/mip.
6. Every record hook takes the actual native queue-family index. This owner
   admits only its explicit allocation family. Another queue in the SAME family
   requires a real queried Retired receipt; an unfinished/different segment is
   refused. Foreign-family use is deliberately unadmitted even if Retired;
   no fake QUEUE_FAMILY_IGNORED ownership transfer is claimed.
7. External producers issue unsafe `WrittenDependency::after_write` only after
   actual writes to the named resource + epoch on the exact command segment and
   retained leases. Pending/Recording/Aborted/unknown are never completion.
   The parent publishes ShadowResult's fresh content revisions through existing
   resource owners only on successful actual recording, preserving prefix/suffix
   submit/abort semantics and last-consumer retention. Do not reuse stale input
   snapshots after an external writer; the parent owns coherent acquisition.

Conservative device proof uses list capacity as the reveal-class count bound.
Some4K/minimum-limit configurations are explicitly refused rather than clamped;
this is not a performance or4K parity claim. Uniform-plane bindings are not
admitted; this is the source scalar/storage-buffer ABI.

## Verification and parent-executable tests

23 authored CPU contract regressions: layouts/capacity/aliases, invalid ranges,
source order and mandatory124, paired counts/list and optional130, one-shot
allocation, non-power-of-two radius/FMA ordering, camera origin,350 clamp,
PPPC/checkerboard/list stores, finalizer source-slot/mip, immutable lease joins,
monotonic/resource-specific output publications, exact CS124 selections, per-element
access coverage, original array provenance refusal, immutable texture snapshots
and complete tracked mip/layer content. **None was executed.**

Compiled with temporary module registration and the actual merged GPU sibling
commit52b9303656eb5e574832fc35eb213b86e7c16d47 (not an old copied backend):

```sh
CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_4528b905/target/build \
  cargo check -p skylinevice-arena-host --lib --tests
CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_4528b905/target/build \
  cargo test -p skylinevice-arena-host --lib --no-run
rustc --edition 2024 --test -D warnings \
  crates/skylinevice-arena-host/src/post/native_lighting/shadow_arguments.rs \
  -o target/shadow-check/shadow_arguments.exe
rustc --edition 2024 --test -D warnings \
  crates/skylinevice-arena-host/src/post/native_lighting/shadow_quads.rs \
  -o target/shadow-check/shadow_quads.exe
```

Run commands from the worktree root. Library/tests check and host unit-executable
--no-run link both return0. Latest receipts are in verification.json and private
target/shadow-check/{final-resume-check,final-resume-no-run}.log. The two standalone rustc
commands were performed in the prior attempt; they are not claimed rerun here.
Existing unused/dead-code/FFI and Windows linker-runtime warnings remain.
Final shared indirect recording takes explicitSTORAGE_BUFFER|INDIRECT_BUFFER
usage, validates all18 exact ranges before any command and owns the precise
argument-write→DRAW_INDIRECT read barrier/leases; no duplicate private backend.
No tests, title, GPU/window, validation layer or boot was run.

After module registration, **the parent** executes:

```sh
cargo test -p skylinevice-arena-host --lib native_lighting::shadow_arguments::
cargo test -p skylinevice-arena-host --lib native_lighting::shadow_quads::
cargo test -p skylinevice-arena-host --lib native_lighting::cascade_record::
```

Assert all23 authored tests actually run and pass across these namespaces;
a zero-match Cargo filter is not verification. These are CPU-only test namespaces,
not a title/world or Vulkan parity fixture.
The parent must also exercise actual selected shaders/resources/queue completion
under validation before admitting first-world shadow. Compilation is not that
execution, and the new reveal sampled-index frontier prevents claiming the
complete path today. Independent Claude review found that frontier plus lifetime
issues; fixes were compiled, but no second post-fix approval is claimed.

The shared parent-fixtures.json now includes all23 exact shadow names alongside
23 GPU-sibling CPU fixtures. Parent-only exact-run command, after registration:

```powershell
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
    -TargetDirectory <private-worktree>\target\build
```

The existing runner requires exactly one passed test per filter; zero-match
filters cannot silently pass. No tests/GPU/window/title were executed by this card.
