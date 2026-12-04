# Weathering tiled generators: the engine contract and the native owners

Round 54, package p9. ELF VAs (PE RVA = VA + `0x10000`). Static evidence (Capstone over
`_decomp/ps5-retail/eboot.elf`); no title edge of any owner below is observed. Tools:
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

## Remaining cuts, in order

1. Reset thunk that reproduces `r14d` and `[rsp+0x60]` (or a cut at the stage compare), then
   `weathering_pass::record_reset` with `ResetInputs` from `[0B3F53A8]` (flags UAV), the two aliases,
   groups `((tx+7)>>3,(ty+7)>>3,64)`, vertex count 3.
2. Accumulate and classifier owners: pure-skip windows exist; their 14-binding ABIs
   (`target/shader-cache/r52/lower-report.tsv`, rows 3145 / 3146) need the r54-p5 binder.
3. The r54-p5 binder registered with `tiled_indirect::provider::register_binder` for the draw stages.
4. Mirror branch (`0633C3E5`, `0633C595`): `ClassifiedBranch::Mirror` exists; no orchestrator.
5. Witness: pixel extent equals the cbuffer extent; resolved flags binding format/extent.
