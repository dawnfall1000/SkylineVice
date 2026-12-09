# Inlined console-code families: signatures

Tags: **[R]** read from code (ELF disassembly by `scan.py`/capstone, pseudo-C, docs cited), **[I]** inferred. Addresses are ELF VA (PE RVA = +0x10000). Generated tables: `copies.tsv` (one row per copy, 3,505 rows), `totals.tsv`, `residual.tsv`, `residual_by_func.tsv`. All numbers below come from `py -3.12 -I scan.py` (about 11 s).

`ctx` = per-thread console context (`[fs:0]-0x28`). Fields used: DCB writer sub-object at `ctx+0x12610` (75280); ACB sub-object at `ctx+0x121C0`.

## Family map and nesting

```
F2 compute/ctx state flush + CbDispatch tail   (8 flush+dispatch copies, 3 flush-only)
 |- F3a/F3b SH user-data range writes           (inside the flush; 42 pairs + 107 singletons in flush-bearing functions)
 |- F4b + F4c  per-lane legacy-record republish (exactly 2 per F2 flush+dispatch copy)  [R scan: 7/7 exact]
 |    `- F1 rollover (reserve-failure branch target)   exactly 3 F1 per F2 copy (2 under F4b/F4c, 1 under the SRT tail) [R scan]
