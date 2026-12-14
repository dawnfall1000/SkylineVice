# F03 mainview probes + RT scene compute (static spec)

Scope: MV-08/09/10 probe and RT-scene compute passes of `MainViewRenderPhase_ExecuteJob` 0369E590. Read-only. ELF binary_id 8864ed04...679a.
Method note: the Zword MCP tools were not exposed to this worker, so decompilation used `tools/zword/retail.py decompile` (CLI fallback, artifacts `target/zword/ps5-retail/<VA>.c`) cross-checked with Hex-Rays `target/pseudoc/<AA>/<VA>.c`. 06317AD0 and 0631DBA0 are unnamed in Zword (CLI refuses them), so they were read from Hex-Rays only. `site` byte checks were not run. Kernel (FXDB) names are NOT recoverable statically (technique chosen by data, see §4).

## 0. Facts common to the whole family

- Single static caller of every function is 0369E590 (L12.md); no callee reads engine arguments, state comes from globals B3F23xx..B3F2Dxx. Native job owner: `crates/skylinevice-arena-host/src/sched/native_mainview/job.rs` (rows run in code order, `job.rs:510-545`: only *registered* pass ids run; MV-08/09/10 have no registered body, so those rows are "logged once and skipped" = nothing is dispatched today). Row table `native_mainview/passlist.rs:165-235`. Gate cell table `crates/sv-frame/src/frame_graph/gate_tables.rs:55,180-181` (B3F2F53 named IndirectProbeComputeEnabled, GateUse::MainView), `gates.rs:100`.
- **Master gate** `IndirectProbeComputeEnabled` byte 0B3F2F53 must be 1: every probe function starts `if (B3F2F53 != 1) return` (verified in decompiles of 063144E0:281, 0631A4D0:304, 0631E720:293, 06321EC0:285, 06318370, 06319F50). Setter: 0149BEC4 stores `[[0BF04DF8]+0x753]` into it when `[0BF0BFB8]!=1`, else clears at 0149BC91 (comment r57, static). Live: every function shows 121 console-site calls/frame in run5 (`run5-console-sites.tsv`) and 063144E0/06313790/06321EC0/0631A4D0/0631E720/063129F0/06318840/063195A0 have "executing" samples (`run5final-uncovered-entries.tsv`), so the gate was true live (value itself still unread, see §6).
- Common per-function skeleton (identical across the family): fetch per-thread context `[fs:0]-0x28` (v2/v3: **null in world**); `ReleaseMem` label write (`sceAgcCbReleaseMem` on ctx+0x12610, label magic compared with `RetailFrameProgressMarkerMagic`, per-function magic below) -> `BindRetailRotatingFrameConstantRows_1208090(ctx,0x2b|0x34)` -> bind resource records through the ctx slot tables (+0x40 / +0x39C0 / +0x6200 / +0x7080, dirty bits in ctx+0x20) selected by `IndirectProbeResourceBankIndex` (0B3F0700, double buffer 0/1, current bank for writes, `1-bank` for history reads) -> effect pass selection `g_IndirectLightProbesEffect` (0B3F2358): pass record = `effect+0xC70 + 24*bitfield(effect+0xC68[IndirectProbeTechniqueSelector 0B3F2360 *4], 0x90F)`, set ctx+0x10 = pass program, dirty mask 0x1011/0x2022/0x4044/0x8088/0x20000 when program differs -> `WriteComputeScalarArguments` -> dispatch (direct `RecordScheduledItemComputeDispatch(ctx,x,y,z)` or `DcbDispatchIndirectWithStateFlush(ctx, IndirectProbeDispatchArgumentBuffer, byteOffset)`; 00923CB0 = SetBaseIndirectArgs+DispatchIndirect on ctx+0x12610) -> budget check/`RolloverRendererCommandContext`.
- **GPU-written indirect argument buffer** `IndirectProbeDispatchArgumentBuffer` 0B3F2368: created in 04248F00 (04248F00:1085) `CreateRetailTypedDisplayGridBuffer(192 elems, 4 B, ..., fmt 144 / 39)` = 768 B (0x300), raw-view UAV at 0B3F2370 (04248F00:1095); released in 0630E970:3968. Slots are 0x20 apart (inference from the `sel<<5` addressing; 3 dwords of dims used per slot, remainder unverified). Writers are the setup/prep kernels that bind view 0B3F2370 (06317AD0, 0631D1A0 list 0B3F2370/g_b3f2370, 063144E0 setup chain); the consumer of each slot is in the table of §3. No CPU writes exist (only the one creation and one release xref across all pseudoc).

