# Inlined console-code families (census 2, updated)

Tags: **[R]** read from code (ELF disassembly by `scan.py`/`ext2.py`, pseudo-C, docs cited), **[I]** inferred. Supersedes `target/wk-inlinecensus/families.md` for family *identification*; the F1/F2/F4 skeleton text of that file still holds and is not repeated. Under `docs/design/renderer-context.md` the families are no longer redirect targets: each one disappears with the renderer function that contains it (`functions.md`). Per-copy entry/exit/live-in work for F1, F1b and F3 was dropped (it only served per-copy redirection); entry/exit columns in `copies.tsv` are kept as scanned in census 1.

Every one of the 2,445 import sites is in exactly one row below (`sites.tsv`, column `family`).

| family | what it is | sites | functions | status |
|---|---|---|---|---|
| F1 | DCB segment rollover copy (ctx writer) | 631 | 35 | 105 exact, 1 partial (F1c below) |
| F1b | ACB rollover copy | 60 | 9 | 10 exact |
| F2 | deferred-flush + dispatch tail | 19 | 9 | re-delimited below (13 flush entries) |
| F3 | SH/draw packet tails (anchors) | 321 | 40 | sub-families below |
| F6 | segment/condexec/rewind encoders on a *local* (non-ctx) DCB | 50 | 8 | new/extended |
| F7 | sync/label/barrier packets outside ProcessDeferredRendererOperations | 440 | 97 | new |
| F8 | register-write packets outside flush copies | 421 | 55 | new |
| F9-PDO | `ProcessDeferredRendererOperations 000227E0` (out of line; typed ops below) | 117 | 1 | new, decoded |
| F10 | toolkit-program use (prebuilt console shader dispatch/draw) | 20 | 3 | new |
| F11 | draw/dispatch packets outside copies | 92 | 33 | new |
| F12 | packet-size getters | 23 | 9 | new |
| F13 | VideoOut | 35 | 8 | new |
| F14 | submission / segment management helpers | 20 | 7 | new |
| F15 | resource creation (shader, prim state, interpolant, driver register) | 142 | 11 | new |
| F16 | device init (`Init`, register defaults, TF ring, Hs offchip) | 6 | 1 | new |
| F17 | other (`DebugRaiseException` in `CommandBufferOverflowDefaultCallback`) | 1 | 1 | new |
| REF | out-of-line reference bodies (`000AF2A0, 002E08E0, 00129BB0, 0013AA30, 001399A0, ...`) | 47 | 5 | census 1 |
| F4 | constant-record publish bodies (reached through `memcpy`, no import site) | 65 bodies | 61 funcs | census 1 |
| F5 | bookkeeping bracket to `0023F890` (no import site) | 3,112 calls | 317 | variants below |

Domain tag (`sites.tsv` column `domain`): `engine`, `rt-builder` (name contains `Psr`: 23 functions), `toolkit-program` (`InitAgcToolkitProgramBank`, `*Toolkit*` dispatch/draw). Import kind (`kind`) follows `boundary.tsv` + AGC packet names: encoder (register write / draw-dispatch / segment-condexec) | size getter | sync/label | resource creation | device init | submission | videoout | other.

## F1c: F1 variant without CondExec [R imports, I role]
`002546E0 FinalizeRendererContextPendingWork` (anchor `00255436`): `DcbJump` close with the `ctx+0x12640` store, `JumpPatchSetTarget_0300 @255507`, then `CbNop @25565B`, `DcbRewind @25566C`, second `DcbJump @25568E`, three `CbReleaseMem` (`254F79, 255621, 25584E`). No `CbNopGetSize`, no `DcbCondExec`, no acquire of a next segment: it closes the last segment and rewinds, i.e. a *final close* (no re-arm). It also reads and zeroes the deferred count (`254E4E, 254EE9`) like F2 but has no `DcbSetShRegistersIndirect`: a drain without a state flush [R]. Role "end-of-frame close" is [I].

