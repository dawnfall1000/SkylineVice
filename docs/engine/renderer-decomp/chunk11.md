# chunk11 narrative (2 functions)
Both functions are in grcore.context: 00300190 (ctx primitive) and 00301320 (per-item pass runner, 8.6 KB, the biggest AGC site in the renderer map: 40 sites).

## 00300190 EmitRetailInstancedIndexedDraw (observed)
- ABI: rdi=ctx (direct), esi=index count, edx=instance count, ecx=first index, r8d=UC register high dword.
- Flushes pending dirty (ctx+0x20 | +0x123B0) through FlushRetailPendingDrawState (dirty & 0xFFFFFF8FFFFF0F00) or sub_2EC680 (BindRetailShaderResourceTables), runs ctx+0x12220 (74144) callback under a +0x4000000 refcount on *(ctx+74008) when staged mask has bits 0x30000000000.
- Shadow writes: ctx+0x4905C num instances; ctx+0x49060 UC reg. Draw base address = *(ctx+74952)+0x18 + (first << byte[ctx+0x49064]); only when ctx+299112 & 0xE0000000.
- Already has a native owner: prologue patch -> sv-prim startup_reader_draws::instanced_index_entry. 19 call sites in 16 functions; Scaleform reaches it via vtable slot ctx+0x124C8.

## 00301320 RunRetailPassDrawIndirectAndDispatch_301320
Args: rdi=pass item P, esi=dispatch kind, rdx=group G, ecx=item index, r8b=last flag. Callers: 9 sites in ProcessSceneModelRenderBatches 00316860, 9 in DrawSceneBatchBeforeModelGeometryRun 00309B60, plus a tail-jump thunk in PrepareModelGeometrySelection 00312650. Loop shape (both callers): for each item i in G: gate by tls hook fs:[-2760], mask tests on item+60 and fs:[-4824]; if kind==4 run PrepareGeometryMeshletDispatch (result 16 = skip item); last = (next item's pass-type @+3344 differs) | (i+1==count); store i at fs:[-4800].
Structure:
1. Technique selection: kind + (bit39 of item+64's +8) (+8 if <=8) indexes 20-byte table at *P + 20*ctx[75218]; byte stored to fs:[-2372] (technique id) and r8 to fs:[-2371].
2. Subpass loop (count = high byte of the technique word, 24-byte state entries at (*P)[398]+24*idx, state objects (*P)[399]): computes the dirty mask between old/new state objects (+48/+56/+64/+72 pairs -> 0x1011/0x2022/0x4044/0x8088 pattern), applies 24-byte entry byte fields (+6..+10) to ctx shadows (+74268, +74382, +74264, +74280), then writes SH user data via WriteComputeScalarArguments or per-slot CbSetShRegisterRangeDirect from the SGPR shadow ctx+124584, using the per-stage tables at tech state +360/+376. Releases legacy storage slab refs (80-byte slab records, refcount at +32) as slots are overwritten.
3. If last-flag: sub_2CDFE0 (&fs-2728 pending record flush) and sub_300380 / sub_309760 (no AGC imports; sema waits) - end-of-segment resolution. Then the visibility tail: mode = xmmword_E3D1D30[lane byte fs:-324]:
   - 2: SetBaseIndirectArgs(0, root+0x18) with root = g_RetailVisibilityIndirectRootsByLane[AB1FA10[lane]]; DrawIndirect(32*n) when ctx+299112&0xE0000000 (8 dwords per indirect record).
   - 1: binds RetailVisibilityBufferLegacyEffect technique (selector RetailVisibilityBufferTechniqueSelector), bookkeeping id 133 for resource qword_E3D1DF8, writes 4-dword SH args, CbDispatch((n&0x7FFF)+63>>6,1,1) gated by ctx+124576&1. Mode 1 emits no DrawIndirect in the decompile (the DrawIndirect at lines 3509/3515 and 6335/6341 are the mode-2 branches).
   - else: nothing.
   Modes are written by SelectRetailVisibilityBufferTechnique 0411BC30 (the only writer). 
4. Rollover: three inlined DcbOutOfSpaceCallback bodies (CbNopGetSize, DcbCondExec, CbSetNop, CondExecPatchSetEnd, DcbJump(1,2), JumpPatchSetTarget) with command-segment pool spin (CommandSegmentPoolLock, usleep 1000) and KernelWaitSema on RendererWorkerSemaphoreHandles.
- sub_0 calls (~90) are null-guarded trace/profiler hooks (qword_A3E9CC0/DF0/DF8): no engine meaning.
- Clones: _9B250 and _2E2040 are same-shape pass runners in other modules (not in this chunk).

## Surprises / open questions
- There is no draw or dispatch for the geometry itself in this function: the DrawIndirect/Dispatch are the visibility-buffer tail. Where the model draws are emitted (likely sub_300380 callee tree / DrawModelGeometryRanges) must be mapped by other chunks.
- The mode semantics (1 vs 2) are inferred only from code shape; confirm with SelectRetailVisibilityBufferTechnique.
- Identity of UC register written by 00300190 (qword_ABD5B18) unknown.
- sub_300380, sub_309760, sub_2CDFE0 not analysed beyond import list.
