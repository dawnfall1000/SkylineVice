# F12-rt-builds — RT acceleration-structure build family (static map)

Evidence: Zword CLI (`tools/zword/retail.py decompile`, output `target/zword/ps5-retail/<VA>.c`), Hex-Rays `target/pseudoc/06/063F4480.c`, wave-1 rows (`backwalk/producers.tsv`, `live-edges.tsv`, chunks L10/L21/L35/L36). The Zword MCP tool was not exposed to this worker; the CLI was used. Not all 12 functions were read in full: 032325E0, 063F4480, 0286E8C0, 02B90360, 0286E940 (header+head), 024635D0 (head) were decompiled; 063F6350 (10808 lines), 02B90380, and the 08F* PSR helpers rest on wave-1 rows and are marked "lead".

## Call chain (verified unless marked)
`011E6B30 RunRetailFrameRendererJob` -> `032325E0 RunRetailRendererFrameWithRtUpdate(rdi=phase flag, rsi)` [live 679 edges] ->
 - `063F6350 UpdateRetailRtSceneInstances(v109)` at 03232D4F, loop over the RT build-list array at `0BDB4720` (count `g_bdb4714`, stride 0x460, entries gated by `[+0xAC]|[+0x9C] != 0`) [live x263]. Sub-calls: GetRetailRtPlacementFadeParameters 063FECDB, PrepareRetailRtExpandedSceneGeometry 063FD4F5, AppendRetailRtSceneInstance 00193290 (x21+12+7+6 sites) (lead, from live-edges).
 - `063F4480 RecordRendererAccelerationStructureBuilds(ctx, ...)` at two sites: 03235DA5 (path `g_bdb7ab2 != 1`) and 0323677C (the other path, after label signal/wait). Zword 032325E0 lines 1284 and 1433.
 - Inside 063F4480 the builds go through the **wrapper-context vtable** (`*ctx`): +0x2E8 (slot 93) build, +0x2F8 (slot 95) finalize, +0x2E8 second build, +0x168 dispatch, +0x90/+0x98/+0xD8/+0x68/+0x88/+0x80 binds (seen in Zword 063F4480 lines ~130-440; offsets 0x2E8/0x2F8 at 063F5873/5894/58CC per existing r340 comment; +0x2F0 at 063F55BD). Slot 93 -> `0286E8C0 RecordPsrComputeContextBuildBatch(rdi)` : if `RetailFxdbExtendedStageGate==1` call `AcbWaitIdleAndInvalidateCaches(rdi[1]+0x121B0, 0x13)`, then tail-jump `0286E940` (Zword: `__jump_unrecovered(0x286e940)`). Slot 95 -> `02B90360 FinalizePsrComputeContextHeaders` = tail call `02B90380 FinalizePsrAcbBuildHeaders(rdi[1]+0x121B0)`. ACB = async-compute buffer at ctx+0x121B0.
 - `024635B0` (vtable table 17 entry, vslot +0x2F0 per PSR_CALLS) `RecordPsrComputeContextCompactCopy` -> `024635D0 RecordPsrAcbCompactRows(rdi,rsi,rdx,rcx,r8=count)`: early return if r8==0; ctx = rdi-0x121B0 bytes; builds per-row arrays on stack; -> `08F59A10 RecordPsrAcbBvhCompactCopy` (lead: catalog 345 header copy direct, 349 body copy ACB-indirect).

