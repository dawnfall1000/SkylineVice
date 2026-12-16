# Selected lighting recorder brief — t_149907e3

Exclusive files: `native_lighting/record.rs`, `legacy.rs`, stage-transform and
own test submodules. Extend existing `startup_deferred_tiled_*` owners only when
needed; do not make a second effect loader/resource registry. Integrator owns
`mod.rs`/`passes.rs` installation. CPU and shadow worker files are separate.

## Exact selected source-program joins

Original `inventory.tsv` is the technique/variation/pass → stage join, not a
name guess. `semantic-routes.tsv` joins the raw selected pass side table (graphics
row bytes18..21; compute stage metadata+0x58) with its class/hash and qword offset.
User-data layout follows the existing `startup_native_pass_slots::user_layout`:
OR all linked stage flags, reserve USER0/1 when the bank flag is present, and
allocate two user dwords only for each present side table. A side-entry position
is **qwords ×8**, despite the historical `SlotKey.dword` field name.

| Selected stages | Exact live path and source loads | Proven bit/resource use |
|---|---|---|
| `TiledPixelTechnique` variations0/2/4/6, PS343 | bins hash4A536606, `USER[0]+0x20`, descriptor PC0x3C; formatted load PC0x70 at typed index1024 | x component → half-to-f32 PC0x13C; this is the M footer, **not** per-light records |
| same technique variations1/3/5/7, PS344 | bins same path, descriptor PC0x24; formatted load0x64 at index1024; half-to-f320x8C | footer only through this path; the second halfword is not read |
| PS344 conservative proxy | records hash738C9838, `USER[0]+0x50` descriptor0x3C; 8 exact loads in `light-loads.tsv` | record+0x10 low9 selects paired numeric data (`USER[0]+0x60`), bits9..17 feed slot policy; +0x18 bits30..31 feed type arm; +0x3C high8 drives plane loop; +0x90+32*plane is numeric float4 clipping; storage atomics/images, **no render attachments** |
| classify `cascadeshadows_tile_classify` variation1, CS124 | records `USER[2]+0xB0` descriptor0x1370; 8 exact loads in table | +0x10 low9 and +0x18 type bits numeric; **+0x30 low24 actually becomes a sampled texture index**; detailed transform below |
| deferred_lighting `infiniteRR` variation1, CS273 | records `USER[2]+0x1B0` descriptor0x50; load+0x10x4 at0x6C and +0x00x3 at0xF8 | +0x18>>30 arm; +0x10&0x1FF paired numeric lookup at0x180 through **different** `USER[2]+0x1E0`; position/bases and scalar math; no resource-word load |

Source registration P:`0654D070:1395–1400`, binding P:`009296F0:142–188`,
`0092E5C0:29–85`. Original initializer P:`03113D70:247–258` selects hash7019A3E2
=`infiniteRR` into AAA23C2. Variations0/1 are CS272 clear then CS273 compute;
these are not arbitrary first-pass picks. CS272 is not a light-record liveness
witness. Neither are mask/bounds/fallback CS277/278/282.

**Depth bins are R16G16_UINT and shader x is integer half bits.** Both footer
load PCs above feed `v_cvt_f32_f16`, not an integer-to-float operation. The pinned
old offline reflection defaults those formatted buffers to `comp: Float` without
actual owner hints. At native pipeline lowering provide `Comp::Uint` for that
exact `(stage, USER0+0x20)` path and bind the actual typed uint view (or equivalent
explicit packed read), never a guessed float view. Shader-selected mips/image
formats and storage bitfields similarly come from the resolved owner. The old
unhinted SPIR-V validation report is not validation of the binding format.

### CS124's mixed lane: exact N1 shader transformation

The only actual selected mixed-resource load of the three record consumers:

```text
0x1684 buffer_load_dwordx4 v19..v22 through s56..59 at +0x10, sorted index v74
0x16A4 v28 = v21 >> 30, the top two bits of numeric field +0x18
0x1B5C restore EXEC after type 2 handling
0x1B60 buffer_load_dwordx2 through s56..59, field +0x30, sorted-light index v74
        -> v40 = mixed texture0 word; v41 = NUMERIC +0x34
0x1BD4 / 0x1BD8 restrict EXEC to v28 == 1, skip to 0x23FC when empty
0x1D70 v40 &= 0x00FFFFFF
0x1FE0 branch on v40 != 0
0x2290 / 0x2310 read-first-lane v40, mask lanes equal to that resource
0x22A4 / 0x2320 shift chosen resource by5
0x22A8 / 0x2324 s_buffer_load_dwordx8 from bank pointer (USER0+0x10)
0x22B4 image_get_resinfo
0x2330,0x2338,0x2344,0x2350,0x235C image_sample_l
```

