# bc-hair (t_d4ff687f) handoff

Base: k/t_74ef6494 (989b3eff) merged with k/t_e8cfeccb (a6f67c11); merge conflict in the export list of
attach_ps5_arena.py resolved by keeping both appended groups.

## Done: 03CF16F0 RolloverRetailCommandContextAndWaitForReceipt (hair callback 06F6DCEA)
`installers/sched/attach_ps5_hair_transfer_cuts.py` (no Rust export): two null-ctx guards. Site 1
03CF171D..03CF172A (store `[ctx+0x12124]=1`, `cmp [ctx+0xC],1`, `jne 03CF1753`): null ctx jumps to
03CF1753 (the stock `ctx+0xC != 1` arm: `rdi=[0E3BED00]`, `WaitForRendererStamp` = native frame-completion
reader); live ctx replays the three instructions. Site 2 03CF177A: reuses `build_guard` of
attach_ps5_regular_pixel_arm. `InitRetailTexturePixelAccessor` (CPU) and the `sub_3CF2900` follow-up run stock.
Verified: stage audit 2909 retarget rows, 0 ELF mismatches, 0 overlaps; `tests/sched/test_ps5_hair_transfer_cuts.py --staged`.

## NOT done: contradictions found (exact facts)
1. Item bodies deref the null ctx before `00920B80`. `08542770`, `02499A20`, `082043C0`, `085425C0` all load
   `ctx = [[fs:0]-0x28]` (null natively) and write/read `ctx+0x10`, `ctx+74136`, `ctx+0x20`, ... before
   reaching `00920B80`; t_74ef6494 contract section 0.3 ("no entry cut needed, stock builds ctx state")
   assumes a live ctx. Natively stock faults first. The census rows (plumbing-b-2/binds-2) asked for entry
   cuts with `rdi=item obj`; that is what is needed, but the entry cut has no place to put the "program +
   bindings + scalars + groups" state: `startup_compute_items::dispatch(image, ctx, groups)` reads
   `ctx+0x10` / `ctx+0x1E6A8` / `compute_descriptors(image, ctx, ...)` and has no ctx==0 path.
   Missing API: a native compute-item record keyed by `ContextKey::native(thread_context_id()+1)`
   (stage, technique cell, bind tables, user dwords) that `dispatch`/`serve` read when ctx==0.
2. CN-C scalar owner (001537B0 / 00855100): the stock body writes the mirror `ctx+0x1E6A8+4*(base+k)`
   (= `ctx+124584`), which is exactly what `serve()` reads (`CTX_COMPUTE_MIRROR`), but the stage `[ctx+16]`
   (limit via `[stage+264]`) is also ctx state; clamp exists on the read side only
   (`route.plan.stages[0].user.len()`). With ctx==0 there is no mirror: same missing API as (1)
   (`bind_tables::set_scalars(tables, Route::Compute, ...)` is ready; the owner of the tables and the
   reader hook in `serve()` are not).
3. 085425C0 same: entry has no TLS shim and a clean prologue, but its binds/bookkeeping target ctx tables
   (`ctx+0x39C0`, `0x5540`, `0x7080`) that `classify_slot` reads only for a live ctx; the native bind
   (`entries::bind_record`/`bind_inline_cpu` + `resource_access::declare(133)`) needs the same native
   item-record owner from (1).
4. 025FE830: census row is "TBD / needs design" (S6 entries.tsv:49 UNRESOLVED); 38 fs refs, 44 weak-cell
   hooks; no contract exists.
5. 00090520 (t_74ef6494) `publish`: `ensure!(ctx != 0, "null renderer context")` then STOCK replay, i.e. it
   also refuses for ctx==0 (so the hair 64-byte mip record cannot be published today).
Not started because each needs the director's decision on (1).
