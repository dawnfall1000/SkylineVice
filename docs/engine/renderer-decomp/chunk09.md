# chunk09 narrative (functions 002E08E0, 002E2040, 002E88C0)

Layer split: 2 pass (2E2040, 2E88C0), 1 ctx (2E08E0); 0 sdk/resource/frame. All three are CPU engine code with heavily inlined state tracking, not thin AGC wrappers.

## Shared structure (renderer context a1 / TLS ctx at fs:[-0x28])
- ctx+0x12590 (75280) = DCB cmd buffer passed to AGC imports. ctx+0x1E690 (124560) = deferred operation count, 24-byte records at ctx+0x12690 (75408), drained by SortRetailDeferredOperationRecords + ProcessDeferredRendererOperations (000227E0) grouped by top 2 bits of the first dword.
- ctx+0x10 current shader/state object, ctx+0x20 pending dirty mask; accumulated dirty at ctx+0x12430/0x12438; bit 0x20000 = program changed; mask 0x700000F0FF = user-data groups. ctx+0x121A0 = pre-dispatch callback (called under a +0x4000000 CAS counter on *(ctx+74008) as reentrancy guard), ctx+0x121A8 its argument.
- Descriptor/user-data shadow: dwords at ctx+0x1E6A8 (124584), 8-byte refcounted legacy-pool pointers at ctx+0x1E6E8 (124648), min-dirty-slot tracked with vpminud at ctx+0x1E728/+0x1E72C/+0x1E748. Release idiom (repeated ~70 times, inlined): entry = RendererLegacyStorageBaseInput + 80*((ptr-base)/CommandSegmentSize); if --entry.refcount(+0x20)==0 push entry on the free list at ctx+74112/74120. These are legacy descriptor pool slots (0E3BED90 base).
- Each user-data write is: update shadow dword, update min-dirty, then CbSetShRegisterRangeDirect(ctx+0x12590, program->sh_list[+0x168/+0x178].base + slot, &shadow, n).
- DCB rollover (CbNopGetSize/SetNop/CondExecPatchSetEnd/DcbJump/JumpPatchSetTarget_0300/DcbCondExec) is inlined 3-4 times in 2E2040 around RolloverRendererCommandContext + CommandSegmentPool wait loops (RendererWorkerSemaphoreHandles, RetiredConsoleSubmissionAccounting): console-only segment management, no engine meaning.

## 2E88C0 / 2E0F30 (drawable model driver)
- Same algorithm; 2E88C0 has constant binding inlined. a1 drawable; +0x50+8*pass -> {ptr to array of mesh groups, u16 count at +8}; iterate backwards. Mesh group: +0x34 pass mask (tested against a4>>8), +0x33 table index, +0x36 geometry count (u16), +0x20 u16 array of geometry->shader index, +0x18 geometry record array (32 B each); bucket test: *(*(*(drawable+0x10)+0x10)+8*shaderIdx)+0x3C & a4. Filter a4==-1 = all.
- Calls 2E2040(meshgroup, geometryIndex,...) at 002E8C47 or sub_2DD270 at 002E920F (other geometry kind, same family as 2E2040: DrawIndirect/Dispatch).
- Per-geometry constants: scalar arg v = *(record) - RendererLegacyStorageBaseInput written as one user-data dword (the object-constants offset); transient shader constant records via PublishTransientShaderConstantRecord + sub_9308D0/92E0D0 (CPU SRT slot publishers; not AGC).
- TLS mirrors set around each draw: fs-0x9E8 current drawable, -0x9E0 mesh group, -0x12C0 geometry index (reset to -1 after).

## 2E2040 (geometry item draw)
- Item = *(a1+8)+8*a2: +8 table ptr, +0x10 draw-count record, +0x20 program, +0x38 flags, +0x40 vis record. Mode word xmmword_E3D1D30[lane] (lane = fs:[-0x144]): 1 compute, 2 indirect, 0 skip/fallback. Draw ordinal g_RetailVisibilityDrawOrdinalByThread[lane] is post-incremented per call and selects the 32-byte record in the per-lane indirect root (g_RetailVisibilityIndirectRootsByLane[ AB1FA10-lane value ], +0x18 = GPU address) -> DcbSetBaseIndirectArgs(0, addr) + DcbDrawIndirect(32*ordinal).
- Mode 1 sets four user-data dwords {ordinal, lane value AB1FA10[lane], count, 46} at the program's SH base and dispatches ceil(count/64) via CbDispatch or RecordScheduledItemComputeDispatch (second inlined copy near line 4960 uses WriteComputeScalarArguments).
- Non-visibility fallback: DrawRetailDirectIndexAuto(count+31>>5) when ctx byte 75219 >= 12 (32-lane mesh/auto path), else RendererDrawIndexed(index count). Meshlet tessellation variant: user data (lane<<21)|(6*ordinal) then EmitRetailDrawIndirectStateFlush_115B0(RetailMeshletTessellationIndirect4Root, 32*ordinal).
- Resource binding loop at ELF 2E6900-2E6FC0 copies 16-byte descriptors from view+0x18 into the shadow (readers guarded by ReaderChokes anchors 155-161 and f_table 2E6FA8); on PC the slots are null/host tokens, so these reads are exactly the reader choke points.
- References effect RetailVisibilityBufferLegacyEffect (0E3D1D40): technique via selector 0E3D1D48 (effect+0xC68 tables).

## Surprises
- Two inlined copies of the visibility logic in 2E2040 (lines ~1090-1420 and ~4800-5000) selected by the lane mode; so patching one arm is insufficient.
- 2E88C0's existing name ProcessDrawableModelVirtualOperation does not match; it is a pass geometry driver.
- Neither 2E2040 nor its three callers have any hook today; only passive reader guards sit inside 2E2040.

## Open questions
- Exact semantics of xmmword_E3D1D30 (who writes it, per-frame?) and of AB1FA10[lane] (value 'lane value'): need producer walk in the visibility-buffer module.
- Item field +0x38 gate 0x300000000000000 and byte 75219>=12 meaning (shader model / pipeline tier?).
- sub_2DD270 and sub_2D7A50 (other chunk) are siblings: need the join to confirm they share the item model.
- Whether mode 2's indirect root buffer is filled by a GPU cull compute pass in-engine (likely) and who owns it natively (needs buffer-lifetime owner).