## F2 re-delimitation [R]
Method: every load of `ctx+0x1E690` (deferred-op count) in a function that holds an F2 copy is a flush entry; the tail is the first `CbDispatch`/draw packet CFG-reachable after the first `DcbSetShRegistersIndirect` without crossing another entry (`f2_entries.tsv`). 13 entries in 9 functions: 11 with `CbDispatch` tail, 2 flush-only.
- The tail may sit at a **lower address** than the flush in the same function (`0009B250`: flush at `000A73F6` and `000AA9CB` use the dispatch at `000A66C0` / `000AA5B0`, each preceded by a read of `ctx+0x1E6A0`); census 1 treated those two as "flush-only, not delimited" because it only looked forward.
- Flush-only (no dispatch/draw tail reachable): `0009B250` entry `000A6ACE` (load `000A6AF6`, no `DcbSetShRegistersIndirect` after it: this is a **drain only** copy: count load, group, `ProcessDeferredRendererOperations`, count zero at `000ACE60`) and `001236D0` entry `001255F7`. Both are the *drain-only* variant: sort/process the records and zero `ctx+0x1E690/0x1E698`, with no state flush (no `0x20000` dirty branch) [R]; they are a separate small family F2d.
- `002E2040`: the load exists (`002E3631 mov r14d,[r12+0x1E690]`, store-zero at `002E36C4/36D0`); census 1 failed because it searched only 400 instructions back from the SH-indirect call (`002E44B2`, 3.7 KB later). Tail `CbDispatch @002E7CD3`, flag read `002E7CA6` [R]. It is a normal F2.
- `00301320`: entry `00306EA9`, SH-indirect `003070DB`, tail `CbDispatch @003067E3` (below the entry) [R]. Also normal.
- Draw-indirect twins: `002E2040`, `0009B250`, `00301320` additionally hold `DcbSetBaseIndirectArgs + DcbDrawIndirect` pairs (`002E2EB7, 002E60A8, 0009D62D, 00307B2A, ...`) in the same passes: those are F3-DRAW-indirect anchors in the pass body, not an F2 tail [R].

## F3 sub-families: what each anchor encodes (200 copies, 321 sites) [R counts; engine meaning I]
Argument registers read by decoding the last writer of `rdi..r9` before each call (`scan.py:arg_src`). `CbSetShRegisterRangeDirect(cb, startReg=esi, values=rdx, count=ecx)`; `CbSetShRegistersDirect(cb, regList=rsi, count=edx)` (first operand a register/value list stored in the shader object).

| sub-family | copies | encodes | engine state it comes from |
|---|---|---|---|
| F3-UD-payload | 42 | SH user-data range write followed by `GetDataPacketPayloadAddress` (the written values are copied into the packet payload and patched later) | shader user-data table (shadow table `ctx+0x1E6A8`), draw/dispatch scalars |
| F3-UD-range computed count | 45 | SH user-data range, start reg and count computed from the shadow dirty range | per-stage user-data shadow (bound resources, constants) |
| F3-UD-range const count=1/2/3/4 | 32 / 1+22 / 1 / 5 | 1..4-word user-data (scalar args, lane words, `SetTlsContextShUserDataWord`-style); 22 of the count-2 ones use the fixed register offsets `0x82` or `0x102` (11 each) | per-draw scalars (draw/dispatch arguments, instance ids) |
| F3-SHPAIRS | 1 | SH register pair list (shader program/resource registers) | the bound shader object's register list |
| F3-DRAW-indirect | 19 | `DcbSetBaseIndirectArgs` + `DcbDrawIndirect` (+ `DcbDrawIndexIndirect` 2) | indirect-args buffer address, draw count |
| F3-DISPATCH-indirect | 12 | `DcbDispatchIndirect` (+ base args) | indirect-args buffer |
| F3-DRAW-auto | 7 | `DcbSetNumInstances` + `DcbDrawIndexAuto` | vertex/instance counts |
| F3-DRAW-indexed | 3 | `DcbSetIndexBuffer/Count/Size` + `DcbDrawIndex` | index buffer, count |
| F3-UC-register | 1 | single `DcbSetUcRegisterDirect` | UC register (primitive/clip state) |
| F3-DRAW-other | 9 | packet group not matching the above | draw arguments |

Viewport/target/blend/depth state is **not** in F3: it is written by `DcbSetCxRegistersIndirect` + `SetCxRegIndirectPatch*` (F8, and the inlined draw-state copies inside `ProcessDeferredRendererOperations` ops 3/5/6), not by the SH/draw tails [R: those imports are absent from F3 anchors].

