# Shadow implementation handoff — t_4528b905

**Implementation phase is blocked, not complete first-world shadow support.**
Baseline7cefa165 + prerequisite9a803cf3; clean private branch wt/t_4528b905.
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

**CS124's USER2+B0 original record consumer still needs the GPU sibling's
checked N1+resource-remap shader transform at record+30.**
`PreparedCompute::prepare(BalanceCost)` currently returns this named error.
Because124 is mandatory, the complete argument/reveal chain is presently
unadmitted, including after raster clear. This is a recoverable shared-GPU
implementation dependency, not an irrecoverable missing source join. Do not
remove the refusal, omit124, bind stock console records/heap words, or treat a
ready label as completion. Resume this card aftert_149907e3 supplies the actual
checked transformer, and route BalanceCost preparation through it before
issuing any capability. The original source evidence exists in contracts/.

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
   mandatory; the current124 frontier must first be implemented by the GPU owner.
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

18 authored CPU contract regressions: layouts/capacity/aliases, invalid ranges,
source order and mandatory124, paired counts/list and optional130, one-shot
allocation, non-power-of-two radius/FMA ordering, camera origin,350 clamp,
PPPC/checkerboard/list stores, finalizer source-slot/mip, immutable lease joins,
and monotonic/resource-specific output publications. **None was executed.**

Compiled with temporary module registration and the actual GPU sibling's shared
backend snapshot git blob50dcaef5faf6b32e83663b61d6c04908aa1090fc:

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

Run the commands from the worktree root. All returned0. Logs: private target/shadow-check/deliverable-{check,no-run}.log.
An intermediate copied sibling backend snapshot failed at undefinedlive; the
sibling fixed it and the final current snapshot above compiled and linked.
No tests, title, GPU/window, validation layer or boot was run.

After module registration, **the parent** executes:

```sh
cargo test -p skylinevice-arena-host --lib native_lighting::shadow_arguments::
cargo test -p skylinevice-arena-host --lib native_lighting::shadow_quads::
cargo test -p skylinevice-arena-host --lib native_lighting::cascade_record::
```

Assert all18 authored tests actually run and pass across these namespaces;
a zero-match Cargo filter is not verification. These are CPU-only test namespaces,
not a title/world or Vulkan parity fixture.
The parent must also exercise actual selected shaders/resources/queue completion
under validation before admitting first-world shadow. Compilation is not that
execution and the CS124 frontier prevents claiming the complete path today.