## 1. Pass-list placement (passlist.rs row = seq; call VA in 0369E590)

| seq | call VA | function | pass | live |
|---|---|---|---|---|
| 54 | 036A198E | 06321EC0 RecordIndirectLightProbeComputeSequence | MV-08 | exec |
| 102 | 036A7F3D | 063144E0 RecordIndirectProbeSetupComputeChain | MV-08 | exec |
| 107, 115 | 036A7F83, 036A8014 | 0631D1A0 RecordLaserProbeGridCompute | MV-09 | on-stack |
| 144, 150 | 036ABB8A, 036ABD1C | 06317AD0 (unnamed, probe prep) | MV-09 | console 121/frame |
| 145, 151 | 036ABB8F, 036ABD21 | 06318370 RecordIndirectProbeDispatch280 | MV-09 | not-seen in sampler, console 121 |
| 153, 160 | 036AC915, 036AC97C | 06318840 RecordProbeRtScenePrepAndDispatch | MV-10 | exec |
| 155, 162 | 036AC91F, 036AC986 | 063129F0 DispatchRtSceneComputePrepAndAuxiliary | MV-10 | exec |
| 156, 163 | 036AC924, 036AC98B | 06319F50 RecordIndirectProbeDispatch2C0 | MV-10 | on-stack |
| 157, 164 | 036AC929, 036AC990 | 06313790 RecordIndirectProbeSceneDispatches | MV-10 | exec |
| 158, 165 | 036AC92E, 036AC995 | 063195A0 RecordLaserProbeSceneIndirectDispatch | MV-10 | exec (5531 calls) |
| 159, 166 | 036AC933, 036AC99A | 0631DBA0 (unnamed laser tail) | MV-10 | console 121 |
| 167, 168, 170 | 036ACFB2, 036ACFCE, 036AD6D0 | 0631A4D0 RecordIndirectProbeComputeChain1E0 | MV-10 | exec (167 gate cmp [B3F2F53],0 je) |
| (tiled chain call, after 170) | see open fact O1 | 0631E720 RecordIndirectProbeTiledComputeChain | MV-10 | exec |

Each MV-10 block of 7 runs twice (two probe cascades/banks: seq 153-159 and 160-166). Between rows run stock-neighbour helpers 228780 (seq154/161) etc. (other families).

## 2. Per-function spec

Common inputs for all: bank 0B3F0700, technique 0B3F2360, effect 0B3F2358, arg buffer 0B3F2368/view 0B3F2370, root selector `IndirectProbeRootBindingSelector` 0B3F2D48 (u16 slot of the bound record 0B3F2D08), constants rows 0x2B/0x34. Output of everything = indirect-light probe volume/atlases (B3F23xx..B3F2Axx bank resources) read by the later MV-11 gather / lighting; consumers beyond that are owned by other families.

