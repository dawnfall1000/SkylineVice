# chunk20 renderer static decompilation (4 functions)

Functions: 031DD2E0 (sdk), 0318C870 (frame), 032325E0 (pass, RT), 03180380 (pass, phase 36). TSV: chunk20.tsv, names: chunk20-names.tsv.

## Shared pattern: console context and labels
- ctx_gfx = *(fs:[0]-0x28), ctx_cs = *(fs:[0]-0x3F0). They are ENGINE structs (the engine reads/writes them freely); the DCB embedded at ctx+0x12610 (75280) and the ACB at ctx+0x121B0 (74160) are what the AGC calls take as `cb`. ctx+0x12110 (74000) = wrapper slot index, ctx+0x12124 (74020) = 'dirty' byte set before each primitive.
- Context wrappers: g_RetailContextInterfaceWrappers[ctx+0x12110] lazily created with sub_6B700(16): vtable RetailGfxContextWrapperVtable (ctx byte +0x12192 == 0) or RetailComputeContextWrapperVtable (1..2). Ctx byte 3 hits `int 41h` = INT 41 guard (decompiler artifact of the engine's own trap). `sub_853D700` is installed at ctx+0x12100.
- CbReleaseMem(cb, 40, 0, 1, cachePolicy, addr, dataSel 1, data, 0, 1, 0, 0) is used in 3 flavours here:
  1. frame-progress marker: addr = RendererFrameRecordingBankLabels(0E3BEE18) + 32*(18*HIDWORD(RendererFrameRecordingBankResetWord) + [ctx+0x1E838]); data = literal (0x29A5EE15 in 0318C870, 0x65555136 in 03180380); gated by a marker-enable byte stack at ctx+0x1218D..; native storage exists (sv-frame/startup_recording_labels.rs: 3 banks x 18 lanes x 32 B, same arithmetic).
  2. gfx epoch label: addr=[ticket+0x50], data=RendererFrameEpoch, after the deferred op list.
  3. compute-done label on the ACB (same shape).
- Async handoff (observed twice: 03180380@~2713-2830 and 032325E0@3480-3680): FlushDeferredOps (sort + ProcessDeferredRendererOperations in runs of equal [rec+0x18]>>30), CbReleaseMem(gfx, epoch) -> ticket ring (RendererAggregateTicketRing, CAS128 slots, sceKernelWaitEventFlag when occupied) -> AcbWaitRegMem(ACB, 0, func 5 (>=), 0, [ticketA+0x50], RendererFrameEpoch, mask FFFFFFFF, poll 400) -> compute work on ctx_cs wrapper -> CbReleaseMem(ACB, epoch) into ticketB. Tickets are 16-byte ring records in xmmword_BDB7B30 / ParticleAmbientNamedShellCell_D1C493E9; linked into lists at ctx+297952/297960.
- Owners that already exist: sv-frame/src/startup_sync_owner.rs (ReleaseMem/WaitRegMem), startup_acb_stream.rs, startup_sync_contexts.rs, startup_recording_labels.rs. cutcensus patches only 7 ReleaseMem call sites globally; none of the six ReleaseMem sites in this chunk (0318C99C, 0318CA69, 03180DDF, 03187C8C, 032365AE, 032368AB) are hooked; AcbWaitRegMem 03187AE8 and 032366E1 are.

## 031DD2E0 (Toolkit fill)
Not an engine function: Sony Toolkit memset/setUint using prebuilt compute programs AgcToolkitComputeProgramObject00..03/32 (cells 0E7C1EA8..). Variants (R9D=mask, a7=stride):
- a7!=0: typed program32, V# built via PackRetailBufferViewHardwareWords with format dword pair qword_9C81400[n-1]|qword_9C8C000[n-1], dispatch ((4*count/stride)+63)>>6.
- mask==0: program01 over count>>2 16-byte blocks (dispatch x=count>>2) then program00 for the count&3 tail dwords; guard `tail==0 || count>=0x40`.
- mask!=0: program03 / program02 (masked RMW; sv-prim refuses these).
Per-program SH state: CbSetShRegisterRangeDirect(dword_9EC67DC[stage]+firstSgpr, V#, n) + CbSetShRegistersDirect(prog+0x20 regs, prog+0x5C n) + CbDispatch only when prog+0x28 flags & 1. Return value = error code | constant sync flags (0x0D<<48, 0x02<<40, 0x08<<32).
Callers: 000227E0 (deferred ops), 001945B0 and 01989580 (clear paths, fill value = console clear word), 02CF6030 (per-mip loop). A native clear owner already exists (sv-prim startup_toolkit_ops.rs fill_dwords; depth arm 01989CBF). Count unit = DWORDS verified at callers (bytes>>2).

## 0318C870 RunInitialFrameSetup
Called by five scheduler callbacks every frame (0113C130, 05308C40, 05309A50, 06F64750, 06F684C0). Flow: SetupInitialFrameTargets(RendererStartupOwner,...) -> marker ReleaseMem -> menu lifecycle state (dword_E7BB5B0/5B4/5B8/610; MenuLifecycleInitialFrame08D55EB0) -> OR bit (1<<i), i=0..12, into three 5-dword rows of RetailFrameDirtyPhaseMasks(0C036A00) (rows at +0/+5/+10, indexed by camera bytes fs:[-0x144], fs:[-0x3F8]) -> for each dirty semantic bit (0,1,2,8,11,12 and 5) point the ctx constant-row slot (sub_92E0D0/sub_9308D0) at camera-indexed CPU tables and clear the bit -> UploadRetailRotatingFrameConstantRows + SelectRetailFrameRotatingRootBindings -> RendererCopyRegion loop over qword_C376C20 pending copies -> publish constant blob word_BF01080 into rotating root child. `sub_0` calls are the qword_A3E9CC0 / A3E9D68 console-shim thunks (null on a stock path).
Surprise: RetailFrameProgressMarkerMagic (0E3F5374, BSS zero in ELF) is compared with a different literal per function (0x29A5EE15 here, 0x65555136 in phase 36); only the matching function pushes the enable byte, others just read the stack top. Writer of the global not found; open.

## 032325E0 RunRetailRendererFrameWithRtUpdate
a1 = (a2!=0) from RunRetailFrameRendererJob (011E6B30: BeginRenderPhaseJob(RenderPhaseType37Instance, a2?78:37)); also SwitchRetailLegacyCommandRange(ctx,41). a1==0: ping-pong (dword_BDB7AA8, dword_BDB46E0) clear of per-frame RT 1808-byte-record lists, return. a1!=0: scene loop over g_rtSceneList (dword_BDB4714 scenes, 280-qword stride, RetailRtSceneRecordStorage) calling UpdateRetailRtSceneInstances(063F6350), creating BLAS owners, RegisterRetailRtGeometrySet, then PrepareRetailRtGeometrySourceRecords/BackingReferences over g_rtPendingBuildList, packed instance rows memcpy into rotating buffer qword_BDB0628 ((n<<6)+4n bytes), then the async handoff above and RecordRendererAccelerationStructureBuilds(063F4480) on the compute wrapper, PublishRetailRtSceneForSelectedCamera, BindRetailRtSceneResources.

## 03180380 phase 36 job
Thunk 03180370 <- RenderPhaseType36_BuildDrawList(019169F0) enqueues. BeginRenderPhaseJob(a1,36,1) then ranges 21,22,23 (one-time init dispatch guarded by byte_BED2284, ambient/particle shells sub_53C1560/1F80/2350/3D40), 26 (particle shared bank ring), 27 (async particle shell: gate byte_BE38040==1 && sub_6527CB0(); sync path sub_64252B0(gfxWrapper,0), async path flush+ticket+ACB wait+sub_64252B0(csWrapper,1)+ACB release), 28, 29 (UpdateProjDecalTrails_Candidate), 30, 31 (camera loop). 15x RecordScheduledItemComputeDispatch (00920B80), 6x UploadAndBindTransientBufferViewDcb, 43 resource access records. Only three AGC calls are inline. The rmap/r66 names (decal hit detection, ambient voxelization) are guesses; the ambient uniform upload detour at 03184B3A (payload at rbp-0x760, 0x120 bytes, to D0B54A8) proves part of it is the ambient grid; effect identity of the other dispatches is not decoded.

## Open questions
- Runtime value/writer of RetailFrameProgressMarkerMagic and whether the marker ReleaseMems ever execute.
- Workgroup shapes of Toolkit programs 00-03 (dispatch x counts are not group-size-normalised except typed).
- Per-effect identity of the 15 dispatches in phase 36 (needs RecordScheduledItemComputeDispatch caller census).
- Whether ticket records at BDB7B30 / D1C493E9 have native backing for [+0x50] label addresses (RecordingLabels does not own them).
