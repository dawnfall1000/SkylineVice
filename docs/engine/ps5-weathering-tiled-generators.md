# Weathering tiled generators: the engine contract and the native owners

Round 54, package p9. ELF VAs (PE RVA = VA + `0x10000`). Static evidence (Capstone over
`_decomp/ps5-retail/eboot.elf`); the original mapping was static. See the MainView update below. Tools:
`tools/census/r54_p9_cut_liveness.py`, `tools/census/r53_g1_tiled_sites.py`.

## The chain (callback order of the Weathering world pass)

`0369E590 -> 0633B210` (wrapper: resource-state calls `0023F890` around the body) `-> 0633B760`
(driver). Reset runs earlier in the frame job `0315CB80`.

| stage | stock block | dispatch | stage / shader | groups |
| --- | --- | --- | --- | --- |
| reset | `0315DCFC .. 0315DED9` | `00920B80(r12, (tx+7)>>3, (ty+7)>>3, 0x40)` | CS 5-3148 `CS_ResetTiles`, 8x8 | z = 64 bins |
| accumulate | `0633AF55 .. 0633B0F3` (function `0633AA60`) | `00920B80` | CS 5-3145, 8x8 | |
| classifier | `0633BFE2 .. 0633C15A` | `00920B80(r14, [0B3F53E4], [0B3F53E8], 1)` | CS 5-3146, 16x16 (one group per tile) | tile counts |
| generator | `0633C8E8 .. 0633CA6A` | `00920B80(r14, (tx+7)>>3, (ty+7)>>3, 1)` after `byte [ctx+12124]=1` | CS 5-3147, 8x8 | |
| tiled draws | 64 calls `0633CCBC .. 0633D7DD` -> `0633D990` -> `0006B7D0(ctx,[0B3F53B8],bin*16)` | indirect draw | 128 pipelines VS 6954..6967 + PS 6978.. | see r53-g1 |