- **063144E0 setup chain (MV-08, seq 102)**: label magic F52053C9/D46A6C3E/C683B2C4/86041659 (ReleaseMem at 315,733,1432,1742,1894). Direct dispatches: sized group `(v+3)>>2` at :452; 1x1x1 singletons at :560, :688 (with 1 scalar), :1391, :1534, :1575, :2111; indirect: arg 0x60 (:1282), 0x80 (:1861, 4 scalars incl. byte B3F2F57), 0xA0 (:2005, 4 scalars incl. B3F2F58). Resources: bank arrays 0B3F27A0/27E0/2800/2820/2790/2410, history `1-bank`. Writes arg slots 0x60/0x80/0xA0 consumers inside 06321EC0/0631E720 of the same frame (their slot 0x20/0x40 ... see 06321EC0 below). Cut: whole function (it is one logical compute chain).
- **06321EC0 (MV-08, seq 54)**: gate 0B3F2F53; binds record 0B3F2D08 (06321F3B); sized dispatch `(v62,v62,(v60+3)>>2)` :466 (dims from c06 volume slice count / grid packed), singletons :573,:699,:1358,:1498,:1536,:2056; indirect arg 0x0 (:1251), 0x20 (:1813 scalars byte B3F2F57), 0x40 (:1953 scalars B3F2F58). ReleaseMem labels F52053C9, D46A6C3E, C683B2C4, 86041659 (same four as 063144E0, i.e. both are the same kernel family with different volumes). Banks 0B3F2460/2600/2470/2720/2430/2730/26F0/2710/23D0.
- **0631D1A0 laser probe grid (MV-09, seq 107/115)**: runs when laser manager 0BED1BF8 has work (+0x9C/+0xAC or [+0xD8]+0x114). Sized 3D dispatch (`ceil(X/4),ceil(Y/4),ceil(Z/2)`) from `LaserProbeGridXY` 0B3F06E0 / `LaserProbeGridZ` 0B3F06E8 (:249), then singleton (:354). Resources 0B3F2B10/2AE0/2AF0/2B20, 0B3F2390, 0B3F2370 (arg-buffer UAV: this is a writer of the indirect args consumed by 06318370/0631DBA0). ReleaseMem label 1EB5D7D0.
- **06317AD0 (MV-09, seq 144/150)**: direct dispatch `(v56>>5, v53, 1)` (Hex-Rays :284) and singleton :407; resources 0B3F2388/2390/2370/29F8/2920/2928; writes arg slots for 06318370 (inference). Zword has no name for it: propose `RecordProbeScenePrepCompute_6317AD0` (L12-names.tsv already).
- **06318370 (seq 145/151)**: `BindRetailRotatingFrameConstantRows(…,0x2b)`; binds record B3F2D08 at slot via selector, resources 0B3F2388 (tex, dirty 1), 0B3F2920, 0B3F29F8; scalar `{0x10}` (1 dword); `DcbDispatchIndirectWithStateFlush(ctx, B3F2368, 0x280)`. Label magic observed in code `d3852856` (frame marker). Selectors 0B3F2C6E/66/CC8.
- **06318840 (MV-10 seq 153/160)**: resource-access bookkeeping (0x83 write/0x85 read flags) for 0B3F27B0/27C0, banked 0B3F29C0; `RecordRetailRtSceneComputePrep(…, flags 0x4001)` :192 (06413A30), then rows 0x2b, `RecordRetailRtSceneAuxiliaryCompute(v, [B3F2B98+8], 0x4001,0,0)` :209 (06413F30), `BindSelectedRaySceneResources(0BED1BF8, ctx,0,0,[BED1C32])` :210, then probe indirect dispatch `DcbDispatchIndirectWithStateFlush(ctx,B3F2368,0x1A0)` :507. Label 80677909. Scene cells B3F2BC0/2BB0/2B98.
- **063129F0 (MV-10 seq 155/162)**: same prep+aux pair with scene cells B3F2B38/2B50/2B60/2B70/2B80 (`RecordRetailRtSceneComputePrep` :242, aux :259 with `[B3F2B38+8]`, flags 0x4001), `BindSelectedRaySceneResources` :260, then one `DcbDispatchIndirectWithStateFlush` (edge 0631353D, live-edges.tsv row 8). Label 5C94EA69. Offset in the arg buffer: read at :260+ (open O2).
- **06413A30 RT scene compute prep**: args (rdi,rsi,rdx[5],rcx,r8,r9,stack: flag byte, 3 resource ptrs); binds 8 semantic slots of effect shader_binning_utils `g_ShaderBinningUtilsEffect` (0BDB7CD8; slot ids g_bdb7ce0..cfc) with the passed scene buffers (slot 0xcfa/cfc get texture-slot refs `rdx[5]` and `[v+0x28]` when flag set), pass selection from effect +0xC60/C68/C70 (`bitfield 0x90F` of `[+0xC68 + g_bdb7ce0*4]`), scalar args `{r8, 0x20, flag, r9}` (4 dwords), direct dispatch `RecordScheduledItemComputeDispatch(ctx, 0x101, 1, 1)` (257x1x1) — CPU dims. Also called by SR (06336160).
- **06413F30 aux**: same bindings, one scheduled dispatch; live 846 sites in some builds (L21) but "not-seen" in sampler. Same native owner as 06413A30.
- **0091CF40 BindSelectedRaySceneResources(mgr, ctx, idx, ecx, byte)**: binding only, no dispatch: looks up manager+8 table, if active AC/9C or D8+114 object exists binds it at semantic 0BDB05F0 plus `g_terrainItemFiveViewConstants` (0x1C B constant record, :111), CPU structured buffer g_bdb7e78 (:106) and transient view g_c08bb10 (:153). Called with 0BED1BF8 from 063129F0, 06318840, 063195A0, 06313790 (:263).
- **06313790 (seq 157/164)**: gate B3F2F53; scalars 4 dwords then `DcbDispatchIndirectWithStateFlush(ctx, buf, (sel)<<5)` :381 (banked, sel from selectors B3F2C4E/50/52/60/62/64/66/74), `BindRetailRtScenePassInputs` with bank array 0B3F2490; trailing fixed dispatch arg 0xE0 (:513). Label 999CC4F0.
- **063195A0 (seq 158/165)**: when laser manager has work; binds 0B3F28B0/27D0/29B0 (bank array 29C0), `BindRetailRtScenePassInputs`, 4 scalars, indirect `(sel)<<5` :343; label DA477F8D. Live 5531 calls (work loop, one site 036AC995 per cascade).
- **0631DBA0 (seq 159/166)**: two indirect dispatches arg 0x120 (288, Hex-Rays :374) and 0x2A0 (672, :530); selectors 0B3F2C4E/52/64/66/68; ReleaseMem; inferred role laser probe indirect tail.
- **06319F50 (seq 156/163)**: bank-selected resources 0B3F28F0/2830/29B0/2440/2850 plus 0B3F2390/28D8/2908, constant base `ctx+0x12198 = base+0x4C8`, no scalars, `DcbDispatchIndirectWithStateFlush(ctx,B3F2368,0x2C0)`; label 84417E7F.
- **0631A4D0 (seq 167/168/170)**: gates 0B3F2F53==1, `g_b3f2f54` (0B3F2F54, if !=0 scalar `2*[A90E3E0]`), B3F2F50? (listed in L12). Indirect: 0x1E0 x6 (:570,:816,:1323,:1411,:1816 and one more), 0x200 (:649), 0x220 (:716), 0x240 x4 (:1075,:1556,:1613,:1670), direct singleton :1180 and tiled :933. Labels 059CD660 (and frame-marker). Resources bank arrays 0B3F2850/2860/2870/2880, 0B3F2998/2390/28D0, 0B3F29B0.
- **0631E720 (after seq 170)**: gate B3F2F53 plus B3F2F50 (:830,:840,:883) and laser bytes BED56EC/BED1C32; indirect 0x20 (:1134), 0x100 (:1213), 0x160 (:1332), 0x140 (:1596) and 0x40 (:1842+3); sized dispatches :392, :1448; singletons :1036, :1701; label 6E09C1AA. Banks 0B3F25xx.