## 1. Producer / call site / gates
| Op | VA | Gate (global VA) | Live |
|---|---|---|---|
| frame RT update | 032325E0 | `rdi==0`: toggles `g_bdb7aa0 ^=1` and rebuilds per-frame lists; else full build path. RT update only when `g_rendererAccelerationBuildEnabled==1` (checked 032325E0 L516 and 063F4480 L474; global named g_rendererAccelerationBuildEnabled) | 316 samples |
| instance update | 063F6350 | per build-list entry non-empty | x263 |
| AS record | 063F4480 | `g_bdb7ae1==1` (extra binds), `g_bdca9c0` (ring size 0x10000 vs 0x6000 << g_bdb7ae1), `g_bdb7ae4` (one-shot flag set to 1 after first deformation build 063F55xx), `RetailRtInstanceDeformationCount` (deformation dispatch loop), `g_bdb7af0`/`g_bdb7af4` (bvh_skinning / _smh dispatch counts, groups `(n+0x3F)>>6`) | 12 live calls to `249EF50` @063F5C91 |
| build batch | 0286E940 (via 0286E8C0) | `RetailFxdbExtendedStageGate` (byte, wait-idle prelude), `PsrProgramsReady` (byte), `g_rtInstanceRingIndex` | 25 samples |
| finalize | 02B90380 | none seen | 56 samples |
All gate values "true in live run" are inferred from the sampled execution of the guarded code, not read directly (open fact O1).

## 2. Engine inputs
- 063F4480 args (SysV): rdi ctx wrapper (`v273/v308`, from per-thread slot `[fs:0]-0x28` -> table at `ctx+0x12110`), rsi/rdx/rcx/r8/r9/stack: geometry source pointer arrays (`*v72`, `*v74`, `*v76` = per-row source/dest/size arrays, count at rsp-0xE8), filled from rows (stride 0x10) with fields +0x30/+0x38/+0x40 and flag `+0x58 |= 0x4000` (marks row consumed). Fixed extra rows appended once (`g_bdb7d58/d68/de0/dd0`, `g_bdb7dB8..`) when `g_bdb7ae4==0`.
- Scratch: `g_rendererGpuScratchReservation` + constant `0x4000000` (64 MiB) passed with count to slot 0x2E8 (Zword L~440-445; Hex-Rays 1242: args `(srcs, dsts, flags, count, scratch, 0x4000000, 1)`).
- Frame globals: `RendererFrameEpoch` (label value), `g_bdb7aa8` (double-buffer index), `GeometryRotationEpoch`, `RetailRtPackedInstanceRows` (stride 0x44: `(idx<<6)+idx*4`), `RetailRtInstanceDeformationRows` (stride 0x10, +0x12E u16 row id), effects `g_BvhSkinningSmhEffect` (+0xC60 program table, +0xC68 technique words, +0xC70 pass table), `g_BillboardNobumpEffect`, `bvh_skinning@0BDB7CA8`, `bvh_skinning_smh@0BDB7CB0`, `instance_rotation_fixup@0BDB7CC8`, `billboard_nobump@0BF20EA8`.
- Rotating constant rows: `BindRetailInterfaceRotatingFrameConstantRows(ctx,0x33)` at entry; `SelectRetailCurrentRotatingBufferLane`.

## 3. GPU work
- Pre-build compute (stock engine effect dispatches via vtable +0x168): bvh_skinning (`g_bdb7af0` threads, groups (n+0x3F)>>6), bvh_skinning_smh (`g_bdb7af4`), instance_rotation_fixup/deformation per row (groups `(rowcount>>16 + 0x1F)>>5`), billboard_nobump geometry. All CPU-sized dispatches (counts are CPU globals).
- AS build: PSR "classic" format: BLAS via 08F515B0 (AABB bounds shader, ToolkitAcbWriteDataJob fence labels), 08F573A0 (catalog shader 141; direct and indirect grids over 120-byte rows), TLAS via 08F3AC10 (WriteData x16; classic vs Trinity qbvh branch 08F3E779/E793), replay 08F30930, capture kernel 08F2F7D0 (catalog 0). Shader ids 313 build / 327 refit (L10). Indirect arguments are ACB-written by earlier PSR kernels (producer: the same build kernels via AcbWriteData) — console-only, not reproducible; native Vulkan uses `vkCmdBuild...` from engine geometry instead. (leads)
- Ordering: ACB runs async compute; sync with graphics by labels: `plt_sceAgcCbReleaseMem(ctx,0x28,...,[g_bdb7b30+0x50], value=RendererFrameEpoch)` at 032368AB(3)/second at 0323677C+ and `AcbWaitRegMem(ctx+0x121B0, 0,5,0,[g_bdb7b30+0x50], RendererFrameEpoch, 0xFFFFFFFF, 0x190)` at 032366E1 [live 11] — ACB waits for graphics to reach epoch, builds, then second release signals. Already patched to sv-frame twins.