This is real texture use, not a dead index. Keep the existing type/visibility/
attenuation and scalar branch conditions. **Do not bind a PS5 descriptor heap,
clear the low bits, or replace `+0x34`**. The first mixed word is +0x30 (ELF
00C91135 and00C928E5); its high scalar does not become an array index.

Chosen native replacement, shared with the CPU ABI N1:

1. CPU returns `LightResources<R>` keyed by sorted-light ordinal and preserves
   independently quantized numeric scalar bytes separately in N1. Uploading N1 is not an
   upload of the stock mixed record. Do not recover resources by searching native
   memory for the old low24 value.
2. During native batch preparation, resolve distinct resource0 **view + normalized
   range + publication** into a dense leased sampled-image table. Sidecar
   `LightResourceRemap.texture0_plus_one` is its **native ordinal+1**, zero for
   source-absent or type other than 1. This preserves one remap row per sorted
   light. Only type 1 reaches the first resource test at 0x1FE0. A cube in
   an active row still fails 2D admission. Other consumers retain the full
   resource set. The ordinal is independent of the title heap.
   Keep this table frame-local; no duplicate persistent resource registry.
3. Rewrite the first component of the record load at PC0x1B60 to read the sidecar
   at the same sorted-light ordinal, and retain the second component's N1+0x34
   load exactly. Replace the old `&0xFFFFFF` with the native ordinal value (or
   require native count+1 to fit24 bits); preserve the absence branch.
4. At **that proven dynamic descriptor/sample path**, convert nonzero +1 ordinal
   to zero-based table ordinal **after** the presence check. Replace console
   32-byte descriptor fetch/shift with the native sampled-image array operation,
   including query-resinfo and all five explicit-LOD sample sites. Supply the
   native array count and an immutable native sampler translated from the
   shader's immediate S# words (CS124 PC0x1FC–0x208: first word0x92). No descriptor0 fallback,
   no table of PS5 words, no implicit canonical texture.
5. Retain every table view/sampler/allocation before commands; use existing
   `sv-shader` dynamic array/count representation and extend the actual
   `TiledPipeline` owner to support it. The fixed-single-descriptor rejection is
   an implementation capability gap, **not** an unavailable semantic fact. If a
   transform hash/PC/width check differs from `evidence.json`, do not apply a
   best-effort patch to another program.

A shader transform is part of pipeline identity: original code/header digest,
N1 version, transformed resource paths/field PCs, owner feature set and selected
pass readiness. A pipeline cache hit from an unmodified stock-layout shader
must not accept N1 just because stride remains512. **Before any shared D6FF2F0
upload, preflight the complete bound-consumer set for the frame**, including
material/world passes: every actually bound 738C9838 reader must have a checked
N1-compatible load contract. Local three-program approval is not sufficient.
Carry that complete consumer manifest in the prepared batch; no generic slot
publication of N1 is permitted with an unknown reader. A separate recorder-private
N1 slice may be bound only to its checked consumers, never silently substituted
in the common registry. New outside-selected consumers are not automatically compatible. `outside-selected.tsv` deliberately
records declarations without claiming their fields dead.

## Native recording sequence and ownership

Use `PreparedLightBatch`, existing mounted readiness/selectors, `BindTables`,
constant ring, resource service and `TiledPipeline`. Snapshot and preflight the
**complete selected sequence** before recording its first command; if a later
source capability is missing, do not report a successfully recorded prefix.
A retained prefix after an unexpected device error still retains its leases;
never rewind/reuse upload bytes referenced by encoded commands.

For range70, preserve the original order in 062F6D30:

1. Gather/sort/publish numeric records, bins/footer and independent flags;
   source prefix copies happen even when the light list is empty.
2. Selected depth processing/prefix with mips/extents from D6FF300 actual view.
   CS275/280 and normal-cone branches have their own selections; do not substitute
   mask reset for this producer.
3. If nonempty, `infiniteRR` **clear then compute**, supplying paired D6FF308
   separately from current D6FF2F0. Constants use actual count, not384.
4. Original laser RT/non-RT selection, mask/bounds reset, derived clusters and
   portal/proxy ordering. No setting manipulation to reach the simple arm.
5. Proxy buckets: type1,4,32,2 → variations1,5,7,3; 136-byte records; index roots
   36,36,36,42; stock proxy pass has **zero color/depth attachments**. The numeric
   light records and flags feed PS344; portal volume is a separate variation8.
   Record actual storage atomics/writes and barriers to later readers.