## 3. Indirect argument slots (0B3F2368, byte offset -> consumer; stride 0x20)

| offset | consumer function:line |
|---|---|
| 0x00,0x20,0x40 | 06321EC0 :1251,:1813,:1953 |
| 0x20,0x40,0x100,0x140,0x160 | 0631E720 (0x20 and 0x40 are also used by 06321EC0: same slots, different frame phase) |
| 0x60,0x80,0xA0 | 063144E0 |
| 0xE0 | 06313790 :513 |
| 0x120, 0x2A0 | 0631DBA0 |
| 0x1A0 | 06318840 :507 |
| 0x1E0,0x200,0x220,0x240 | 0631A4D0 |
| 0x280 | 06318370 |
| 0x2C0 | 06319F50 |
| (sel<<5) | 06313790 :381, 063195A0 :343 (range 0..0x2E0) |
Buffer is 0x300 bytes. Producers = compute kernels (technique 0B3F2360 passes) that bind view 0B3F2370 (06317AD0, 0631D1A0, 063144E0 setup kernels, 06321EC0/0631E720 count kernels). Which kernel fills which slot: open (O3).

## 4. GPU work identity

Effect `g_IndirectLightProbesEffect` 0B3F2358 (init 02998320 InitIndirectLightProbesEffect) for all probe functions; RT prep/aux use `g_ShaderBinningUtilsEffect` (shader_binning_utils, 0BDB7CD8). Pass = `effect+0xC70 + 24*bits15..23(effect+0xC68[sel*4])`. Technique byte 0B3F2360 and bank 0B3F0700 values are data; FXDB pass names need the runtime selector value (open O4); S6b (`docs/engine/native-renderer-spec/S6b/spec.md:13,78`) places this family in T3 gated GI (G03).
Resource record creation: 04248F00 (e.g. :1070-1100 keyed transient buffers / typed grid buffers for B3F2920..2A18, B3F2368, 2378, 2388).

