# Selected post/output diagnosis — t_c31c3a1a

Base: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`, clean fast-forward, no legacy mirror imported.
This directory is a **static implementation contract**, not an installed post recorder or a
rendered-world witness. Read `blur.md`, `output-routing.md`, `exposure-join.md`, `interface.md`, then `data/`.
`blocking-frontiers.tsv` is the explicit selected-branch admission gate. `authority-delta.tsv`
publishes eight replacements for the parent authority (not applied outside scope); `names-queue.tsv`
is a comment/name queue, not a claim that canonical IDA was modified. `review.md` states review limits.
Raw local analysis inputs/results are in this worktree's `target/post-diagnosis`.
The parent must apply the published shared-file corrections; this card changes no installer,
composition, target registry, lighting, geometry or temporal production module.

## Important corrections to the inherited diagnosis

1. `062A1300`'s raw second argument is **not the switch label shown in the bulk pseudo-C**.
   Raw RSI=0 is the general blur/pyramid path; RSI=1/2 are directional/radial; RSI=3/4 are
   circular/sharpen. The old `tuple.rs` model's raw0→prepass9 mapping is wrong.
   Original `062A1A04`, `062A21C3..D5`, the two rel32 tables and the constructor prove this.
2. Not every blur draw swaps the caller tuple. Raw0 kernel3/4 deliberately draw into D without
   a final swap; pyramid analysis/synthesis has many draws and at most one final swap, selected
   by bit8 of the **upper dword** at params+10. Raw0 may perform no main draw at all.
   Preserve an optional prepass's already-committed swap when a later operation refuses.
3. Blur's configuration index, technique ordinal and relative recipe are different integers.
   Example config1 = Directional, catalogue selector0, relative0, PS25; config2 = Radial,
   selector5, relative0, PS30. `data/blur-configs.tsv` joins each constructor immediate to the
   exact local FXDB technique and stage; do not use config index as catalogue selector.
4. `062BB670` (old `RecordPostFxTonemapOverlay`) is **a 64-byte CPU constant producer and easing
   texture binder**, not a draw or dispatch. Its entire body has no GPU writer call. This occurs
   at PO16 rows91/98, PO18 row104 and PO25 row175. A registration named “tonemap overlay” does not
   initialize any image. The actual composites/LUT/phase-list work must be recorded separately.
5. PO27 `03857016` is **avgLuminanceCompute**, not postfx: BF03728 is the luminance-owner base;
   BF037B8=owner+90 effect and BF037C0=owner+98 selector. Creator path:
   `03864E14 ->03868C30 ->01BC5CB0`. Selected relative15/16/17 map to CS48/49/50.
   CS48/49 write a storage buffer, not the presentation colour; CS50 additionally writes an image.
6. `012DE6D0 ->012DE850 ->0197AF70 ->0197B3A0` **does issue a draw**, despite the intermediate
   name “BuildMenuPostfxConstantsAndBindings”: `0197B3A0` calls DrawAuto(count3, first3).
   This is a real missing final raster producer, not CPU binding bookkeeping.
7. BF0BFB0 gets **four descriptor-index bytes**, not image pixels. Its logical buffer extent is
   **one element × four-byte stride = four bytes**, not264 bytes: original02992E49 sets R8D=108h
   (resource flags);014C9990 stores count/stride at+8/+C and multiplies them (pseudo-C164..188).
   The inherited “264B buffer” row mistook flags for size. Its other direct reference
   at `064DAA70:6468` is **destruction**, not a shader consumer. E76B398 is a different index
   (the buffer descriptor index, /16) exported by getter `08CF62E0`; the four-byte payload is
   the selected image descriptor index (/32). Keep both console values out of the native ABI.

## Missing selected producers, not merely four recorder registrations

PO grouping is an implementation partition, not a stock basic-block boundary. The exact
call-site ordering remains the baseline `passlist_post_03837D00.tsv`; branch paths, including
out-of-line tails, are in the original-ELF CFG receipt. `RefuseOutput` should remain until the
selected obligations are supplied, but its text claiming composition *samples the post colour*
is wrong on the ordinary path: it loads/blends into that colour while sampling independent UI.

| Partition | Actual producer obligations | Inputs and outputs / source evidence |
|---|---|---|
| PO16 rows90..98 | CPU frame/overlay constants; gated phase-list execution; postfx_lut embedded bakes; up to nine per-layer LUT bakes; layer composite; displacement-composite inputs | `03847EDF..03848397`; `062BB670`; `06479FE0`; `01FED3A0` is postfx_lut, not exposure; `06492830`; `064939E0`. Layer composite uses BF0F200, not selected-primary. |
| PO20 row113 | DepthUpscale compute, postfx technique6E413D11 relative18, local catalogue CS935/workgroup8x8x1 | `0384B37C..0384B53D`. This is a depth-image operation, not a final colour pass. Actual reflected output has emitted read+write; see initialization section. |
| PO20 rows114..119/121 | Selected current-target drawing, native IM/rectangle routes and general blur continuation | Working target R12 selected at `0384B640/6AB`; `06463960` arg2 is destination; `064A9C80` arg1 is destination and arg2 source, im/blit_draw hashAFFD2FC6. Late blur `03858C7F/03859A27` mutates the *scene* tuple, not staging tuple. |
| PO20 row120 | CPU semantic image publication replacing descriptor-index transfer | `0384BF6F..0384C07B`: 4-byte buffer transfer only. Never count as a colour write or invent a native heap-index shim. |
| PO20 row122 | Optional fullscreen route `0646CA00` | Inputs1/2 are BF6DF20/BF6DF30 backings; **arg4** is selected colour destination. Requires selected row's rectangle and actual target. |
| PO21..24 dependencies | Legacy temporal/sharpen draw, composite, displacement/mosaic, blurred edges/sight and general blur; tuple mutation | These sit between PO20 and PO25. A PO25 recorder cannot ignore them when their title predicates select work. `output-routing.md` describes staging seed, mutation and final normalization. |
| PO25 rows167..171 | Gated composite, displacement-composite, pyramid preparation/execution and raw0 blur | `06493D50` takes source arg4 and fallback/output arg5; its target branch depends on rect arg6. BF0E1D0 and BF0F208 remain independent. |
| PO25 rows172..180 | Two LUT bakes, layer composite ordinal2, constant-only overlay producer, composite compute, actual postfx relative29 raster, displacement, final layer composite and mosaic | `03853183..0385356D`; tuple source `G ?: A`; D selected separately; BF0F208 has key11403427 and engine format1A. At `03853463` source=A backing, destination=D; swap follows. |
| PO26/final-normalization dependency | Actual scene/selected-output join, copy/dither or TAA2 resolve; optional radar/movie overlays | `03855EAB..03856948`; see exact destination table. This is not contained entirely in the four RefuseOutput spans. |
| PO27 rows194/195 | Actual raster via0197AF70/0197B3A0: postfx relative26 for menu/scaled-source route and relative25 ordinary copy route | Destination may be BF0F0F0 or saved selected-primary, depending on branch. Never treat the two calls as opposite directions of one image copy. |
| PO27 row196 | Luminance/lux feedback compute relative15/16/17; actual completion/lifecycle join comes from temporal/exposure sibling | `03856B22..03857016`; direct temporal mode6 chooses15, modes>=2 other than6 choose16, mode5 chooses17. Capability/out-of-line selector logic must be evaluated, not replaced by a loading sample. |
| PO27 row197 | Selected footage composite; optional secondary clear | `03857754 ->062BBE30`; secondary E7BBB68[index] selected/cleared separately at03857473; primary is not replaced by secondary in every branch. |

### PO16 phase-list seam (parent-facing, not another fake fullscreen shader)

`06479FE0` gates on scheduler row+25C1==1, consumes the passed scene source, copies the active
1840-byte camera, applies/activates that camera, and creates a native-equivalent list-filter scope.
It invokes `000AF2A0` over the selected buffered D4B61A8 row (`338*bufferIndex+130`, per-view
entry6*owner+0C+2, list+1320) twice: first with the passed source as colour target, then with
RetailRow179C62DisplayRootBank+18 as colour target. Callback06479FC0 accepts only entry+138==25
and entry+6C4 bit40; callback0648E750 is the established scissor-transition callback.
The chosen pass/geometry/shader identities come from these actual list entries, not one fixed
“phase compute” shader. Reuse the native list/material/item service and its CPU lifetime fence.
The post owner must receive an explicit leased prepared-list recording service; do not call the
stock AF2A0/renderer context. Preserve camera restoration and original gate-false no-work behavior.
Evidence: `06479FE0.c:113,200..222,253..345,378..450`, callback bodies; parent shared delta in interface.md.

## Shader/access evidence and limitations

Fresh local read: F:/GTAVIPS5/shaders.rpf base member40000, SGD5 size0E900DBF,
SHA256 `e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9`.
Init memberE980000 size1A433C is decoded separately (im/blit_draw and postfx_footage);
SHA256 `2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1`. These are the **1.0 reference
members paired with the original ELF**, not an assertion about a live1.002 mount/readiness identity.
The mounted native caller must use current readiness and verify the corresponding hash/stage join.

A privately rebuilt coherent `sv-shader --features fxdb` analyzer processed522 unique post-family
   stages from both members:341 lowered and passed spirv-val(vulkan1.3);181 failed explicitly.
No GPU, interpreter, test suite, window or title was executed. `metadata-receipt.json` lists all
failures; a successful process exit does not hide failed shader rows. The inventory includes
all variants of the selected families, not a claim that every one is selected in one world frame.

`stage-contracts.tsv` carries exact effect/selector/hash/relative/stage/reflection, and
`semantic-routes.tsv` joins side-record hashes to USER ResourcePaths. These are declarations plus
lowered descriptor accesses, not automatically valid live resources. `spirv-accesses.tsv` independently
classifies emitted descriptor read/write/query operations using the SDK grammar and pointer/image
provenance; it does not confuse numeric literals with IDs. Accesses are static potential operations;
path-sensitive full coverage, partial stores, precise buffer ranges, and actual owner attestation
remain recorder responsibilities. Never call declaration-only keys live just because a side exists.

Known selected-format obligations:
- Blur inputs: tuple sampled CA9160AC, optional params+A8=0E3738BB, params+B0=B91F838F,
  easing EA2C7FD4, temporal reference97539DDB; constant0C22B4DD is160 bytes. Pyramid has
  additional source/mask banks and a separate64-byte per-level constant39C1323B.
- CS935: USER2+0 sampled depth, +20 storage image, USER2[+40]+0 constants; emitted image
  read+write must not be described as a write-only full initialization. Preserve the actual depth
  producer/format and determine whether format-specialized lowering can eliminate preservation reads.
- CS48: sampled USER2+10; constant USER2[+80]+0; output buffer USER2+50 writes four u32 words
  at elements0..3, guarded by array length>3. CS49 also reads previous buffer USER2+0. CS50 adds
  sampled USER2+30 and storage image USER2+60. All dispatch1x1x1. These are separate from post colour.
- postfx25/26: PS1913/1914 sample USER2+0, different baked linear/point samplers; destination
  comes from the actual colour bind, not a shader resource. postfx32=PS1920 is the format-specific
  dithering copy and has additional array/constant dependencies. postfx29=PS1917 is late composite.

## Remaining blocking frontiers (never misreported as runtime success)

These are specific static/implementation work, not user architecture decisions:
1. The raw0 pyramid scalar/constant instruction recipe and bank creators are recovered in blur.md.
   B-BLUR-MASK specifically blocks first0/end1 with a live mask-pyramid shader: slot1AC has no
   in-call producer while lowered PS44 still samples it. Do not invent a default binding. The native
   encoder and leased lifetime publications are implementation work, not installed by this card.
2. Selected world phase-list snapshots and their material/shader/lifetime proofs are a parent shared
   producer delta. The callback/list cut is identified above; a fixed replacement shader is wrong.
3. If selected, Blur PS26/27/30/31 still fail the coherent Wave64 lowerer (exact op/site in receipt).
   This is a native shader-transformer implementation dependency, not permission to skip the branch.
   All181 failures are individually listed; do not promote unselected inventory failures to
   mandatory frame work or use success on341 stages to hide a selected failure.
4. Current-mount readiness/resources, partial-write initialization, true completion and resize/reload
   invalidation must be supplied through interface.md. This static card cannot manufacture an actual
   world gate or an executed GPU witness. The expanded catalogue also identifies postfx_footage as a required raster family, not postfx;
   selected recipes fail lowering and remain B-FOOTAGE blocking. See exposure-join.md.
   The temporal/exposure sibling owns the resident history
   and luminance feedback lifecycle; both implementations consume one explicit frame contract.

No new final compositor, independent target registry, invented target/heap token, forced-off feature,
or replay of the missing console context is proposed. Existing ordinary target adoption and overlay
LOAD/STORE are mandatory invariants, not missing code to replace.