Each stock block selects its stage as `[effect+C60][[effect+C70 + 24*row + 5]]`, compares it against
`ctx+0x10` (dirty bits `0x1011 .. 0x8088`, `0x20000`), stores `ctx+0x12198`, binds view slots
(`ctx+0x40` T# table through `0092E0D0`; `ctx+0x39C0` pointer table; dirty bit in `ctx+0x20`) and
dispatches. The owned CPU effect object has no `+C60` stage objects, so the stock block can never
run for it.

## Producer: the tile-resource factory `041EA650` (C09 builder)

* `tiles = (extent + 31) >> 5` per axis (`041EAF43 .. 041EAFEB`); extent = frame base (`[r13+1F8]`,
  `[r13+1FC]`) x scale-table numerator / denominator (index `[r13+140]-1`, tables in `.rodata`).
  Stores `[0B3F53E4]`, `[0B3F53E8]` (`041EAFFC`, `041EB003`).
* C09 args root `041EB039` (`025D58D0`, 256 x 4 B) + alias `041EB067` (`0135DB40`) -> `[0B3F53B8]`,
  `[0B3F53C0]` (G3 bank sites; native).
* Tile-flags texture root `01BC6540` at `041EB0BD` (width tilesX, height tilesY, one mip) ->
  `[0B3F53A0]`; its view `01BC9780` at `041EB121` -> `[0B3F53A8]`. `attach_ps5_row180_c06c09` owns the
  `01BC6540` call (native texture root); the texfamily/textureview owners resolve the views.
* Tile list root `041EB161` (`tx*ty*64` x 4 B) + alias `041EB18F` -> `[0B3F53D0]`, `[0B3F53D8]`.

Only the tile counts survive the factory, but the generator's push constants are the pixel extents.
Window `041EAFBB` (`lea eax,[r12+0x1F]`, 5 bytes): `R14D = w + 31` (the `cmovns` of `041EAF57`),
`R12D = h`. In the PE `041EAFB2 mov rcx,fs:[0]` is rewritten to a jmp that resumes at `041EAFBB`.

## Slot reads of the generator block (what the native owner replaces)

| slot word | kind | value | owner view |
| --- | --- | --- | --- |
| `[0B3F53B2]` | `ctx+0x40` T# | `[[[0B3F53A0]+8]+0x28]` | tile flags, sampled (`0633C82A`) |
| `[0B3F53C8]` | `ctx+0x39C0` ptr | `[0B3F53C0]` | C09 args UAV alias (`0633C880`) |
| `[0B3F53E0]` | `ctx+0x39C0` ptr | `[0B3F53D8]` | tile list UAV alias (`0633C8BA`) |

Reset (`0315DC1C..0315DCC0`): `[0B3F53B0]` <- `[0B3F53A8]` (flags UAV), `[0B3F53C8]` <- `[0B3F53C0]`,
`[0B3F53E0]` <- `[0B3F53D8]`; vertex count dword at `09C7B9B0` = 3 (`0315DCEF`).

## Pure-skip proof (`r54_p9_cut_liveness.py`, `target/census/r54-p9-cut-liveness.tsv`)

A cut skips the stock block through its `call 00920B80` and resumes at the next byte. It is safe only
if nothing the skipped bytes would have written is read afterwards.

| window | start | join | callee-saved written | live after join | conflicts |
| --- | --- | --- | --- | --- | --- |
| generator | `0633C8E8` | `0633CA6F` | none | r14, rbx | none |
| classifier | `0633BFE2` | `0633C15F` | none | r13 r14 r15 rbp rbx | none |
| accumulate | `0633AF55` | `0633B0F8` | none | r12 r13 rbx | none |
| reset | `0315DCFC` | `0315DEDE` | r14, rbx | r12-r15, `[rsp+0x20/0x40/0x60]` | **r14, `[rsp+0x60]`** |

No branch from outside any window lands inside it. Reset is not a pure skip: `R14D` and
`[RSP+0x60]` carry the width/height (halved or full by the stage compare at `0315DE64`, then `+7`)
into `0315DF2D`.

## What is native now (r54-p9)

* `sched/startup_weathering_driver.rs` (child of `startup_row180_weathering3`): the pixel-extent capture
  (`skylinevice_weathering_extent`), the tile contract (`TileContract::derive`: tiles must equal
  `ceil(pixels/32)`, which `indirect_args::grid` proves), and the generator cut
  (`skylinevice_weathering_generator`): resolves the sampled flags view (R32_UINT, extent = tile counts),
  takes the C09 args alias and the list alias from the G3 registry, records
  `weathering_pass::record_generator_dispatch` (list barrier, dispatch, list-to-vertex barrier) in the
  active recording, publishes the `RecordedArgs` that `prim/startup_weathering_tiled_draw.rs` consumes,
  and stores the work byte `ctx+0x12124 = 1` like the stock block.
* `prim/startup_weathering_tiled_pipeline.rs`: the `PipelineProvider` for the 128 bank passes (registered
  when the weathering shaders are published). Needs the r54-p5 binder through `register_binder`.
* `installers/sched/attach_ps5_row180_weathering3.py`: generator cut thunk (resumes at `0633CA6F`) and
  extent window; `attach_ps5_arena.py` now installs `install_weathering_tiled_draw` (r53-g1 cut at
  `0006B7D0`).
* `ArgsReset` records are prebuilt at shader publication (`startup_weathering_pipeline::reset_args`).

## Round 55 (n3): reset thunk, compute owners, tiled binder

**Correction.** The reset window is not live on a stage compare. `R14D`/`[RSP+0x60]` at the join `0315DEDE` are
plain register arithmetic: `R14D = ((R14D >> EBX) >> 1) + 7` (`0315DD0F` shrx, `0315DE67`, `0315DEA2`) and
`[RSP+0x60] = (R9D >> 1) + 7` (`0315DE64`, `0315DE8F`, `0315DEA6`), with `R9D = width >> EBX` from `0315DCF7`
and `R14D` = height from `0315DCB7`, both before the window. The compare at `0315DD56` only sets `ctx+0x10`/`ctx+0x20`
(dirty bits) and `ctx+0x12198`; nothing after the join reads them for the owned effect (inference: no reader of
`ctx+0x12198` was searched outside this function). The window also holds `WriteComputeScalarArguments`
(`001537B0`, `{3,0,0,0}`) and `byte [ctx+0x12124] = 1`.

* **Reset cut** (`startup_weathering_driver::reset_cut`, installer cut at `0315DCFC`, join `0315DEDE`): resolves the flags
  UAV from `[0B3F53A8]`, the two G3 aliases, the prebuilt `ArgsReset`, `groups = ((tx+7)>>3, (ty+7)>>3, 64)`, then
  `weathering_pass::record_reset`; stores `ctx+0x12124 = 1`. The thunk then executes the six live-value instructions
  (`RESET_LIVE` in the installer) after `restore`, before jumping to the join.
* **Accumulate / classifier cuts** (`startup_weathering_compute.rs`; installer cuts at `0633AF55` ctx=RBX join `0633B0F8`,
  `0633BFE2` ctx=R14 join `0633C15F`): groups, pipeline (`startup_weathering_pipeline::compute`), the binder join
  ([`join_stages`] -> `startup_sv_binder::plan`, targets translated to the recipe pipeline's per-stage set layout), the
  descriptor set from the engine's own ctx slot tables (the stock ctx binds before the windows stay stock), push block, and
  `weathering_pass::record_compute_stage`. The owned cut resolves the selected native `+C60` stage using the mounted FXDB
  linker, records one compute dispatch if the live inputs validate, and never replays stock for an owned effect.
* **Tiled binder**: `startup_weathering_tiled_pipeline::register()` now registers `sv_binder` (same `join_stages`, VS+PS).
  Refuses typed on bank arrays, static samplers, a slot read by both stages (one target per key in `TiledBinding`), and
  user value dwords (`pass[+0x56]`).

### Mounted compute-stage contract (D6 static follow-up)

Joining the mounted Weathering FXDB (`r55_n1_pass_slots.py` decoder) to the validated r52 reflection gives:

| effect row | local CS selector → stage | side records (`metadata+0x58`) | table-0 fields read | table-1 fields read |
| --- | --- | --- | --- | --- |
| 0 | 1 → 5-3145 | `00 05 FF FF` | `A44 A48 B268` | `B0 B4 B8 D12 D16 D20 D24 D28 F32` |
| 3 | 2 → 5-3146 | `00 08 FF FF` | `A48 B152 B252 B340 B344 B348` | `A0 B2 B6 D10 F14 F15` |

The field suffix is the qword index within its table, **not** the engine context slot. Both compute layouts are
`00 02 FF FF FF FF FF 00 FF 00 FF 00`: `USER[0]` is table 0 and `USER[2]` is table 1; the global-bank byte
(`stage+0xF4`) is `FF`. Every reflected non-sampler path matched one raw entry of the correct class. This proves
the metadata source, not a live `ctx` witness. The n3 runtime uses n1 `native_compute_link(image, stage)` on the verified
registered stage to get *both* tables and the layout; it preserves `SlotKey.stage == 1`. Stock direct stores before
the cuts write `ctx+0x40`/`+0x39C0`/`+0x5540`. `0092E0D0` updates the side reference at `ctx+0xE780`, not the
view slot itself. n2's `+0x90` and `+0x168` hooks are separate paths and do not prove these direct dispatches.

Both stages have literal samplers at original shader bindings 12 and 13. The compute recipe set layouts own those samplers
and count them in descriptor pools. The join reports all missing sampler owners at the original set/binding, not shared
binder plan indices. Each compute cut resolves its 12 non-sampler descriptors in original binding order and retains the
pool, pipeline, and views through the recording fence. F32 (accumulate) / F14 (classifier), semantic `6719481A`, use the
native vertex shadow behind the engine's `0B3F4F20` shell; F15 (classifier), semantic `07487391`, uses the selected pending
`0x1e0` camera bytes. These read-only bytes are uploaded to frame-owned storage slices. A separate path verifies the
classifier binding 11 slot is the published C09 UAV, has single-mip `R32_UINT` atomic support, and resolves to the same
flag image the generator samples. The image tracker expresses clear → storage read/write → compute sample on an ordered
queue; it does not prove a title cross-queue join or a same-frame reset witness.

## Native MainView update, December 13

Job 82 records the reset. MV-06 enters accumulation at `0369F586` and the
frame pass at `0369F58B` after deferred ripple. The latter calls the driver
with argument 13 clear at `0633B5A8`. This selects the classifier and the C09
generator. The native job has no packed renderer context. The generator shares
the stock cut's dispatch and publication with the context byte write confined
to the cut. The classifier's depth alias is a direct view. The optional
dictionary samples use the black texture at `0BF0F0F8` here and `0E769EF0`
in accumulation.

world72zf recorded CS3145 with the projected 32 by 32 workgroups. Its two
frame buffers, vertex shadow, four sampled images and five storage images
passed the live binder. Immutable mounted samples retain their leases and
read-only layout. Mutable resources follow the frame tracker. The dispatch
has no submission or completion witness yet.

world72zh cleared water prewarm (26 pipelines), then classified five of twelve
resource bindings as usable. The shader extracted from main 5-3146 has FNV-1a
`201f27ea84a5af59`. At offsets 158 and 16C it loads descriptors from USER[0]
at 7E0 and 4C0. Offsets 184, 190 and 19C load texels, then 1B8 through 1C8
combine the bits and compare unsigned. Bindings 4 and 5 therefore require
integer lowering for the observed R16_UINT views. Binding 7 selects the
floating depth plane of D32_SFLOAT_S8_UINT. Reject a combined or stencil view.
The remaining failures were B488 and B447 without inherited images and B1238
and B1239 with null descriptor words.

world72zi accepted ten bindings. Both side-record textures use live keyed
wrappers. The sampled view comes from the registered image generation after
checking the wrapper, backing, inline record, shape, aspect and sampled usage.
The two remaining slots were inherited. The [canonical names](boundary-coverage/world72zj-names.tsv)
and [reopen checks](boundary-coverage/world72zj-verify.tsv) cover both producers.

| Mounted slot | Semantic | Selection before packing |
| --- | --- | --- |
| B488 | C5967399 | 0092A509 selects the texture at wrapper 0D6FFDE0 +8 or transparent black 0E77D1F8 when the wrapper is absent. A null child stays null. |
| B447 | 759CFE6F | 00932074 selects water grid 0BF69330 +8 for mode 1, bit 0 set and threshold below 1.0. JBE after VUCOMISS also selects 0E3D1C40 for NaN. |

Native tile generation checks the full frame key from the job 82 reset, flag
image, both buffer generations and slices, and pixel and tile extents. A reset
from another command slot can share the same local generation number.

world72zj recorded CS3145, CS3146 and CS3147 in normal startup after the job
82 reset. The generator published C09 arguments. The next pass stopped on a
missing RT scene before submission. The 64 indirect draws remain unwired.

## Remaining cuts, in order

1. Witness both selected dispatches against the real title context, including the native views, submission order and
   classifier-to-generator visibility through submission and completion.
2. Separately, tiled graphics still needs bank/array and value ownership and a shared-set layout (or multi-target
   `TiledBinding`) for slots read by both stages. A native pass handle must use n1 metadata, not a `+0x50` read.
3. Mirror branch (`0633C3E5`, `0633C595`): `ClassifiedBranch::Mirror` exists; no orchestrator.
4. Witness: reset values above; pixel extent equals the cbuffer extent; resolved flags binding format/extent.