`startup_deferred_tiled_masks`, `_bounds`, `_laser_fallback`, `_vk` and the
existing laser/bounds/resource owners are the extension points. The coherent
checkpoint84bd15ae has context-free bounds/fallback entries but **no live caller**;
selective reuse must preserve their count domains: bounds uses original job+0x28,
laser fallback uses selected light count. Zero count is `NoWorkBySource`, not
`Recorded`; an original unconditional image-producing step is not suppressed by
an unrelated zero count. Do not conflate dynamic-rendering **capability** with an
open rendering scope. Compute recording is outside an active graphics scope.

### Legacy path is independently selected, not an `else` for tiled

Original 019850A0 settings byte+120==1 controls this path. Resolve the real child
`[[D7000F0]+144]`. The **texture hash3472EF9E** is binary-searched in the selected
texture dictionary (`E7923E8/E7923F0`, fallback E799740); result resource binds to
the settings' texture semantic. It is **not a deferred_lighting technique**.
Use mounted pass selectors from the child, not that dictionary hash.

P:`019850A0:231–285,710,1235`; `019874A0`:

| Selected work | Color target | Producer / next dependency |
|---|---|---|
| draw1 latch/list branch | child+0x7FE8, RGBA8_UNORM512², six mips | separate **3-vertex prepass**, then item records; generate mips here |
| draw2 | child+0x8028, RG8_UNORM1024², six mips | selected item pass followed by four border rectangles from selector +7FF8, including for zero items |
| draw3 iff child byte+32736==1 | child+0x8030, R8_UNORM1024², one mip | selected item pass; **no mipgen on this target** |
| after draw3 branch | child+0x8028 | generate this target's mips, not +0x8030's |

Each **item** is six vertices, stride48, total288 bytes; chunk at most1024 items.
Preserve the three distinct 28-byte item-list/count pairs (child+60/+5436,
+5440/+10816,+10820/+16196), per-arm selector bytes and 48-byte settings /32-byte
item constants. Do not turn the item loop into one fullscreen triangle. Preserve
its original per-item vertex arithmetic and fixed/blend/target state through
native raster, with the selected VS/PS links in `inventory.tsv`. These shader
stages already have original code and reflection; no technique-name invention
is needed. Any source stage unsupported by the raster lowerer remains explicitly
unadmitted until implemented, not an empty recorded item.

Readers: P:`0093F9B0:498–503` and weathering `0633B760:638–648` consume these
specific target identities/mips. Alias all relevant views to their **one existing
native backing**; don't allocate similarly sized substitutes. Each mip producer
must finish before sampled reads of that mip; a clear or allocation alone does
not implement the selected item result. Preserve the conditional tail fullscreen
helper separately; there is no evidence that helper's output can be dropped.

## Resource, ordering, completion contract

* Record upload-write → shader-read dependencies for `[0,n*512)`, bins `[0,0x1002)`,
  flags `[0,0x30)`, proxy/index streams and native remap sidecar. Uninitialized
  depth-footer Y is never part of a shader read in the bounded consumers.
* Proxy shader storage → classification/lighting reads; selected shadow outputs
  → actual later consumers; graphics attachment/mipgen → sampled mip reads.
  Record actual shader stage/access and normalized overlap, not just retail
  bookkeeping `131/133` labels (S1 still treats those as order-only).
* Record commands into the existing frame-owned recording for the selected
  range. Retain resources, descriptor arrays, samplers, pipelines, ring slices
  and backing content pages through native completion. Scene/GI/RT dependencies
  include producer completion, not only an address. Queue divergence requires
  an actual queue dependency, not a label-ready boolean.
* Enabled GI/RT are required typed inputs. Base BVH4 versus Trinity BVH8 belongs
  to the selected scene service; do not accept a fallback CS282 on an enabled RT
  branch. Publish exact external service requirements to the parent; do not edit
  RT/native_geometry/native_post to fake their outputs from this card.

## Required authored fixtures / parent execution

Create CPU-plan/resource-contract tests and parent-run fixtures for exact stage
identities, PS343/344 footer UINT binding, CS124 +0x30 sidecar replacement while
+0x34 remains intact, present/absent native resource ordinal with unequal heap
numbers, all five sample/query uses, array-count bounds, N1 pipeline-cache key,
legacy/tiled both selected, six-vertex item chunks plus distinct prepass,
mipgen points, alias generations, GI/RT-required inputs, no-work versus commands,
full-plan admission before commands, and post-error lease retention. Compile
privately; **do not run tests, GPU/window, or the title**. Report actual external
hook signatures and parent commands, not a new successful-skip policy.
