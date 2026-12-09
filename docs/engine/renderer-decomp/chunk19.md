# chunk19 narrative (3 functions, all pass layer, huge)
All three are render-JOB bodies, not primitives. They are entered as job callbacks (record layout in the queue: +0 next, +8 func, +16 phase object a1, +24 u64 flags with phase id in bits 32-39, +32 seq) through small jmp thunks.
- 02E33470 (thunk 02E33460): enqueued by BillboardDepthRenderPhase_PreBuildDrawList@06456BC0 (vslot 15 of 0A1BAA90) with flags 0x4100000000 -> phase id 0x41=65. Entry calls 011E1150(a1,65,0).
- 0315CB80 (thunk 0315CB70): registered inside BillboardDepthRenderPhase_Slot25@01917610 (lea at 0191884B). Entry calls 011E1150(a1,82,0) -> phase id 82.
- 030F2970: called directly from EmitRetailComputeDispatchStateFlush_1236D0@001236D0 (call 001267DB); guarded by a1==58 so it is phase 58 (ComputeRenderPhaseType58_BuildDrawList@01916750 registers 1236D0).
Naming caveat: the BillboardDepth names come from the enqueueing vtable (0A1BAA90) but the bodies are meshlet culling / lighting / weathering; the vtable seems to host several unrelated job registrations. Inferred.

## Context state (TLS fs:0-40 = ctx) offsets seen
+16 current technique, +32 dirty bits (low 16 effect-stage bits, 0x20000 SH-reg block, 0x700000F0FF compute set, 1<<40 reset), +74000 ctx index, +74008 ring header (CAS add 0x4000000 = in-callback lock), +74020 'dirty/used' byte, +74112/74120 retire list for descriptor slots (80B entries in RendererLegacyStorageBaseInput), +74136 current technique entry, +74160 ACB, +75280 DCB (cursor +75296, limit +75304, jump patch +75360, condexec +75376/75384), +75408 deferred op array (24B, count at +124560), +124584 descriptor slot table (8B per 2 slots), +124648 legacy storage, +124712 SH reg shadow count, +124760 user-data source tables, +124576 'dispatch pending' flag, +297952/297960 label lists. Effect object: +3168/+3176/+3184 technique tables (entry = 24B: tech = tbl3184[24*((tbl3176[sel]>>15)&0x1FF)+5]).
Resource view record: +8 resource ptr, +18 u32, +22 u16 => RecordResourceAccessBookkeeping(ctx,rw,res,(u32|u16<<32),tag 129/131/133).

## Console surface (all 3 functions)
Only CbDispatch(1,1,1)/(n) , CbSetShRegisterRangeDirect, DcbSetShRegistersIndirect, GetDataPacketPayloadAddress, 3x DCB rollover set (DcbJump, JumpPatchSetTarget_0300, CondExecPatchSetEnd, SetNop, CbNopGetSize, DcbCondExec), CbReleaseMem(label,epoch), AcbWaitRegMem(label,epoch). No draws or resource creation here: everything else is delegated to engine primitives (RecordScheduledItemComputeDispatch, RendererDrawAuto, RendererCopyRegion, Select*Target, ProcessDeferredRendererOperations).
The DCB rollover set is pure segmentation: needs no native owner, only that RolloverRendererCommandContext/DcbOutOfSpace never take the console path.
Label ReleaseMem/AcbWaitRegMem pairs implement async-compute vs gfx queue sync on RendererFrameEpoch; single Vulkan queue/timeline semaphore makes them no-ops or semaphore signals.

## Open
- RetailComputeContextWrapperVtable/RetailGfxContextWrapperVtable are relocated at runtime (static vtable dump at 0A3DC2C8 is zeros); wrapper slot semantics (+104,+144,+152,+176,+184,+200,+216,+360,+416,+424,+432,+544,+560) inferred from arguments only. Needs the runtime dump.
- 02E33470: meaning of the 8 queued items (meshlet culling) is from an effect xref only; whether the title enqueues any on retail path is unverified.
- 030F2970 and 0315CB80 stage reachability on the retail boot unverified; cutcensus shows only the AcbWaitRegMem call sites in 030F2970 patched.
