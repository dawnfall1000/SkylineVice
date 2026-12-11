# Closed reveal index source and exact adapter brief — t_0847744c

Baseline `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; implementation checkpoint
`7e19b9fd407f8db28ba97acb4c6ac3ffa75d558a` (includes GPU `52b93036`).
This is a **static diagnosis**, not an installed transform, completed GPU work,
or a title witness. It closes the source frontier in
`cascade_record/reveal-index-frontier.md`; that checkpoint file is preserved.
No test, GPU/window, title, or canonical IDA execution/write was used.

## Decision / source identity

**All 18 reveal stages have one independently indexed sampled image.** Its
source is **the sampled primary published at ELF cell `0C042D08`**, existing
name `g_retailSceneFirstWritableFloatBacking`. It is not the storage-only
companion at `0BF1A430`, not the independent mip-chain root at `0BF1A438`, not
an arbitrary descriptor-table element, and not a per-light CS124 resource.
Use a recorder-private **direct native sampled binding**, not a dense ordinal.

The native image already exists: `sv_frame::startup_scene_registry::SCENE_TARGETS[13]`
→ `PublishedSceneTarget.target: Arc<SceneTargetBatch>` → `targets()[0].primary()`.
`startup_output.rs:2188,2258–2305` selects this exact producer and stores its
publication. `sv-vkcore/src/startup_targets.rs:701–738,767–777` realizes engine
format `0x29`, usage `0x88`, option `0x10`, zero creation-clear vector as
**R32_SFLOAT**, non-MS, COLOR aspect, one mip and one layer. The primary view's
effective usage is SAMPLED; the companion's is STORAGE. The backing supports
both. A float/depth-like calculation does not make this a DEPTH-aspect image.
The extent is the producer's actual render size, not the swapchain size or a
hard-coded 1920×1080/3840×2160. The width/height come from `D6FABB0/D6FABB4`
(P `04236B30:457–458,498–510,1488–1495`; original creator below).

## CPU proof: actual bytes, not the bad-SP pseudo-C alias

Exact original ELF spans, file offsets, hashes and decoded evidence are in
`reveal-source-evidence.json`. These are evidence windows, **not installer
overwrite windows**. P means existing read-only bulk pseudo-C by function VA.

1. Class3 hash `BC56297B` registration: P `0252BD20:262` → semantic ID
   `word_B9AAE5C`. P `009289C0:52–65`, original `00928A3B` and surrounding
   constant-slot publication, binds **the object &0B9AAE60**, not a texture index.
2. Creation `041FFFD7..0420003F`: `rax=rsp; rax-=0x220; rax&=-32; rsp=rax`;
   source pointer is set to that newly allocated span, length `0x220`; its
   auxiliary fields are zeroed. **There are no stores into the allocated 544
   bytes before call `0420003A` → `02C1F370`** with count34, stride16,
   flags0x104. Zeroing `[r8+10]` zeroes the upload *description*, not this data.
   `02C1F370` P147–177 allocates owned backing and copies the supplied span;
   its already-initialized early return must also be retained. Thus the original
   initial +218 word is indeterminate stack data, **not zero/default image**.
   No adapter may mint readiness or image identity from those creation bytes.
3. The normal main-view refresh really writes it. `036A60D5` loads
   `[0C042D08]`; `036A60E9` takes primary+8 (backing), `036A60F8` takes
   backing+0x28 (sampled view), `036A6100` takes view+0x18 (T32 slot address).
   `036A60ED` loads heap base `[0E7911F8]`; `036A610B` subtracts it;
   `036A610E/6117` use BEXTR(start5,length32). Independently `036A60CE` starts
   from `[0BF1A438]`, follows the same chain, masks low5 off the difference,
   then shifts left27. The OR at `036A611C` and qword store at `036A611F`
   produce `[rsp+0x378]`:

   ```text
   low u32  = u32((sampled_slot(primary(C042D08)) - heap_base) >> 5)
   high u32 = u32((sampled_slot(primary(BF1A438)) - heap_base) >> 5)
   ```

   The upper source has no bits in low32 after its mask/shift. It cannot change
   the reveal image selected by the low word.
4. `036A66B9` sets source `rcx=rsp+0x160`. Destination descriptor at
   `rsp+0x380` names **&0B9AAE60**, offset0; source descriptor at `rsp+0xF8`
   names that CPU span and length0x220. `036A6712` calls `RendererCopyRegion`
   (`0026A900`) to upload it. Therefore source +218 is `[rsp+378]` low32,
   and +21C is its independent high32. This is the actual refresh event. Capture
   the native image publication at this event; do not re-read today's cell to
   interpret an older constant-buffer publication.
5. The static object-reference closure includes creation, binder, read-access
   declarations (including the missing-large-dump main-view function), this
   upload, startup construction, and destructor `063D285C..063D2891` (calls
   `0330C590`, clears record body, restores vptr). The original executable text
   RIP-reference scan and full main-view decode found one *computed-index*
   store to this stack qword and one upload to this object; other main-view copy
   calls target other resources. Earlier refresh initialization at
   `036A5231..036A52F9` includes a zero store covering rsp+370..37F, hence +218.
   The later611F computed store dominates the copy; it replaces that temporary
   zero. **Refresh data is initialized; only constructor data is indeterminate.**
   This is bounded static closure, not a claim about arbitrary corrupt pointer
   writes. Numeric neighbors in the same 544-byte block are unchanged.

### Image publication, content, readers, replacement and retirement

* Original creator `04238651..04238740` reads the previous `C042D08`, builds
  description `{width,height,1,kind1,format29,layoutFF,samples0,mips1,options0,
  option10}`, zero clear, key **0x7A0031**, flags0x88; call `042386AA` →
  `01BC6540`. The writable view is created at `0423870E` and published to
  `BF1A430` at `04238713`; primary is published to `C042D08` at `04238739`.
  The null branch is not a substitute image. No Base/Trinity or upscaler branch
  selects a different +218 resource in this source; other SR readers may select
  alternative depth roots, but the refresh expression above does not.
* **Image content and index-buffer content are different producers.** The
  actual image writer is deferred_tiled `ComputeClassificationTechnique`, pass
  offset `+0x78` = variation5, **CS280 DepthProcessingHBO**. P `0315CB80:1797–2218`
  selects it at `0315E5DC`; class1 semantic `CEB1404A` is registered at
  P `0394BF30:89` and binds `BF1A430` at `0315E956..E981`.
  The other context arm selects the same pass at `0315F11A`, binds it at
  `0315F497`, dispatches at `0315F798`; P2496–2910 shows the original wait,
  secondary context and selected dispatch. Preserve the branch on job flags
  (`v1231 & 0x40` in P1800), source dimensions/groups, and queue/wait ordering.
  It is not a reason to run both arms or invent a second image producer.
* Original CS280 SHA256/code/header are pinned in `reveal-source-evidence.json`.
  FXDB D `CEB1404A` → **USER[2]+0x130** → `s_load_dwordx8 s8` at **0xE28**.
  Its exact stores through that descriptor are **F18,F38,F9C,FB8,101C,1038,1098,10B4**.
  At10C0 s8 is rebound to a different resource; later image stores do not prove
  writes to this image. This is direct shader content-production evidence,
  not just an access declaration. Existing native recorder
  `record::Kernel::DepthPrefix(5)` already admits checked CS280; use it/the
  parent's actual corresponding recorder, with companion of the *same* owner13.
* Original sampled readers include common+218 reveal (all18 stages), composite
  access `0644CC7E..0644CCCE` (P `0644C9C0:398–407`), binders `0092B210` and
  `00931B10`, and SR selections `0632D750/0632F110`. The latter merely read a
  selected address from `&C042D08`; they do not replace this cell. Original
  descriptor-bind/read evidence is not proof every caller executed in one frame.
* Original teardown P `064E6B70:711–745`, ELF `064E7137..064E71B1`, first
  clears the preceding depth cell `BF1A428` at064E713E, releases this writable
  view, clears `BF1A430`, releases primary and clears `C042D08`.
  The depth-cell mutation belongs to its existing depth owner; the scene13 seam
  must not swallow or reorder it. A subsequent creation is a new allocation/publication; refresh must associate
  it with new constant and content generations. CPU job return, label-ready,
  parity swap, equal dimensions, and recycled addresses are not retirement.
* **Existing native lifetime limit (diagnosed, not hidden):** owner13 is real,
  but no typed acquisition currently connects it to reveal. `startup_scene_retire`
  only handles SCENE_TARGETS indices9/2, not13; creation refuses mismatched
  previous publication/output generation rather than safely replacing13.
  The parent integration must provide acquisition/unpublication below using this
  existing owner, not claim its current retirement coverage already does so.
  This is implementation/lifecycle wiring, not another unknown resource identity.
  It is routed to prerequisite **t_473028bf**, with dependency
  `t_0847744c -> t_473028bf -> t_4528b905`; no human diagnosis is requested.
  Shadow and resource specialists have disjoint files and no reverse dependency.

## Complete original shader census

`reveal-indices.tsv` has one row per fetch, exact pointer/index/shift/bank PCs
and **all** consuming sample PCs. `reveal-index-census.json` adds original SGA,
header and code SHA256/FNV identity, original instruction-word pins, every
independent numeric indexed read and its provenance, fixed T#/S# roots,
numeric-neighbor users, local EXEC gates/control slices and proposed edits.
All18 original .sga identities matched the existing FXDB evidence.

* **44 image descriptor fetches, 528 samples**, one source BC56297B+218.
  14 stages use two opposite EXEC arms; 139/142/148/151 use four fetches in two
  checkerboard bodies. There are30 index loads. All fetches get an eight-dword
  image through the bank USER0+10; all samples are image_sample_lz. No independent
  per-light image or runtime sampler index appears in the reveal set.
* **238 other indexed SMEM reads are numeric**, not native image ordinals:
  18 prefix reads from A `5D608F34`, USER4+10 (one per stage), bound by
  owner semantic word+0xAA to **owner+0x48**, the sampled alias of 25×8-byte
  counters/prefix storage at+0x38 (P02996430:112,0643D350:71–81).
  Use `ClassifierOwner.field(0x48)` in the same storage generation, not arguments.
  The other220 reads are float4 PPPC plane reads on146–154 from A `277A0A74`,
  USER4+30, `64*q+{0,16,32,48}`. Their real CPU plane producer, count and
  `QuadUpload` owner are already closed in shadow.md and checkpoint code.
  Keep their numeric/control operands exactly, including unordered comparisons,
  scan order and packed per-bin prefixes. None selects an image/sampler.
* The full MIMG inventory is1,866 instructions. Remaining image roots are fixed
  semantic bindings; vector coordinates/array layers are not descriptor indices.
  CS141/150 descriptor-lane spills are traced in JSON rather than misclassified
  as new index sources. The +218 index only feeds the listed shifts/fetches,
  not numeric neighbors, a sentinel test or a branch. Nearby +210/+1F0 wide
  loads from other semantic pointers are **not BC56297B**; do not patch by offset.

## Finished implementation recipe for t_4528b905 / parent integration

### Source-pinned lowering adapter (shadow worker)

1. Add an exact reveal transform under native_lighting, applied only to checked
   CS137–154 identities in the actual mounted effect/selector/variation. Keep
   original code/header hashes and a transform version in pipeline identity.
   Use the existing effects API/lowerer and shared TiledPipeline. This contract
   supplies **162 exact same-width edits** in JSON; no branch relocation needed.
2. At every listed original bank fetch, load eight descriptor-placeholder dwords
   from **native-only ResourcePath USER[2]+0x10100** into the *same* original
   destination: words `F40C0101 FA010100` for s4 and `F40C0201 FA010100` for s8.
   This is lowering input, **not a guest-memory address and never RDNA execution**.
   The path is unused by these original side tables and deliberately distinct
   from CS124's StorageBuffer path0x10000. Keep role/stage/transform checks too.
3. Remove just the now-dead index-only load/shift/bank chain by same-width
   `BF800000` dwords as pinned. Keep wide USER2+6A8 pointer loads in the four
   two-body stages: their other words still have live consumers. Preserve every
   branch, EXEC restore, wait, sample operand/static sampler, numeric constant,
   PPPC read, output store, and trailer byte. Do not blanket-NOP by SGPR number
   or +218 offset. JSON gives an expected transformed-code hash for every stage.
4. Run normal reflection after the edit. The original runtime image-array/count
   pair must disappear; the new path must be a non-MS non-arrayed float2D
   SampledImage. Other reflected roles must agree by **semantic ResourcePath**,
   not old descriptor number. Dead original common-only pointer bindings may
   disappear. Derive descriptor numbers, push fields/stride/count layout anew;
   never keep original push lengths/binding42/count50 by assumption.
5. The native-only path must be intercepted by the selected StageBindings binding
   callback before ordinary BindTables slot resolution. Its offset/8 is outside
   the title's slot namespace: **do not publish slot0x2020 in BindTables**. Supply
   `Resource::Image` and its lease from the typed input below. Existing real
   numeric slots still resolve through BindTables/ring. No runtime array proof,
   array capacity, image count buffer or copied console heap is needed for reveal.
6. Replace the blanket original-array refusal with a **checked-transform proof**,
   not an unchecked allow-arrays switch. Require all18 transformed stages and
   their source-publication match before preparing the18-way reveal plan.
   CS124 remains mandatory and keeps its separate N1/remap proof unchanged.

### Required typed source input / parent resource-service seam

Conceptual exact fields (names may be adapted to existing Epoch/Access types):

```rust
struct RevealSamplingInput {
    frame: FrameIdentity,                 // actual consuming recording identity
    source_selection_publication: NonZeroU64, // native owner13 snapshot, NOT a guest upload receipt
    output_generation: NonZeroU64,
    resource_publication: NonZeroU64,      // allocation/view publication, not heap index
    content_publication: NonZeroU64,       // accepted actual image writer, separate event
    primary_token: usize,                 // captured publication[0] / C042D08
    storage_token: usize,                 // captured publication[1] / BF1A430
    sampled: Access,                     // exact primary image/view/range/lease
    producer_completion: ExistingCompletionDependency,
    // Acquisition retains Arc<SceneTargetBatch>; Access and descriptors use its SAME lease.
}
```

**The original refresh does not execute in the native renderer.**
`sched/native_mainview/job.rs` owns0369E590 outright; the passlist's seq92
copy at036A6712 is not a T0 op and registered MV-08 absorbs it. There is no
current native producer of a guest `constants_publication` receipt. The direct
adapter intentionally removes every reveal use of that buffer/index; **do not
wait for that nonexistent receipt or add a meaningless544-byte upload**.
Instead the existing parent frame snapshot captures the typed owner13 selection
at its source-publication boundary before preparing reveal. Its
`source_selection_publication` identifies that coherent native acquisition.
The original refresh proves *which resource to select*, not a new native ordinal.
The original shared BC56297B slot is left untouched for other readers. The
closure covers18 reveal stages, not all165 selected stages declaring BC56297B;
no unverified common-buffer reader is authorized to lose its own numeric data.

Parent acquisition: under the existing SCENE_TARGETS lock, obtain owner13 and
check current logical publication/output generation against the source snapshot;
clone its Arc once and extract primary/companion facts from that same owner.
Register/use the existing image-access tracker for their **one image**, not one
tracker per view. A raw title cell alone is not a coherent native acquisition.
Content receipt must name the same allocation/range/generation and actual selected
CS280 producer (or an already-produced retained generation authorized by original
scheduling); reject undefined/discarded content. A native creation clear or a
constant upload alone is not the image-content receipt. Do not arbitrarily force
a new current-frame writer when source scheduling selects retained earlier content.

Bind sampled as COMPUTE_SHADER / SHADER_SAMPLED_READ / reads_old=true, actual
SAMPLED usage and normalized COLOR mip0 count1/layer0 count1; [mips,layers]=[1,1].
Retain input, pipeline, prepared descriptors, static samplers and same-owner source
lease before commands, and through FrameCommands submission completion. Order
actual storage writes through BF1A430 → sampled reads through primary, with real
queue dependency/ownership when needed. Later image overwrites require read→write
ordering as well as destruction protection. No CPU-label completion substitute.

At original image-unpublication event064E7137..71B1, parent service invalidates
owner13's *logical* publication under its lock, clears exact alias/root cells in
original order and removes registry ownership. Existing recordings keep the old
Arc until completion; new acquisitions cannot see it. Creation publishes a fresh
owner/generation only after logical retirement, never mutates an old image behind
an encoded descriptor. Do not reuse the indices9/2 outstanding-lease assertion as
proof13 is already covered. This narrow scene-service seam belongs to downstream
integration (startup_output/sv-frame/installer lifecycle), not shadow's exclusive
files; shadow exposes the typed input and checks it without a second registry.

## Proposed fixtures and exact verification handoff

No fixture or test executable was run here. `audit_reveal_indices.py` is a
read-only **artifact analysis**, not shader lowering/execution. Run it with the
original selected-joins/fresh SGA directory and original ELF:

```text
python crates/skylinevice-arena-host/src/post/native_lighting/contracts/audit_reveal_indices.py --stages D:/SkylineVice/.worktrees/t_4864aa68/target/selected-joins/fresh --elf D:/SkylineVice/_decomp/ps5-retail/eboot.elf
```

Shadow worker should author and compile (parent executes) these exact regressions:

* `reveal_all18_original_source_transform`: all stage/header/code pins,162 edit
  sites,44 fetches/528 samples; every untouched byte identical; reject a changed
  source instruction/header/ordinal; verify unchanged branch destinations/sample
  operands and retained wide numeric loads. Lower every18 variant, inspect new
  reflection/push layout, spirv-val target vulkan1.3. Never validate only137/138.
* `reveal_direct_source_is_scene13_primary`: different image/companion/mip-root,
  stale publication, same-address replacement, wrong range/usage/format/output
  generation and wrong native source-selection snapshot rejected. Perturb old console
  index values without changing source identity: native sampled choice stays13.
* `reveal_refresh_low_high_words_independent`: source+218 selects C042D08 while
  +21C BF1A438 and all numeric bytes stay untouched; initial uninitialized buffer
  does not mint source/content readiness. Missing content writer or label-only
  readiness rejects, valid retained-generation selection does not invent a write.
* `reveal_source_lease_until_completion`: registry unpublish/rebuild and a later
  image overwrite cannot destroy/reuse old recording's view/data; shader-write→
  sampled-read and later read→write ordered on one backing tracker, including
  cross-queue dependency; retirement drops only after the actual completion.
* `reveal_prefix_and_pppc_not_image_indices`: every18 prefix path retains its
  counters owner+48 generation;220 PPPC reads preserve scan/compare behavior;
  zero quad count does not suppress required image commands. Keep existing23
  shadow tests/argument→indirect tests and required CS123→124 path.

Private compile commands after worker fixture registration (no execution):
`cargo check -p skylinevice-arena-host --lib --tests` and
`cargo test -p skylinevice-arena-host --lib --no-run`, private initialized
CARGO_TARGET_DIR only, never wk-r57. Parent adds exact test names to the existing
run-parent-fixtures manifest/runner and performs actual execution. Full title and
GPU output remain downstream acceptance, not claimed by this diagnosis.
