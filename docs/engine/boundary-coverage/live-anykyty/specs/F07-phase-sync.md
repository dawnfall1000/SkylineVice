# F07-phase-sync: render-phase begin/end synchronisation and shared compute emission

Static map. Zword CLI (binary_id 8864ed04...a679a) was used for 011E1150, 011F6070, 011F3230, 053C3D40, 011FF620, 00920B80, 011E6BB0, 011F7180, 001399A0. The Zword MCP server was not exposed in this session; the CLI `tools/zword/retail.py decompile` was used instead (output `target/zword/ps5-retail/<VA>.c`), cross-checked with Hex-Rays `target/pseudoc/<AA>/<VA>.c`. 011E2EE0 is not in names.tsv, so only Hex-Rays was read for it. Bodies of 000AF2A0, 000B44E0, 011E6BB0, 011F7180 and 011FF620 were only skimmed (call/sink lists), not walked in full. Anything marked INFERENCE is not verified. No live data was available to me.

## 0. Timeline / ticket model (decisive)

Per-thread console context C = `[fs:0]-0x28` (graphics) or `[fs:0]-0x3f0` (async compute); both null in world. Fields used by this family:

| C+off | Meaning | Evidence |
|---|---|---|
| +0x12118 | pointer to the context's ticket record; `[rec+4]` = ticket index, `&0x3f` selects a 32-byte slot in RendererAggregateTicketRing | 011F3230 L28-29 |
| +0x12124 | byte "context touched/needs flush" = 1 | 011F3230 L24, 053C3D40, 00920B80 |
| +0x12600 | tail of a pending ticket-record list (`*[C+0x12600]=rec; C+0x12600=rec+0x28`) | 011F3230 L52-54 |
| +0x12610 | embedded DCB (command-buffer cursor object): base +0x12610, end +0x12620, +0x12640 size accounting, +0x12650 current command segment, +0x12660 last jump patch | 001399A0, 011F7180 |
| +0x121b0 | embedded ACB (async-compute buffer) | 053C3D40 |
| +0x12120 | rollover counter (`++` in 011F7180 L22) | 011F7180 |
| +0x1e690 / 0x1e698 | deferred resource-access record count/base (24-byte records; sorted by `>>0x1e` group, drained by ProcessDeferredRendererOperations 000227E0) | 011F7180 L26-60 |
| +0x1e6a0 bit0 | dispatch-enable bit read by 00920B80 | 00920B80 L48-51 |
| +0x48be0 / +0x48be8 | per-context lists of published wait / signal ticket records | 053C3D40 |