F4a transient constant record publish (00090520 / 000B4DF0 bodies; also ACB twins)  - contains 1 F1/F1b
F5 bookkeeping bracket: mov byte [ctx+0x12124],1 ; ... ; call 0023F890             - independent, 3,112 sites
F1b ACB rollover (same shape as F1 on ctx+0x121C0 with Acb*/Async* imports)         - 10 copies
F3c draw-packet tails                                                              - 51 groups, region not delimited yet
```
[R] nesting counts from `scan.py` (copies.tsv, F2 windows `entry..exit`; e.g. 000B55E0 has F2 `000B5D86..000B764A` holding F4 x2 and F1 x3; 000500F0, 000F22A0 x2, 001236D0, 0014D220, 002E2040, 02E33470 identical).

---

## F1 command-segment rollover (DCB)

**Reference [R]**: `DcbOutOfSpaceCallback 001399A0..00139F15` (disassembly `scratch/cb.dis`), same sequence as `RolloverDcbCommandSegment 0013AA30` and inlined in `00090520` (pc:115-345) and in every reserve idiom.

### Canonical skeleton (reference offsets) [R]
Block R0, test: `dwords_written = ([ctx+0x12620] - [ctx+0x12610]) >> 2`; nonzero -> close path.
Block R1, close current segment (entry of console-only work):
1. `cmp qword [ctx+0x12670],0` (CondExec predicate); if set: `SetNop` when `[ctx+0x12620] == [ctx+0x12678] + DcbCondExecPacketSize` else `CondExecPatchSetEnd`. (cold block, `jne` out of line)
2. `mov dword [ctx+0x12640],0` <- the signature store (`0x30` relative to the DCB sub-object in the variant that works on the sub-object pointer)
3. `DcbJump(dcb, 1, 2, 0, 0)` with `mov esi,1; mov edx,2; xor ecx,ecx; xor r8d,r8d`
4. `if (words_written) { if [ctx+0x12660]: JumpPatchSetTarget(prev, 2, segStart) else { rec=[ctx+0x12658]; rec->addr=segStart; rec->dwords=n }; [ctx+0x12660] = segStart + n*4 - DcbJumpPacketSize }`
5. `[ctx+0x12610..0x12620]=0 (vmovups xmm)`, `[ctx+0x12630]=CommandBufferOverflowDefaultCallback`, `[ctx+0x12638]=0`, `[ctx+0x12640]=0`, `jmp R2`.
Block R2, release the old segment record: `if [ctx+0x12650]: dec dword [rec+0x20]; if zero -> append rec to the release list ([ctx+0x12180] tail, [ctx+0x12188]++, rec+0x40=0)`; `[ctx+0x12650]=0`.
Block R3, acquire the next segment: credit word `[ctx+0x12118]` (byte0 produced, byte1 limit, bit 25 flag) wait loop (`CommandSegmentPoolLock` lock/unlock = PLT 0x1050/0x1000, `IsRendererStampComplete` = ELF 0x70, `sceKernelUsleep` 0x8F670E0, `sceKernelWaitSema` 0x8F675F0 on `RendererWorkerSemaphoreHandles[[fs:0]-0x144]`, `lock cmpxchg` on `RetiredConsoleSubmissionAccounting 0E6B6668`), list removal of the chosen free record (`rec+0x40=ctx`, `rec+0x24++`), `AcquireDcbCommandSegment`-like body: `CbNopGetSize(((u16)G1+(u16)G2+...+3)>>2 + 1)` (the sum of six `u16` size globals), 128-byte align.
Block R4, publish new segment: `rec+0x18=-2; rec+0x20=1; [ctx+0x12178] list tail += rec+0x30; [ctx+0x12650]=rec; [ctx+0x12610]=[ctx+0x12620]=base; [ctx+0x12618]=[ctx+0x12628]=end; [ctx+0x12630]=DcbOutOfSpaceCallback(001399A0 ELF VA); [ctx+0x12638]=ctx; [ctx+0x12640]=DcbJumpPacketSize>>2; if byte [ctx+0x12668]==1: =0; if [ctx+0x12670]: [ctx+0x12678]=DcbCondExec(dcb, pred, 0)`.
Exit M: the join after the `test [ctx+0x12670]; je M` skip (cookie check/`ret` in the reference; in an inlined copy the code that resumes the reserve idiom).

### What varies between copies [R scan, 106 F1 copies, 35 functions]
- **Registers**: ctx register is not fixed. At entry the first ctx-field access uses rdi 13, r12 29, r14 25, rbx 14, r15 11, rcx 7, r13 2, rdx 1, none 4. Live-in set always contains {rcx, rsi, r8} + a few of {r12..r15, rdi, rbx}: these are the reserve idiom's `size`, `sizeof`, saved-slot values (e.g. `r9`=size, `r8`=slot pointer in 000B55E0 `000B6297..000B62C4`). The scanner prints `ctx=<reg> livein=<regs>` per copy.
- **Spills**: ctx and the DCB pointer are often reloaded from stack slots (`[rbp-0x14f0]` = ctx, `[rbp-0x1500]` = `ctx+0x12610` in 000B55E0), so the thunk must not assume a register holds ctx.
- **Layout**: 1,261..1,557 bytes (avg 1,416) in 3..15 runs (median 12): cold blocks (the PatchSetEnd/SetNop pair at the end of the function), wait loops and the close path are placed away from the fall-through. The reference is 1,397 bytes.
- **Interleaving**: the compiler hoists spills (`mov [rbp-0x1550],r9`) and the reserve test into the first block; the first instruction that only exists for console work is the branch **target** of the reserve-failure test.
- **Scheduling variants**: reference tests `shr rax,2; test eax,eax`; inlined copies use `movabs rcx,0x3fffffffc; test rax,rcx` (b63d5); the load of `[ctx+0x12650]` precedes/follows the `ctx+0x12118` load. Do not match on bytes.
- **ACB twin F1b** [R]: same shape on the ACB sub-object (`mov dword [ctx+0x121E0],0` instead of `[ctx+0x12640]`), imports `CbNopGetSize, AcbCondExec, AcbJump, JumpPatchSetTarget_0300, AsyncCondExecPatchSetEnd, SetNop`; 10 copies in 9 functions; its `AcbJump`/`AcbCondExec` sites are already patched individually (`agc:2` in `copies.tsv`).

### Signature used by `scan.py` [R, on decoded instructions]
1. A call/jmp to the `DcbJump` PLT in a function (anchor); 2. walking predecessors (depth <= 6) there is `mov dword ptr [X+disp], 0` with `disp in {0x12640, 0x30}` (ACB: `0x121E0`) = close block B_close; 3. entry H = `idom(B_close)` (the block whose conditional branch chooses close vs not; in 000B55E0: `000B63B0`, `jne 0xb66ae` at `000B63D8`); 4. nearest `DcbCondExec` call reachable from the DcbJump block, M = the target of the `je` skip in its predecessor; 5. region = blocks reachable from H without entering M; accept `exact` iff it holds exactly one each of the six imports. Anchors that fail step 2 are local (non-ctx) command buffers (F6, see residual).

### Entry, exits, inputs, CPU state left behind
- **Entry**: H start; exactly one external branch reaches H in every copy (115/115): the reserve-failure test of the enclosing F4 body: `cmp r15,rax; jl H` at `000B62BE` and `je H` at `000B62D1` (`r15 = ([ctx+0x12628]-size) & ~0xF`, `rax = [ctx+0x12620]+4*[ctx+0x12640]`) [R b6.dis].
- **Exit**: one edge, to M (105 copies); the single partial copy (`002546E0`, anchor `00255436`) has no DcbCondExec (a different shape, listed).
- **Engine-meaning inputs**: none. F1 has no engine meaning by design [R: chunk06].
- **State stock reads after the copy** [R]: `[ctx+0x12628]` (the stock epilogue does `sub r15,r9; and r15,-16; mov [ctx+0x12628],r15` at `000B6692..000B6699`, then `memcpy(r15,...)`), `[ctx+0x12620]`, `[ctx+0x12640]` (reserve test), `[ctx+0x12610..0x12618]`, the 80-byte segment records at `RendererLegacyStorageBaseInput+1` index `(addr-base)/CommandSegmentSize*80` (`+0x20` refcount, bumped by the F4 body right after: `inc dword [rcx+rax+0x20]`), `[ctx+0x12178/0x12180/0x12188]` list tails, `[ctx+0x12118]` credit word, `[ctx+0x12650]`. A native owner that makes F1 "nothing" must still leave a non-null top-down arena in `[ctx+0x12620..0x12628]` and a valid segment record index for the refcount increment, **or** the F4 parent must be replaced as a whole (see report).
- **Registers clobbered by the region** [R scan]: every copy writes rax, rcx, rdx, rsi, rdi, r8; the callee-saved registers are written inside the region in most copies (r12 89, r13 89, r14 92, r15 89, rbx 87 of 106): stock code after M reads some of them (e.g. `mov r9,[rbp-0x1550]` reloads at `000B667D`, `r13`/`r12` swap at `000B62C4`/`000B62EF`). A thunk must save/restore or reproduce them (see report).

References: `scan.py` rows `F1-*` in `copies.tsv` (e.g. `F1-0062 000B55E0 entry 000B66AE`: H block, `reserve-branch=000B63D8`).

---

## F2 compute / ctx state flush + CbDispatch tail

**Reference [R]**: `002E08E0` (pseudo-C `target/pseudoc/00/002E08E0.c`), `00920B80` (flush + `CbDispatch if ctx+0x1E6A0&1`), `000AF2A0`; inline in 000B55E0, 000500F0, 000F22A0 x2, 001236D0, 0014D220, 002E2040, 02E33470, 0009B250 and 00301320 (flush-only).

### Skeleton [R 002E08E0 pc:60-339, confirmed in 0014D220 `00150C50..00150E10`]
1. `n=[ctx+0x1E690]` (deferred-operation count 124560); if n: `SortRetailDeferredOperationRecords(ctx+0x12690, ctx+0x12690+24n, n)` (ELF 0x250B00), group by `rec[0]>>30`, `ProcessDeferredRendererOperations(ctx+0x12610, ptr, cnt)` (ELF 0x227E0) per group; `[ctx+0x1E690]=0; [ctx+0x1E698]=0`.
2. Dirty merge: `d=[ctx+0x20]; [ctx+0x20]=0; [ctx+0x123B0] |= d; v=[ctx+0x123B8] | d; [ctx+0x123B8]=0`.
3. `if v & 0x20000` (`bt r,0x11`): `p=[ctx+0x10]` (current state), `s=[p+0x100]`, `[ctx+0x18]=p`, `DcbSetShRegistersIndirect(ctx+0x12610, [s+0x20], byte [s+0x5c])`, `v |= 0x700000F0FF`, `[ctx+0x1E6A0] = dword [[s+0x28]+0x10]`.
4. Lane loop (0..3 and the 248/249/250/251 ranges): resolve user-data slot pointers (`ResolveResourcePointersWithNullFallback`), release the old legacy block (`dec dword [seg+0x20]`, free-list append at `ctx+0x12180`), store pointer into `[ctx+0x1E6A8+8*(slot>>1)]`, `vpminud` slot-valid words into `[ctx+0x1E728]` (ymm) and `[ctx+0x1E748]`, per-lane `[ctx+0x1E6E8+8*...]` block pointers, publish bodies (F4b/F4c, each with an F1).
5. `if v & 0x700000F0FF: EmitShUserDataRangeFromShadow(ctx+0x12610, 0, [[ctx+0x10]+264])` = `CbSetShRegisterRangeDirect` (F3).
6. Tail: `if [ctx+0x1E6A0] & 1: CbDispatch(ctx+0x12610, 1, 1, 1)`.

### Entry / exit / inputs [R scan, 7 exact, 4 partial]
- **Entry**: block containing the load of `[ctx+0x1E690]` (`mov ebx,[r13+0x1e690]` at `00150C6E` in 0014D220; block start `00150C67`). Preceded by a cheap gate `test r14,r14; je join` on `[ctx+0x123B8]` (`00150C5E`): the gate and the join are stock CPU, keep them.
- **Exit**: the instruction after the `CbDispatch` call whose predecessor window reads `[ctx+0x1E6A0]` (`000B764A` in 000B55E0, `001524FE` in 0014D220). Flush-only copies (0009B250 x2, 00301320) have no dispatch and are `partial`; 002E2040 has no readable defer-count and is `partial`.
- **Engine meaning at entry**: ctx (`r12/r13/r15/rdi/rbx` by copy, a spilled `[rbp-...]` in the large copies), the current state object `[ctx+0x10]` (shader/technique, `+0x100` stage object with the shader at `+0x20`), the dirty mask `[ctx+0x20]`, group counts are the immediate (1,1,1) in 000B55E0 [R doc c25 §c.3]; the other seven were not read for their counts [I: same].
- **CPU state left for stock** [R]: `[ctx+0x20]=0`, `[ctx+0x123B0]` accumulated, `[ctx+0x123B8]=0`, `[ctx+0x18]=[ctx+0x10]`, `[ctx+0x1E6A0]` (flag word, also read by the next dispatch), `[ctx+0x1E690]=0`, `[ctx+0x1E698]=0`, slot pointer tables `[ctx+0x1E6A8..]`, `[ctx+0x1E6E8..]` (legacy block refs), slot-valid ymm `[ctx+0x1E728]` and min `[ctx+0x1E748]`, user-data dwords at `[ctx+0x1E6A8+4*slot]`, shadows `[ctx+0x40+8*slot]`, `[ctx+0x5540+8*id]`, `[ctx+0x73C0+0x40*id]`, `[ctx+0x1E720]`.
- Byte lengths: 6.1..7.7 KB for the compute copies (000500F0 6,770, 000B55E0 6,340, 000F22A0 6,257/6,129, 001236D0 6,074, 0014D220 6,165, 02E33470 7,696), 14,374 in 002E2040 (partial). **Includes F4/F1/F3 inside.**

---

## F3 draw / SH user-data tails (delimited only as anchors)

- **F3a** [R]: `CbSetShRegisterRangeDirect` followed within 12 instructions by `GetDataPacketPayloadAddress_0090` (42 pairs, 24 functions): SH user-data range write plus payload patch (`EmitShUserDataInlineTail 001299B0` is the out-of-line twin: one `CbSetShRegisterRangeDirect` at `00129B0F`).
- **F3b** [R]: the other `CbSetShRegisterRangeDirect`/`CbSetShRegistersDirect` calls in a function that holds F1 copies (107 sites): range writes of the flush (`000B5C06`, `000B75EE` in 000B55E0).
- **F3c** [R anchors, I region]: groups of draw-packet imports (`DcbDrawIndirect, DcbDrawIndexAuto, DcbDrawIndex, DcbDrawIndexIndirect, DcbSetBaseIndirectArgs, DcbSetNumInstances, DcbSetIndexBuffer, DcbSetIndexCount, DcbSetUcRegisterDirect`) within 0x300 bytes: 51 groups. In the draw functions (000115B0, 00014620, 0001F280, 0006B7D0, 0006E830, 00071980, 00074A50, 0008DF30, ...) the packet group sits at the **start** of the function and the flush code with its 5 F1/F4 copies sits after it ([R] site order in `t6.py 115B0`), so the draw tail is a separate piece from the flush.
- Not yet delimited: no entry/exit; quality is `variant: anchor-only`. The draw-state flush `FlushRetailPendingDrawState 00129BB0` (13 `DcbSetCxRegistersIndirect`, 3 `DcbSetShRegistersIndirect`) is out of line and called, not inlined, from the draw functions [R: only 129BB0 itself and its F4 anchor contain those imports].

---

## F4 transient constant record publish / legacy record republish bodies

**Reference [R]**: `00090520 PublishTransientShaderConstantRecord` pc:104-353 (disassembly `00090580..00090623`).

### Skeletons [R]
Common prefix: reserve idiom `p = ([ctx+0x12628]-size) & ~0xF; if p < [ctx+0x12620]+4*[ctx+0x12640] -> F1 rollover; else [ctx+0x12628]=p`, then `inc dword [seg + 0x20]` with `seg = RendererLegacyStorageBase1 + 80*((p-RendererLegacyStorageBaseInput)/CommandSegmentSize)`, then `call memcpy (PLT 0x8F67840)(p, src, size)`.
- **F4a** (11 copies; 00090520, 00090C10, 000B4DF0, 0135EBB0 exact; ACB twins 000E70B0, 003EDA30, 00820AE0, 00B724D0, 00B7DE20, 00BD5FD0, 0135F430 partial): after memcpy `id=slot>>2, bank=slot&3`; `[ctx+8*id+0x5540]=ctx+64*id+0x73C0`, `[rec+0x18]=p`, `[rec+8]=size>>4`, `(u16)[rec+0xC] = ([rec+0xC]&0xF000)|0x10`, `[ctx+0x20] |= 0x1000<<bank`. Exit = after the `or [ctx+0x20],r`. Inputs: slot id (`a2`), src (`a3`), bytes (`a4`), ctx (`a1`).
- **F4b** (26 copies): the flush re-publishes a shadow slot: same prefix, then record header `mov dword [rcx+0xC], 0x30005004`, `[rdi+rsi*8+0xE780]=p` (a per-slot record table; `0xDAC0` = 56000 is the previous-record table in F4c) and `[rdi+rsi*8+0x40]=rcx` (slot pointer table). `0x30005004` is the invariant immediate [R].
- **F4c** (26 copies): same, header is `(u16)[rec+0xC] = (x & 0xFFFFF000)|0x10`, `[rec+0x18]=p`, `[rec+8]=size>>4`, table `[ctx+8*slot+0xDAC0]`; follows F4b in each flush (the `0xb6924` copy in 000B55E0).
- 2 `F4?` anchors (`FlushRetailPendingDrawState 00129BB0`, `RendererCopyRegion 0026A900`): anchor only, tail not classified.

### Variations / entry / exit
- Entry = first load of `[ctx+0x12628]` of the reserve idiom (`000B6297`, `000B6924`); exit = the final store of the header or the `or [ctx+0x20]`. 52 exact, 13 partial (ACB variants where the tail window is longer, or no record store in 60 instructions).
- The F1 copy that rolls this body over is placed far away in the function; the only link is the reserve-failure branch (`resv` in `copies.tsv` notes).
- CPU state left behind [R]: segment-record refcount (`+0x20`), slot pointer tables `ctx+8*id+0x5540` / `ctx+8*slot+0x40`, records at `ctx+0x73C0+0x40*id`, previous-record tables `ctx+0xDAC0/0xE780`, dirty bit `[ctx+0x20]`. `00090520` unpublishes (size 0) by clearing `[ctx+8*id+0x5540]`, setting the dirty bit and `sub_9308D0`, not covered by the inlined copies [R pc:355-366].

---

## F5 console-context bookkeeping bracket

**Reference [R]**: `0023F890 RecordResourceAccessBookkeeping` (ELF `0023F890..00240C45`); it first tests `[ctx+74124]` (`0x1218C`) `== 1` (pc:334).

### Skeleton [R scan, 3,106 of 3,112 call sites]
```
mov byte ptr [reg+0x12124], 1         ; reg = ctx (rbx 1,466, rdi 1,083, r14 251, r12 130, r15 112, r13 34, r8 25)
...                                   ; argument set-up, up to 24 instructions between
xor esi,esi ; mov rdi,[ctx slot] ; mov rdx, record ; movabs rcx,0xFFFFFFFFFFFF ; mov r8d, class
call 0x23F890
```
- Calls: `RecordResourceAccessBookkeeping(ctx, 0, resource_record, packed_range, class)`. `class` (r8d): 131 x1,466; 133 x1,174; 129 x185; 153 x76; 134 x75; 142 x38; 135 x33; 152 x28; 143 x12; 136 x4; 146 x3; 137 x3; 132 x2; unknown 8 (`class=` read from the last `mov r8d, imm`) [R]. 133 is the write class in 000B55E0 and 131 the read class in the same function (`ps5-vehicle-2lyr-compute-c25.md` §b rows 2/20) [R for those two, I for the rest].
- 6 bare calls (no store within 28 instructions) are `partial` and listed.
- Window store..call is 5 (bare call) to 24+ bytes (histogram: 12 B x932, 21 x565, 24 x410, 20 x272, 17 x214, 13 x158).
- **Engine meaning at entry**: ctx, the engine record (rdx: a rip-relative cell, stack slot or register), the packed range, the class. `rsi` was `xor esi,esi` (0) in the two copies inspected by hand (000B55E0 `000B5699`, `000B56D9`) [R, not checked across all].
- **CPU state left for stock** [I, one reader found]: byte `[ctx+0x12124]=1`; the only reader seen is `AcbIf_PublishTransientConstantRecord` at `000E759C: cmp byte [rdi+0x12124],1; jne; call RolloverRendererCommandContext(011F7180)(rdi,0)` [R]. The callee writes the deferred-operation records at `ctx+0x12690` and the count at `[ctx+0x1E690]` that F2 drains [I from 002E08E0; 0023F890 body not read in full].
- **Scale**: 3,112 call sites in 317 functions (the earlier "about 150 repo-wide" figure in `ps5-vehicle-2lyr-compute-c25.md` §c.4 is low [R raw `E8` scan]). Largest holders: `MainViewRenderPhase_ExecuteJob 0369E590` 354, `RenderFrameWithTemporalReconstruction 03837D00` 159, `sub_1367FE0` 72, `RecordRetailSrSingleComputePass` 71, `UpdateRendererContextTextureAliasSlot` 67, `0014D220` 53. 128 of them are in functions that also hold F1 copies; 80 are in functions >= 08000000 (toolkit/PSR). Patched today: 4 (all in `03837D00`, three through symbol `RecordResourceAccessBookkeeping` at `0384AF6C`, `0384B191`, `0384B5FD`, one `***`).

---

## Other families found

- **F1b** ACB rollover: see F1.
- **F6 local command-buffer close** [R]: `DcbJump(obj,1,2,0,0)` without the `[ctx+0x12640]` store, preceded by `call 0x8F68F50` / `call 0x8F691F0` (two AGC functions outside the 101 counted imports). 15 anchors in `000AF2A0` x2, `0009B250` x2, `002546E0` x2, `002F7270` x2, `011E1150`, `011F5120`, `011F7180` x2 (reference `RolloverRendererCommandContext`), `01315AA0` x2, `019889D0`, `08526AE0`, `08527130`, `08535B30`. These build a standalone DCB (e.g. `lea rdi,[rbp-0x70]`), not the ctx writer. Not an inlined primitive copy; kept in residual `R-localdcb`.
- **Consumer of the F5 records**: `ProcessDeferredRendererOperations 000227E0` has 117 import sites (CbReleaseMem, DcbWriteData/EventWrite/AcquireMem, SetNop...) and is out of line; it is the console half of the bookkeeping records, not an inlined copy [R, I about role].
- **Direct AGC users (toolkit, PSR ray-tracing build, VideoOut)**: `InitAgcToolkitProgramBank 00001340` (125 CreateShader/DriverRegister* sites), `08F44F50/08F515B0` PSR BLAS builds, `0853AF10/02B90380` PSR header finalizers etc. These call imports directly, once per function, and are not copies of any family.
