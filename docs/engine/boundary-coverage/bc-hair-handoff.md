# bc-hair (t_d4ff687f) handoff

Base: k/t_c2645562 (3ebac67a) + k/t_2f529bba (3e144a30, merged for the access declarations; the only
conflict was the export list of attach_ps5_arena.py, both groups kept).

## Owned (all entries replaced whole except 02499A20 and 03CF16F0)
| cut | ELF | export | native action |
|---|---|---|---|
| 03CF16F0 (earlier commit 9a314b86) | 03CF171D/03CF177A | none | null-ctx guards, stock label wait |
| select + dispatch | 08542770 | skylinevice_item_select_dispatch | 08542A00 stores/declares (access via bc-access bridge, modes 0x85/0x86), inlined technique select (`item_api::set_stage`), dispatch (groups,1,1) |
| triangle clip | 082043C0 | skylinevice_item_triangle_clip | `bind_inline(sem=[0D173B68], buf, 52*n, 52)`, select `g_VfxTriangleClipEffect`/technique `[0D173B60]`/pass dl, dispatch (1,1,n) |
| bind block | 085425C0 | skylinevice_item_bind_targets | declare item[+136],[+144]; class-1/2 binds of `[+144]`/`[+136]` at ids `[+54]`/`[+52]`; class-3 `[+50]` = item+72 CPU cell bound by pointer (`startup_compute_item::bind_cpu_constants`, new) |
| scalar writers | 001537B0, 00855100 | skylinevice_item_scalar_args | ctx != 0: stock replay; ctx == 0: user dwords of the lane record at `base + [stage+246]` (lane's last selected stage), clamped to `[[stage+264]+7]` |
| hair mip item | 02499A20 @0249A05D..0249A433 | skylinevice_hair_mip_item_region | per-mip context half: source declare, class-1/2 bind of mip record, 64-byte record from frame vars (contract t_74ef6494 s2) via `publish_constants`, stage `item[+0x1C8+8*variant]`, class-0 bind of dest view, dispatch (v149,v149,item+344). r15 (ctx) != 0 replays stock. Resume 0249A434 skips the stock ring-rollover block. |

Callers of 00090520 (the 64-byte publish) are served inline here, not through its own cut. 08542770/085425C0 are
also reached by UpdateProjDecalTrails 081571D0, so the decal trail items now enter the same record.

## Verification (compile-only / GPU-free)
* `cargo check --release -p skylinevice-arena-host --tests`: exit 0.
* attach_ps5_arena.py armed + `tools/boot/stage_audit.py <out> t_d4ff687f armed`: 2919 retarget rows, 0 ELF stock-byte mismatches, 0 unmapped, 0 staged mismatches, 0 window overlaps.
* `tests/sched/test_ps5_hair_compute_items.py --staged <armed>`, `test_ps5_hair_transfer_cuts.py`, `test_ps5_target_state_cuts.py`: ok.
* Not run (director): cargo test; census.

## Open / contradictions
1. Stage identity: the hair item stages (item+0x1C8..) and `g_VfxTriangleClipEffect` stages must be native effect stages
   (`native_compute_stage`), else the generic owner logs "compute-item stage not native" once and skips the dispatch.
   Nothing registers these effects yet (contract t_74ef6494 s8 item 1, unchanged).
2. Class-3 constants cell layout of `item+72` (+0x08 vec4 count, +0x18 data ptr) is taken from the 00090520 record cell
   [I]; empty cell => slot bound null, logged once.
3. Scalar writers with ctx == 0 always target the compute record: other (graphics) callers of 001537B0 reached with a null
   context would deposit dwords the next compute dispatch consumes; their own owners (drawable passes) must cut first.
4. The `ThirdFinishWeakCell` debug hooks (`sub_0`) inside the replaced regions are not replayed.
5. 025FE830 (no contract, census TBD) and 0406A280 (subsurface buffer upload; phase-job-2 row) are not part of this
   card's latest scope and remain stock.

## Director commands
`cargo test --release -p skylinevice-arena-host --lib startup_compute_item`, `cargo test --release -p sv-frame renderer_context`,
`py -3.12 -B tools/title-startup/tests/sched/test_ps5_hair_compute_items.py --staged <merged-armed.exe>`, merged stage audit, boundary census.
