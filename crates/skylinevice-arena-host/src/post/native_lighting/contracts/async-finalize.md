# The alternate async branch is directional-shadow finalization

Supplemental diagnosis for shadow worker `t_4528b905`. This closes the earlier
static `036BA9B9` unknown, without claiming native directional tracing exists.
It is not the 18-way reveal and must not be dropped when scene mask4 is clear.

## Exact selection

Original ELF `036BA9B9–036BAFB2`, `0299DE70–0299E213`, P:`06439800:28–35`:

```text
aux = [C167830]  (CascadeShadowAuxResourceRecordRoot)
effect = aux.qword@0x240
selector = aux.byte@0x308
base = (effect.selector_words[selector] >> 15) & 511
variation = 4 + (aux.qword@0x248 != 0 && aux.i32@8 >= 5)
pass = effect.pass_table[base + variation]
destination = BE85BF0 (the BE85BE8 backing's writable view)
selected_source = aux.qword@(0x248 + 8*selected_update_index)
source = [selected_source+8]+40 if nonnull, otherwise [RetailImOptionalContextImage]+40
```

`0299DE70:53–79` selects `rtdirectionalshadows` or `rtdirectionalshadows_bvh8`
by the actual extended-stage gate and stores it at aux+0x240. It resolves hash
`565E4934` into aux+0x308. Recomputed original name hash and the **original FXDB**
prove that is `RTDistantShadow`, not `RTShadow`, `DenoiseShadow`, or a classifier
technique. ELF `036BAADA–036BAB31` adds4 or5 to that technique's first pass.

Both base and BVH8 effects share the **same finalization shader identities**:

| Variation | Stage | Code FNV | Source operation |
|---|---|---|---|
|4|CS1143|`fd1b36554c1cc527`|`CS_RTDistantShadowFinalUpsample_884d28d3_Wrapped`|
|5|CS1144|`924bcd1e98e07aef`|`CS_RTDistantShadowFinalCopy_884d28d3_Wrapped`|

`async-finalize-inventory.tsv` contains the four effect/variation links;
`evidence.json.async_finalize_stage_identities` pins the two original code/header
SHA256s. These are separate from the five-effect/169-stage reflection report:
**no lowering/validator result for CS1143/1144 is claimed here**.

## Exact resources and shader stores

`async-finalize-routes.tsv` gives the original side-table paths. ISA confirms:

* Source intermediate: class0 hash`9661A85F` at **USER[2]+0x30**; source binding
  word is aux+0x318. CS1143 loads the descriptor at0x180 and reads packed byte
  samples at0x2DC/0x304/0x30C/0x314. CS1144 loads it at0xE0 and reads at0xF0.
  Both convert the low byte, scale by1/255, square it, and perform their remaining
  source-depth/camera-dependent math. “Copy” is **not a plain image blit**.
* Destination: class1 hash`DB9E9A6F` at **USER[2]+0x50**, bound by aux word+0x334
  at ELF036BAA34–036BAA65 to **BE85BF0**. CS1143 descriptor load0x4A4, image store
  **0x4F0**; CS1144 descriptor load0x224, image store **0x258**.
* Both use scene depth at USER[2]+0x10, numeric constants at USER[2]+0,
  camera-derived pointer USER[2]+0x70 (loads+0x210/+0x230), USER[0]+0x90 numeric
  constants, and a sampled helper at USER[0]+0x380 with an explicit sampler/LOD.
  CS1143 additionally reads frame/jitter constants USER[0]+0xA0. These are real
  inputs, not replacements with zeros or guessed default camera matrices.
* The shared declaration table includes USER0+0xB0 light records but neither
  finalization program loads it. This supplemental pair therefore does not add
  a C90510 mixed-word consumer. It has no console BVH traversal in the inspected
  finalization body; that work already produced the required source intermediate.

Width/height come from BE85BE8's **backing**, mip from its view byte+0x12. The
caller uses `06439800(ctx,width,height,view_mip,0,0,1)` (final1 is the last stack
argument). Let `m=(byte>>1)&15`, `w=max(1,width>>m)`, `h=max(1,height>>m)`;
groups are **ceil(w/8), ceil(h/4), 1**, matching local **8×4×1**. Retain the
shader's original normalized-coordinate/depth predicates; never round the draw
extent to a16×16 tile contract.

## Native interface and lifetime

Add a typed `DirectionalFinalize` selected input to the shadow owner containing:
`SelectedPass`, same-generation BE8/BF0 destination, actual selected source view,
scene-depth/helper views, numeric/camera publications and **source producer
completion**. The original source-slot-null arm at036BAA80–036BAA8F instead
selects the real `RetailImOptionalContextImage` cell **0E769EE8** and binds its
+0x28 sampled view. Preserve that title-selected fallback with its actual native
owner/init completion; do not refuse it merely because there is no RT intermediate
in that slot. Variation4/5 tests slot0 (aux+0x248), whereas source selection uses
selected_update_index: a present slot0 does not imply the selected slot is nonnull.
`DirectionalFinalize.source_kind` distinguishes these cases. `SelectedInputs.ray_scene` alone is not the source result: a TLAS
lease does not contain traced visibility pixels. The integrator must supply a
separate typed directional-shadow intermediate publication from the native RT
producer when the actual selected source slot is nonnull, with extent/mip and
last-writer completion. On the null-source arm it supplies the original optional-
context fallback image publication instead. Do not trace against a console AS,
accept an allocated-but-unwritten selected intermediate, or invent an uninitialized fallback.

Record the actual selected CS1143/1144 through the existing compute owner after
that dependency, followed by storage-write → BE8 sampled-reader dependency.
Same backing as reveal's primary output, different branch/semantic name. Retain
both source and destination generations, camera/constants, helper/sampler and
pipeline through completion. This finalization owner belongs in native_lighting;
native scene/trace production remains with the existing RT subsystem and parent
integration. No RT files are changed by this contract task.

Author tests for mode4/5 and absent/present aux+0x248, base/BVH8 identical-finalizer
selection, selector base+4/+5, 8×4 grid/mip reduction, packed-byte squaring and
nontrivial depth path, real source-completion dependency, slot0-versus-selected-slot distinction,
null-slot optional-context fallback, writable BF0/sampled BE8 alias, and rejection
of an unwritten **selected nonnull** RT intermediate. Parent executes; no
unit, GPU or title test was run here.