## F5 pattern variants (3,112 calls) [R]
- 3,106 store+call, 6 bare calls. Store base register: rbx 1,466, rdi 1,083, r14 251, r12 130, r15 112, r13 34, r8 25 (as in census 1).
- Instructions between the `mov byte [ctx+0x12124],1` store and the call (`copies.tsv` column `subfamily`, key `n=`): **<= 4 in 3,038 of 3,106**, 5..8 in 67, 9..12 in 1.
- ctx register at the store: live in a register 2,225, reloaded from a heap cell (`mov reg,[x+disp]`) 811, reloaded from a stack slot (`[rbp-..]`/`[rsp+..]`) 69, reg-to-reg move 1 [R].
- `rdi` (ctx slot argument) last written inside the window: register copy 32, stack slot 15, none (set before the store) 3,059; `rdx` (record) written inside the window in a register in 12, otherwise before the store [R].
- The **6 bare calls** (no store within 28 instructions): `0022AA90 InterpretRendererCommandSpanBody @0022B662`, `00B6B620 @00B6D6AF`, `00B77B70 @00B78DB4` and `@00B7955C`, `08525430 ResolveResourceAccessForCommand @08525970` (all `r8d=0x9C`, record `rdx=[x+idx*8+0x18]`, a per-command loop over resource records) and `062B0FD0 RecordMosaicPass @062B1084` (`r8d=0x83`). All six are in R-ctx renderer functions; the store is either hoisted out of the loop or absent because the function is not on the ctx path that reads the byte (the byte's only reader found is `000E759C`) [I].
- Under the new design the bracket needs no installer rule: the functions that hold it are renderer functions and are not entered.

## ProcessDeferredRendererOperations 000227E0 typed-op table [R]
Dispatcher `000236A0..000236BC`: `cmp r14b,6; ja 23593; movzx eax,r14b; lea rcx,[rip+0x9d2bac3]=09D4F178; movsxd rax,[rcx+rax*4]; add rax,rcx; jmp rax` (ops > 6 skipped). Table `09D4F178` = 7 x int32 relative: `236BE, 23B96, 23A54, 23AE4, 2374A, 23C01, 23F08`. A typed record has flag bit 29 (`0x20000000`); low byte = opcode; `record+0x10` = resource/texture object, `+8/+0xC` = 48-bit aux address (record layout: `renderer-map.tsv` row `000227E0`). Each handler ends at the loop head `00023593`.

| op | handler | what it does | console imports reachable (CFG walk from the handler, `ext2.py`/census scratch `x4.py`) |
|---|---|---|---|
| 0 | `236BE` | surface-metadata clear/materialize: builds the surface description, `ApplyDeferredResourceBindingRecords 133EEE0` x2, `PrepareRetailClearFormatAliasParameters 251CE0` x2, `MaterializeColorTargetClear 1945B0` (1 call, the draw happens there), `powf` x3 (colour pack), `memset` x6 [R: calls; role from `ps5-command-span-admission.md`] | none direct (the clear draw is in `001945B0`: `CbSetShRegistersDirect, CbSetShRegisterRangeDirect, CbDispatch`, F8/F11 sites there) |
| 1 | `23B96` | pattern fill / auxiliary-metadata write: `ApplyDeferredResourceBindingRecords` x2, `133FD50`, `1342A70`, lazy `InitAgcToolkitProgramBank 1340`, `memcpy`, `memset` x9; discriminating edges `3E5DB`, `415BC/626/65F` | none direct (compute through `031DD2E0 DispatchToolkitComputeWithBufferView`) |
| 2 | `23A54` | DCC retile of the selected output: `InitAgcToolkitProgramBank`, `PackRetailBufferViewHardwareWords 135FE50` x2, `133EEE0`, then `DcbSetShRegistersIndirect @40911`, `DcbSetCxRegistersIndirect @40933`, `CbSetShRegisterRangeDirect @408F8`, `CbDispatch @4098A` (4 sites) | 4 sites |
| 3 | `23AE4` | conditional (`2C387`) fullscreen draw: inlined draw-state copy `2B255..2C481` (`DcbContextStateOp_0100` x2, `DcbEventWrite`, Cx/Uc/Sh indirect + patch, `CreatePrimState`, `CreateInterpolantMapping`, `DcbSetNumInstances` x2, `DcbDrawIndexAuto`) | 33 sites |
| 4 | `2374A` | depth/stencil metadata work: `memset` x11, lazy toolkit init, compute via `CbSetShRegistersDirect @381BB`, `CbSetShRegisterRangeDirect @382B7/38414`, `CbDispatch @382E7/38443` (the inline form of `031DD2E0`) | 5 sites |
| 5 | `23C01` | conditional (`28D28`) draw / logical clear: same inlined draw-state copy `28214..28F9x` | 31 sites |
| 6 | `23F08` | conditional (`2F420`) draw + `DcbDmaData` zero-fill of auxiliary bank runs (`2F954/2F9AC`, `dst=3 src=2 imm 0 len 4*run`) + `DcbCondExec`/`CondExecPatchSetEnd @2F859`/`SetNop @457A2`; copy `2E3C6..2F54A` | 37 + 1 sites |
| common | range records | flag bits 0..11: label release/wait (`22F2F..23343`), group cache acquires (`23127, 2326B`), per-range acquires (`2358A, 2364A, 31959`), `AcquireMemSetEngine @23739`, `DcbStallCommandBufferParser @23FDF` | 15 sites |

Total 117 sites in the function's residual (+9 in matched F3 copies inside it = 126 sites in the function). Ops 3/5/6 are the three inlined draw-state copies named in `chunk01.md` [R]; their draws are native render-target metadata work with no Vulkan meaning once the target is native (`ps5-command-span-admission.md`), so the function disappears with the renderer rather than being lowered per op [I].

## Residual families F6..F17: patterns and engine inputs [R import sets, I engine meaning]
- **F6 local-DCB close** (50 sites, 8 functions: `0009B250, 002546E0, 002F7270, 011E1150, 011F5120, 01315AA0, 019889D0, 08BBCF30`...): `DcbJump(obj,1,2,0,0)` on a standalone command buffer plus `CbNop/DcbRewind/CbNopGetSize/JumpPatchSetTarget/DcbCondExec` in the same function; no `ctx+0x12640` store.
- **F7 sync/label** (440 sites): `CbReleaseMem` 140 (end-of-pipe label write; ticket/frame-epoch labels), `DcbEventWrite`, `DcbAcquireMem`, `DcbWaitRegMem`, `AcbWaitRegMem` (cross-queue wait), `DcbWriteData/AcbWriteData` (RT builders write build headers). Engine inputs: label address, value, event kind. 258 sites are in `rt-builder` functions.
- **F8 register writes** (421 sites): `CbSetShRegistersDirect` (192), `CbSetShRegisterRangeDirect` (172), indirect SH/CX/UC + patches; 352 in `rt-builder` functions.
- **F11 draw/dispatch** (92): `CbDispatch` 80, `AcbDispatchIndirect` 21..; 69 in `rt-builder`.
- **F10 toolkit** (20): register writes + dispatch/draw in `DispatchToolkitComputeWithBufferView, DispatchAgcToolkitComputeKernel, DrawAgcToolkitPrimitivePass`.
- **F15 resource creation** (142): 125 in `InitAgcToolkitProgramBank` (62 `CreateShader`, 62 `DriverRegisterResource`, 1 owner), 6 `LoadEffectStageFamily*` (game-core side, flagged `CORE-direct`), 6 in `ProcessDeferredRendererOperations`, interpolant/prim-state builders and `InternShaderStageCombination` (fuse).
- **F12 size getters** (23): `Cache{Dcb,Acb}PacketSizes`, `CacheDcbEventPacketSizes` (`*GetSize` into a table), plus `CbNopGetSize` in `AcquireDcb/AcbCommandSegment`.
- **F13 VideoOut** (35, 8 functions): display open/register/flip/close.
- **F14 submission** (20): `DriverSubmitDcb/Acb`, `QueueEndOfPipeActionPatch*`, `RewindPatchSetRewindState`, segment-pool init.
- **F16/F17**: device init (6), `DebugRaiseException` (1).