## 5. SkylineVice coverage and the native change

- Nothing records these dispatches: job.rs skips unregistered MV-08/09/10 rows; probe bodies absent; only readers fences `sched/startup_row180_c06c09_readers.rs:54,58` (06319F50, 0631A4D0) and the frame-graph gate tables.
- Proposed owner: one native probe-compute owner registered as pass body for MV-08 (seq 54, 102), MV-09 (144/145/150/151, 107/115) and MV-10 (153-170 plus the tiled chain) in `native_mainview` (PassRegistry), recording through existing compute-item machinery (`vkcore/startup_compute_item*.rs`) and the sv-rt scene owner for the prep/aux pair. Cut = each function's entry VA (all single-caller, no engine args), which keeps the engine's choices (gates, banks) because every input is a global. RT prep/aux (06413A30/06413F30) are shared with SR (06336160, L14): give them one shared native `RtSceneCompute` item, not per-caller copies.
- Native Vulkan must create 0B3F2368 as a device-local 768 B storage+indirect buffer, use `vkCmdDispatchIndirect` at the same offsets (the layout above), and order writer->consumer with compute->indirect-command barriers (writers are same-queue compute kernels). Honour bank double-buffering (`1-bank` history reads).
- Refusals per AGENTS.md: none for stock CPU; the `[fs:0]-0x28` ctx null is the (b) case: the title bodies cannot run in world, so replacement is mandatory. Do not emulate `ReleaseMem` labels (write native timeline signals instead). Gate 0B3F2F53 stays a stock-evaluated engine global (do not guard, read it).
- Kernels cannot be named from this static pass; the FXDB join waits on the runtime selector (O4).

## 6. Open facts (runtime)

- O1: exact call VA of 0631E720 in 0369E590 (static caller search was not re-run; L12.md says it follows 0631A4D0 x3). Probe: `probe main:0631E720`.
- O2: slot offset used by 063129F0's final dispatch: read the 3rd arg at 00923CB0 entry for call 0631353D (`rdx`).
- O3: per slot, writer kernel: log `DcbDispatchIndirectWithStateFlush` (00923CB0 rsi=B3F2368, rdx=offset) plus the compute dispatches that bind B3F2370; dump 0x300 bytes of [B3F2368 resource] after each writer.
- O4: values of bytes 0B3F2360 and dword 0B3F0700 and [0B3F2D48] u16 per frame at 0631876F (`name main:0631876F`), to resolve the FXDB technique/pass hashes.
- O5: value of 0B3F2F53, 0B3F2F50/2F54/2F57/2F58, [0BED1BF8+0x9C/0xAC] (laser work) and BED1C32, LaserProbeGridXY/Z (0B3F06E0/06E8) at frame start.
- O6: whether 06318370 and 06413F30 execute (sampler says not-seen, console list says 121): probe entry VAs directly.