## 4. Outputs / consumers
BLAS/TLAS in compute-built BVH memory consumed by RT lighting/reflection/shadow passes later in the same frame and refit next frame; compacted BLAS (024635D0->08F59A10) replaces large BLAS after readback of compacted sizes (`g_rtCompactedBytesUsed` at 032325E0). Consumers' exact pass ids: not mapped here (open).

## 5. Existing coverage and native change
- `crates/sv-rt/src/startup_rt_build_seam.rs:11-19` `Recorder::{Compute=0x0286E940, Graphics=0x08536DA0}`, probe only ("No guest pointer dereferences"), CALL_RETURNS PE RVAs 0x06405879/0x064058D2 = return PCs in 063F4480 after the +0x2E8 calls.
- `tools/title-startup/installers/rt/attach_ps5_rt_scene_hooks.py:34-46`: ENTRIES hooks (stock entries 063F4480/063F6350), `PSR_CALLS` = {site4:0x2F0, BuildSeamCallers3:0x2E8, site6:0x2F8, BuildSeamCallers4:0x2E8}, PSR_VTABLES tables 16/17/18 entries 0246 35B0 etc (`retail-1.0-symbols.tsv:1837,2361-2363`).
- `crates/skylinevice-arena-host/src/sched/native_rt_scene.rs` is the scene handoff; `sv-rt/src/startup_rt_scene*.rs`, `startup_rt_bind.rs` own native build/refit/retirement.
- **Exact cut**: keep 032325E0 and 063F6350 as stock CPU (they only fill engine lists/instance rows; no console context needed except 023CC20 bookkeeping and the label ReleaseMem/AcbWaitRegMem, which are already sv-frame twins). Cut at the three vtable calls inside 063F4480 (`+0x2E8` x2 at 063F5873/063F58CC, `+0x2F8` at 063F5894, plus +0x2F0 compact at 063F55BD): native owner receives `(src ptr arrays, dst ptr arrays, flags, count, scratch)` plus engine instance rows and builds Vulkan BLAS/TLAS in sv-rt; slots 0286E8C0/02B90360/024635B0 return after publishing native completion (no PSR kernels run: ACB null in world). Refusal permitted only where the wrapper ctx `[fs:0]-0x28` is null and stock would call AGC imports (the +0x168/+0x90 binds and plt Acb*), per AGENTS.md (b).
- Pre-build compute dispatches (bvh_skinning, rotation fixup, billboard) belong to the compute-item owner `vkcore/startup_compute_item*.rs`; confirm they are not already covered before assigning (open).

## 6. Open facts (runtime)
- O1: values of `g_rendererAccelerationBuildEnabled`, `g_bdb7ae1`, `g_bdb7ae4`, `RetailFxdbExtendedStageGate`, `PsrProgramsReady`: `svtrace` `rtgates main:063F4480 g_bdb7ae1=main:0BDB7AE1 ...` read at entry of 063F4480.
- O2: argument values at the 0x2E8 calls (063F5873): rsi/rdx/rcx = array pointers, r8 count, r9 scratch, stack 0x4000000,1; read rdi..r9 and the stack at the call.
- O3: whether 0286E8C0 reaches 0286E940 (tail jump unrecovered): probe 0286E940 entry with return PC = after 063F5873.
- O4: BLAS/TLAS count and primitive/instance totals per frame; compaction size readback consumer of `g_rtCompactedBytesUsed`.
- O5: mapping of RT consumer passes (MV-xx/PO-xx) not derived.