Globals: `RendererFrameEpoch` (u32, the label value), `RendererAggregateTicketRing` (u64 base; 32-byte slots, event-flag handle table at +0x830+8*thread), `g_gpuLabelBase` (label memory base, used by rollover's release-mem), `RetailUpdateThreadBufferIndex`, `RetiredConsoleSubmissionAccounting`, `RendererPackedSubmissionAccounting`.

The model is:
- Wait side (phase begin): GPU label compare `WaitRegMem(label @ record+0x50, ==RendererFrameEpoch)` on the context DCB (011F3230) plus a CPU-side CAS wait on the aggregate tick (state bits `<<0x30` of the thread/buffer index, wait via `sceKernelWaitEventFlag`). This is a cross-queue (graphics vs async compute) ordering gate on the camera/phase ticket record.
- Signal side (phase end): 053C3D40 writes `CbReleaseMem(label @ record+0x50, value=RendererFrameEpoch)` on the context (graphics DCB `0x28`-event release) after flushing deferred ops, and links the record on the context's signal list (+0x48be8). Record state `[rec+0x20]`: signalled=1, waited=2; a wait seeing 1 clears to 0 (consumed), and vice versa.
- Context rollover/finalization: 011F7180 ends the DCB segment with `CbReleaseMem(g_gpuLabelBase, 0xFFFFFFFFFFFFFFFE)` (a monotonic "retire" label, flags 0x30e) then DcbRewind / DcbJump / JumpPatchSetTarget, calls 000B44E0 to submit, then reacquires a segment via 000AF000 and redoes CondExec. 001399A0 is the same segment rollover on DCB out-of-space (callback slot at `C+0x12630`/`rdi[0x24c6]`).

Native equivalent: one Vulkan timeline semaphore per queue (graphics, async compute). Each ticket record maps to a (queue, value) pair. Begin = vkQueueSubmit wait on that pair (plus a CPU wait only if the recording thread cannot defer); End = signal the next value. RendererFrameEpoch is the value namespace for these labels; accumulating "retire" labels from rollover go to a separate retirement timeline (INFERENCE: tools/census r51/r54 treat 011F7180/000B44E0 as the console submit boundary; no native retire owner found).

## 1. Operations

### 1.1 BeginRenderPhaseJob 011F6070 (rdi=phase, esi=type, dl=wait)
1. Call site / gate: shared prefix of every phase job (MainView 0369E590, FG-VIS jobs 011F9F10/11FC350/11FD3C0/11FCAF0/11FDA10, type-22/42 jobs, colour picker 01317B80, decal hit 03180380, terrain 011F5060). The 011E1150 variant (BeginRetailEffectRenderPassJob, types 69..71) has the same prefix and an opaque-world arm. Tail-jumps to 011F9BC0.
2. Inputs: `[phase]+0x48` virtual call (runs stock), `phase+0xC` (phase id, -1 = none), globals `g_e383e9e` (default texture semantic), `g_e383ea8+0x28`, weak cells A3E9CC0/A3E9CD8/A3E9DA8, `E6B4650[(u8)[fs:-0x144]]` (phase id per thread), `phase+0x755==1` and `phase+0x760` (camera ticket record), `MapLegacyRangeToGroupClass(type)!=0x5B`.
3. GPU work: none directly. If `dl && phase[+0x755]==1 && class!=0x5B && phase[+0x760]` it calls 011E2EE0(phase[+0x760]).
4. 011E2EE0 (sub_11E2EE0, Hex-Rays): `v8 = byte_C08BB1E[RetailUpdateThreadBufferIndex.hi]==1 && ( ([fs:-240]&6) ? (BF6DD24&2)>>1 : ((BF6DD20&2) ? RendererPostDeviceFlag : 0) )`. If v8: `DcbWaitFrameEpochAndTicket(rec=[phase760+8], ctx=[fs:0]-0x28, &phase, 6499970)`; else the same context-state is acted on via 00265D70 (the scheduled-compute ACB emitter) with the lambda table (123540/47CB90/8541D90), i.e. the wait is done on the compute context. So the gate is the post-device/async-compute availability flags (byte C08BB1E[idx], BF6DD20/24 bit 1, RendererPostDeviceFlag).
5. 011F3230 DcbWaitFrameEpochAndTicket(rdi=record, rsi=ctx, rdx=visitor, rcx=callback): runs the callback with a 0x12d0-stride frame object (visitor over protected resources with DeclareResourceAccessVisitor semantics), sets `ctx+0x12124=1`, emits `DcbWaitRegMem(ctx+0x12610, ..., label=rdi[0xA] (record+0x50), ref=RendererFrameEpoch, mask=0xFFFFFFFF, poll 0x190)`, then the CPU aggregate-ticket wait loop and records `rdi` on the context's list. Live: 16 L16 notes say it is reached only via phase begin; wave-1 run5 sample counts not rechecked.
6. Outputs: ordering edge to later passes on the same context; ticket record linked.
7. Coverage: native `crates/skylinevice-arena-host/src/sched/native_render_phase.rs:1-60` already replaces 011F6070/011F61E0 and documents "sub_11E2EE0 camera ticket wait on the null context's frame epoch: no native effect". Stock effects other than the ticket wait and `[ctx+0x12124]=1`+`RecordResourceAccessBookkeeping 0023F890` are replayed. Cut point: keep 011F6070 as the cut (already is). The missing native part is: when `phase[+0x760]` is non-null and the gate flags are true, record a timeline wait in the native frame graph (`crates/sv-frame/src/frame_graph/job_table.rs`) instead of "no native effect". Do not call 011F3230 (it writes into the null context). Refusal is not needed: the wait has no console-visible side effect once the context is native.
8. Open facts: (a) value of `byte_C08BB1E[RetailUpdateThreadBufferIndex>>32]`, `BF6DD20`, `BF6DD24`, `RendererPostDeviceFlag` per frame in the live run, to know whether the compute-context branch is ever taken: probe `name main:011E2EF0 ...` reading those bytes; (b) `phase+0x755`/`+0x760` for MainView and FG-VIS jobs; (c) how often 011F3230's CPU wait loop actually blocks (`unknown_rax` CAS result at 011F3340..011F33F3).

### 1.2 BeginRetailEffectRenderPassJob 011E1150 (942 lines)
Same prefix as 1.1 (stores at 011E1259 call 011E2EE0), followed by a large effect-specific arm selected by jump table `jpt_11E12C7` (effects 69..71 and others) that rebinds globals (`g_c036a38/39`, `g_bf6df00/10/11`, retail weak cells) and RetailMeshletCullingUint5/6 roots. Native counterpart: `native_render_phase.rs:249` (shared prefix of 011F6070 and 011E1150(phase, 69..71, 0)) and `:318` (opaque arm). Not mapped beyond this: the jump-table arms were not decompiled for this spec.

### 1.3 End-of-phase ticket publish 053C3D40 RenderPhaseContextEndAndPublishTicket(dil = compute?)
1. Producer: end-of-frame/render job tail (INFERENCE: called once per context type by the frame finish; callers not enumerated here).
2. Flow: resolves C (`[fs:-0x28]` for rdi==0, `[fs:-0x3f0]` otherwise), builds the wrapper object (vtables RetailGfxContextWrapperVtable / RetailComputeContextWrapperVtable, allocated 0x10 from the thread allocator, cached in a per-context-id table `v3[0x1c79e72]`), then:
   - if `g_d03d871 != 0` (or the epoch/ticket compare fails at 053C3DE7/53C4457): for rdi==0 calls 0021CE00 with lambda table (123540/47CB90, 8541D90); for compute: `FlushDeferredOpsAndSignalTicketLabel`, 0021CE00 again, `ctx+0x12124=1`, `AcbWaitRegMem(ctx+0x121b0, label=rec+0x50 == RendererFrameEpoch)`, push on +0x48be0, state 2/0 toggle;
   - `BindRetailInterfaceRotatingFrameConstantRows(wrapper, 0x37)`; frame-constant record via vtable +0x118/+0x150 with `g_afd68f8`; sub_53c2980, sub_53c34d0;
   - for ctx type not 1/2 (`ctx+0x12192-1 > 1`): clears per-row dirty-tail table E3D1BE0 stride 0x18 ×RetailFrameDirtyTailTableRows, sets bit 40 of `ctx+0x20` for both contexts, sets `[E63A7EC+idx]=1`, 0249EF50; else `FlushRenderPhaseFrameConstants`;
   - if `g_d03d871!=0` and rdi!=0: `sub_21ea50`, `sub_2253f0`, `208620(…g_afd68c0/c8…)`, `sub_21e6d0`, `ctx+0x12124=1`, `[rec+0x20]=1`, flushes pending `ctx+0x1e230` (249ffb0), then **`CbReleaseMem(ctx+0x121b0, 0x28, 0,1,0, label=rec+0x50, 1, RendererFrameEpoch,...)`**: the signal; list push on +0x48be8.
3. GPU work: only the release-mem label write and the frame-constant rows. Nothing dispatches.
4. Consumers: the wait in 011F3230 (same label address `rec+0x50`, same value `RendererFrameEpoch`).
5. Coverage: no native owner found by grep (`053C3D40` absent from crates/tools except none). Proposal: cut at entry 053C3D40; native action = signal the camera ticket timeline value (queue = rdi) and replay the pure-CPU stores (dirty-tail clear, bit 40, `E63A7EC`) if the game core reads them; refuse nothing, since the stock body would dereference the null context at `v2+0x12110`. Constants rows via 0x37 go through the existing frame-constant owner (INFERENCE, not verified).
6. Open: `g_d03d871`, `g_afd68b0` record fields (+0x10 kind 2, +0x14 flags, +8 secondary record), RetailFrameDirtyTailTableRows live; probe `name main:053C3D40 rdi=...`.

### 1.4 FinishRenderPhaseComputePass 011FF620
Checks weak cells (RetailPostCameraFirst/Second, ThirdFinish, RetailFrameConstants), `([fs:-0x3f8]&1)` (async-compute-in-use byte); when set, ORs `0x10000000000` (bit 40 "context must flush") into `[ctx+0x20]` for `[fs:-0x28]` and `[fs:-0x3f0]` and runs ~36 call-outs (about 200 lines, not walked line by line; the rest are weak-profiler hooks `sub_0` and flag-gated). No dispatch in the head. Coverage: not found in crates by grep. Proposal: entry cut, replay only the TLS flag bytes; the ctx pointers are null so the stock `v3!=0` guard already skips (the guard is the engine's own, not ours). INFERENCE: only the bit-40 write matters for later 053C3D40-type consumers; confirm by a runtime read of `[fs:-0x3f8]` and `[ctx+0x20]`.

### 1.5 Shared compute emitter chain: RecordScheduledItemComputeDispatch 00920B80 (rdi=ctx, esi/edx/ecx=x/y/z)
1. Producer: ~hundreds of sites (SR 00921860, probes 063051F0/06308CA0/063144E0/0631E720/0632D750, puddle 011F2AD0, terrain 0354A0F0, MV-14 0091B310, geometry meshlet 00312A10, scheduled items via 002272E0 and 01319F00). Live 103 samples at 002E08E0 child.
2. Logic: `rdi[4]=0`; reads dirty mask (r13, `incoming_dirty & mask | compute_dirty`); if `dirty & 0x30000000000` (callback bits) and `rdi[0x2434]` (compute-state callback, ctx+0x121A0) is set, it increments the pending-state field `[ctx+0x12118]` by 0x4000000, calls the callback, decrements it, then runs 002E08E0 if `rdi[0x2477]` (state flush); if no callback bits and `r13!=0` run 002E08E0. Then `if (dirty & 0x700000f0ff) rdi[0x2476] |= 0x700000f0ff` (record dirty), `if (ctx+0x1e6a0 & 1) tailcall sceAgcCbDispatch(ctx+0x12610, x, y, z, flags)` else returns without packet.
3. Native: `prim/native_geometry/draw_ops.rs:33,53` maps 0x00920B80 to `GeomOp::Dispatch{groups}`, `prim/startup_menu_emitters.rs:123-135` `compute_pending_state_ok` honours the callback/enable branches, `post/native_post/temporal_record.rs:55-57` pins sites 062EBA61/062ECA4E, `vkcore/startup_compute_item*.rs` and `sv-frame/src/renderer_compute_item.rs` record scheduled items. 00920B80 is the cut point for all compute emitted by phase jobs (it holds x,y,z, the state shadow and the effect binding); 002E08E0 and 000AF2A0 below it are the state flush that the native recorder replaces.
4. Open: the live value of `ctx+0x1e6a0 &1` per site (probe at 00920C63) and of `ctx+0x121A0` callback.

### 1.6 EmitRetailComputeDispatchStateFlush 000AF2A0 / 002E08E0
000AF2A0 is a 0x4A00-byte DS-3 technique pass-list runner (32-byte pass entries) with an inlined DCB segment rollover and a call to 000B44E0 at 000B2FB4; callers are the type-22/42 jobs, FG-VIS jobs 011F9F10/11FC350/11FCAF0/11FD3C0/11FDA10, 011FBAB0, 021E5EE0 (wave-1 L01: 79 live samples). It is the highest producer with technique + pass list + state: native cut should be at the caller (the phase job), carrying `(technique, pass range, bound resources, dispatch dims)` to the Vulkan job, not at 000AF2A0 internals. Existing coverage per `entry cuts` of the phase jobs (native_render_phase.rs scope, row180 hooks `abi/startup_row180_effect_hooks.rs:45`). Not decompiled further here.

### 1.7 SubmitRendererCommandSpan 000B44E0
Callers: 0009B250 (000A5365), 000AF2A0 (000B2FB4), 002F7270 (002F87E2), 011F7180 (011F7771), 01315AA0 (01316544), 08521F70 FinalizeRetailPrimaryOutputFrame (08522217), 08BD10E0 FrameMarkerWorkerThreadEntry (08BD1EB2, 08BD24D2). Interprets queued deferred span bodies, `sceAgcDriverSubmitDcb` (000B4911), JumpPatch/EOP patch, recursion at 000B46B3. In world with a null context it is never reached by renderer bodies; tools/census (r28/r37/r51/r54/r62) already pin it as the console submit boundary. Native role: this is the timeline submit; a native Vulkan queue submit corresponds to it. No native owner exists (wave-1 L01 confirms "only tests"). Open: whether the world path still runs 08BD10E0/08521F70 stock (needs live read).

### 1.8 BindRenderPhaseDefaultState 011E6BB0 (1601 lines)
Shared prologue for phase jobs: `[fs:-0x20]` = camera, per-camera constant update via UpdateCameraConstantBinding 0196D630, memcpy of state, `RolloverRendererCommandContext` if ring full, writes RendererCommandRingSlotRecords. Native owner not located; likely subsumed by the phase-owner state (native_render_phase.rs TLS replay) (INFERENCE). Gates: `g_a3e9cc8` weak cell, `g_c036a39`, `RetailPendingReleaseCountThresholdSource`. Needs a separate walk.

### 1.9 DcbOutOfSpaceCallback 001399A0 and RolloverRendererCommandContext 011F7180
- 001399A0 (rdx=ctx): if the DCB has data: finalize CondExec/Nop, `DcbJump`, patch previous jump, set callback `[ctx+0x12630]=0x2546C0` (the next-segment callback), drop segment refcount at `+0x20`, then acquire the next 80-byte segment via the pool at 000AF000 (lock 0E3BED70). Purely DCB-memory bookkeeping with no GPU semantics: native Vulkan command buffers do not need it. It is only reachable when stock code records AGC packets, which does not occur once the producers above are cut.
- 011F7180(rdi=ctx, esi): drain deferred ops via sort + ProcessDeferredRendererOperations per group, `CbReleaseMem(g_gpuLabelBase,-2)`, DcbRewind/DcbJump/JumpPatchSetTarget, 000B44E0 submit, update RetiredConsoleSubmissionAccounting / RendererPackedSubmissionAccounting, 3DA6050 reacquire, CondExec re-arm. 451 callers. The native entry detour already serves every caller: `abi/startup_command_span.rs:227` (ROLLOVER detour, w2_15 census), `prim/native_geometry/lift_table.rs:77..213` (MD1/MD2 lift rows to 011F7180). Native action there should be "close the current native command batch/submit" and retire accounting; refused only when stock-owned accounting would be left inconsistent (`native_render_phase.rs` names this refusal).

## 2. Which emitter is the cut point per phase job

| Job family | Cut point | Reason |
|---|---|---|
| Any job starting with 011F6070/011E1150 | the Begin function (existing, native_render_phase.rs) | Holds phase, type, wait flag and camera ticket; whole synchronisation operation |
| End: 011F61E0 | existing native End | holds credit release |
| Frame tail 053C3D40 | its entry | holds both the signal and frame constant publication |
| Type-22 / 42 shadow-cascade jobs, FG-VIS 69/71/75/76, 011F9F10 | the phase job's own body is native; each pass becomes a technique pass-list (000AF2A0 args) | 000AF2A0 callers pass whole pass-lists; internals are DCB state flush |
| Any compute recorded outside | 00920B80 (draw_ops Dispatch) | already the shared dispatch primitive |
| Rollover | 011F7180 detour (existing) | single entry for 451 callers |

## 3. Open facts needing runtime reads
1. Gate bytes for 011E2EE0 (C08BB1E index, BF6DD20/24, RendererPostDeviceFlag) and the `phase+0x755`, `phase+0x760` fields.
2. `RendererFrameEpoch` and `rec+0x50` label values around phase begin/end (confirm begin and end use the same record).
3. `g_d03d871`, `g_afd68b0` (+0x10/+0x14) at 053C3D40.
4. `[fs:-0x3f8]`, `[ctx+0x20]` for 011FF620.
5. `ctx+0x1e6a0 &1` at 00920C5x per dispatch site.
