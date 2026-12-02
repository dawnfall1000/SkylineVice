"""Byte-guarded ELF-VA findings: wave 1c (census names, boundary aliases, zero-fill globals).

Headless arguments: apply|verify <exact-db.i64> <receipt.json>.
Code rows are the census and boundary primitive names (already in canonical; recorded as
repeatable-comment aliases). Data rows are the zero-fill globals left by wave 1b, each guarded by
a byte-backed RIP-relative reference in the ELF instead of original bytes at the data address.

Policy: a dummy or absent name is set. An existing name is preserved and the role is recorded
as a repeatable-comment alias. Name collisions and existing-name conflicts are listed in the
apply receipt and are not overwritten. Apply checks the database digest before any change and
saves once; verify reopens the saved database, checks its digest and exact persisted state, and
never saves.
"""

EXPECTED_DB_SHA256 = '31b00147e23250ac8089f3ae1422173e5ffdefa82be3fa3539f0af1885a57756'
EXPECTED_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

# (ELF VA, role, first six original bytes, evidence note)
WAVE1C_CODE = (
    (0x000227e0, "ProcessDeferredRendererOperations", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x00090520, "PublishTransientShaderConstantRecord", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x000b44e0, "SubmitRendererCommandSpan", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x000b55e0, "RunRetailRegularPostAdmissionOwner", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x001945b0, "MaterializeColorTargetClear", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0023f890, "RecordResourceAccessBookkeeping", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x00512b40, "RenderRetailTypeOneUiViewportContent", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x00513d50, "ProcessRetailUiOrderedPrimitiveRing", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0092a310, "BindRetailTextureSampledSemanticFromAuxiliary", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0113c130, "RenderRetailRegularCallback", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x011f7180, "RolloverRendererCommandContext", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01319f00, "RecordDoubleBufferedAggregateComputeBatch", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01988680, "SetupInitialFrameTargets", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x019889d0, "BeginRendererFrameRecording", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01989580, "PrepareSelectedRenderTargets", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01a1e520, "FinishRetailRegularFrameAndRunCpuTail", "554889e5e8c7",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01a1ffa0, "DrawRetailUiPreparedPrimitiveBatches", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bc4120, "ConstructInitialAuxiliaryTargetViews", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bc71c0, "BuildAuxiliaryColorTargetView", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bc7e10, "CreateColorTargetBacking", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bc9780, "ConstructTextureViewOfExistingBacking", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bcadb0, "CreateRetailNormalizedTextureView", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x01bcc370, "InitializeTargetResourceRegistryEntry", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x024a0420, "BuildScheduledComputeItemBatches", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x02525260, "AcquireRetailRow180AlphaResolveConfigurations", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x025d58d0, "CreateRetailTypedDisplayGridBuffer", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x029a17c0, "InitializeStockRetailPostFxFootageOwner", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x02f38dc0, "ConstructRetailNamedRecordRegistryShell", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x02f5f0c0, "CompositeRetailSelectedColorIntoOutput", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x02fe2440, "PackRetailUiMeshBatchIntoCache", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0318c870, "RunInitialFrameSetup", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0374d1c0, "PopulateTextureAndSamplerCpuBlock", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x03837d00, "RenderFrameWithTemporalReconstruction", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x038656c0, "RetireRetailDisplayGridBufferBanks", "554889e5488b",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x03868aa0, "RetainRetailRow179PostFxPairedViews", "554889e55350",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x038691a0, "CreateRetailLocalExposureLuminanceTargets", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x03948fc0, "RequireRetailRegisteredShaderEffect", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x03fcfed0, "AllocateRetailRow179PostFxImageBank", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0417c020, "PopulateDisplayCapabilities", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x04236b30, "BuildSceneRenderTargets", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x05307ac0, "HandoffToRetailRegularRenderer", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x05309a50, "RenderRetailStartupCallback", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x05c7e740, "InitializeRetailMapGeometryBankSlots", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x062e6c60, "RecordPsmlReconstruction", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x063ef440, "InitUnitQuadGeometry", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x064d2a90, "RunRetailModeTwoGeometryInitializer", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08514dc0, "InternShaderStageCombination", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08517340, "BuildColorTargetViewDescriptor", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08521f70, "FinalizeRetailPrimaryOutputFrame", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0852235d, "RetireRetailFrameResultAndAdvance", "e8ae588cfae8",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x0852fa50, "ResetTransientRendererMappings", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08530c20, "PlanAndMapTransientRendererResources", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x085365e0, "CopyRetailTextureSampledViewDescriptor", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08aaf360, "InitializeRetailFixedCpuResourceArena", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08bbcf30, "RunRetailModeZeroWorkerChild", "554889e54157",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08d84d60, "LoadRetailTextureSampledViewFromAuxiliary", "488b4628488b",
     "Census name already in canonical; repeatable alias from target/census/census.md and readers.md."),
    (0x08f669a0, "sceKernelAllocateMainDirectMemory", "ff25e2384801",
     "Boundary import libkernel NID B+vc2AO2Zrc; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:328 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2100 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f669b0, "sceKernelReleaseDirectMemory", "ff25da384801",
     "Boundary import libkernel NID MBuItvba6z8; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:494 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2155 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f669e0, "sceKernelReserveVirtualRange", "ff25c2384801",
     "Boundary import libkernel NID 7oxv3PPCumo; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:504 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2517 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f669f0, "sceKernelAllocateDirectMemory", "ff25ba384801",
     "Boundary import libkernel NID rTXw65xmLIA; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:314 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2092 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f66a00, "sceKernelGetDirectMemorySize", "ff25b2384801",
     "Boundary import libkernel NID pO96TwzOm5E; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:388 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:1893 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f66a10, "sceKernelMapDirectMemory", "ff25aa384801",
     "Boundary import libkernel NID L-Q3LEjIbgA; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:396 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2333 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f66a20, "sceKernelMunmap", "ff25a2384801",
     "Boundary import libkernel NID cQke9UuBQOk; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:457 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:1862 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f66d90, "sceAjmModuleRegister", "ff25ea364801",
     "Boundary import libSceAjm NID Q3dyFuwGn64; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2084 (stub); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:650 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66da0, "sceAjmModuleUnregister", "ff25e2364801",
     "Boundary import libSceAjm NID Wi7DtlLV+KI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2091 (stub); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:678 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66db0, "sceAjmInstanceCreate", "ff25da364801",
     "Boundary import libSceAjm NID AxoDrINp4J8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2110 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:684 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66dc0, "sceAjmInstanceDestroy", "ff25d2364801",
     "Boundary import libSceAjm NID RbLbuKv8zho; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2136 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:717 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66dd0, "sceAjmBatchJobDecode", "ff25ca364801",
     "Boundary import libSceAjm NID 39WxhR-ePew; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2306 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:833 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66de0, "sceAjmBatchJobInitialize", "ff25c2364801",
     "Boundary import libSceAjm NID ezM2OhNxzck; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2193 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:804 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66df0, "sceAjmBatchJobClearContext", "ff25ba364801",
     "Boundary import libSceAjm NID uJ3m8INuikg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2202 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:821 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e00, "sceAjmBatchJobDecodeSplit", "ff25b2364801",
     "Boundary import libSceAjm NID SJ3i0DXP8vg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2310 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:868 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e50, "sceAjmBatchInitialize", "ff258a364801",
     "Boundary import libSceAjm NID MmpF1XsQiHw; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2182 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:741 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e60, "sceAjmBatchStart", "ff2582364801",
     "Boundary import libSceAjm NID 5tOfnaClcqM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2335 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:757 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e70, "sceAjmBatchWait", "ff257a364801",
     "Boundary import libSceAjm NID -qLsfDAywIY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2371 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:776 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e80, "sceAjmInitialize", "ff2572364801",
     "Boundary import libSceAjm NID dl+4eHSzUu4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2066 (implemented); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:631 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66e90, "sceAjmFinalize", "ff256a364801",
     "Boundary import libSceAjm NID MHur6qCsUus; AnyPS5 external/AnyPS5/core/libs/prx/libSceAjm.native/src/Ajm.cpp:2079 (stub); KytyPS5 _ref/KytyPS5/src/libs/ajm.cpp:644 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ea0, "sceAudioOutOpen", "ff2562364801",
     "Boundary import libSceAudioOut NID ekNvsT22rsY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:561 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audio.cpp:852 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66eb0, "sceAudioOutOutput", "ff255a364801",
     "Boundary import libSceAudioOut NID QOQtbeDqsT4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:607 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audio.cpp:993 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ec0, "sceAudioOutClose", "ff2552364801",
     "Boundary import libSceAudioOut NID s1--uE9mBFw; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:593 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audio.cpp:904 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ed0, "sceAudioOutSetVolume", "ff254a364801",
     "Boundary import libSceAudioOut NID b+uAV89IlxE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:675 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audio.cpp:952 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ee0, "sceAudioOutSetMixLevelPadSpk", "ff2542364801",
     "Boundary import libSceAudioOut NID wVwPU50pS1c; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:824 (implemented); KytyPS5 - (absent); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ef0, "sceAudioOut2PortCreate", "ff253a364801",
     "Boundary import libSceAudioOut2 NID JK2wamZPzwM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Port.cpp:219 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:647 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f00, "sceAudioOut2PortGetState", "ff2532364801",
     "Boundary import libSceAudioOut2 NID gatEUKG+Ea4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Port.cpp:297 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:849 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f10, "sceAudioOut2PortSetAttributes", "ff252a364801",
     "Boundary import libSceAudioOut2 NID 8XTArSPyWHk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Port.cpp:315 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:761 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f20, "sceAudioOut2Initialize", "ff2522364801",
     "Boundary import libSceAudioOut2 NID g2tViFIohHE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut.cpp:551 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:436 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f30, "sceAudioOut2ContextResetParam", "ff251a364801",
     "Boundary import libSceAudioOut2 NID t5YrizufpQc; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:524 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:442 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f40, "sceAudioOut2ContextQueryMemory", "ff2512364801",
     "Boundary import libSceAudioOut2 NID pDmme7Bgm6E; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:514 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:461 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f50, "sceAudioOut2ContextCreate", "ff250a364801",
     "Boundary import libSceAudioOut2 NID 0x6o1VVAYSY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:364 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:479 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f60, "sceAudioOut2ContextSetAttributes", "ff2502364801",
     "Boundary import libSceAudioOut2 NID 4dq2rblWlg0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:536 (stub); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:556 (stub); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f70, "sceAudioOut2UserCreate", "ff25fa354801",
     "Boundary import libSceAudioOut2 NID xywYcRB7nbQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2User.cpp:32 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:896 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f80, "sceAudioOut2Set3DLatency", "ff25f2354801",
     "Boundary import libSceAudioOut2 NID TViD1EZXkNI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2System.cpp:24 (stub); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:989 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66f90, "sceAudioOut2GetSpeakerArrayMemorySize", "ff25ea354801",
     "Boundary import libSceAudioOut2 NID G1YOKDJYX2Y; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2SpeakerArray.cpp:190 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audioSpeakerArray.cpp:232 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66fa0, "sceAudioOut2SpeakerArrayCreate", "ff25e2354801",
     "Boundary import libSceAudioOut2 NID +k91hoTuoA8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2SpeakerArray.cpp:108 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audioSpeakerArray.cpp:238 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66fb0, "sceAudioOut2UserDestroy", "ff25da354801",
     "Boundary import libSceAudioOut2 NID IaZXJ9M79uo; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2User.cpp:59 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:909 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66fc0, "sceAudioOut2ContextDestroy", "ff25d2354801",
     "Boundary import libSceAudioOut2 NID on6ZH7Abo10; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:399 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:524 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66fd0, "sceAudioOut2SpeakerArrayDestroy", "ff25ca354801",
     "Boundary import libSceAudioOut2 NID erCWQR5eKiQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2SpeakerArray.cpp:124 (implemented); KytyPS5 _ref/KytyPS5/src/libs/audioSpeakerArray.cpp:253 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66fe0, "sceAudioOut2ContextAdvance", "ff25c2354801",
     "Boundary import libSceAudioOut2 NID PE2zHMqLSHs; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:337 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:566 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f66ff0, "sceAudioOut2ContextPush", "ff25ba354801",
     "Boundary import libSceAudioOut2 NID aII9h5nli9U; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp:447 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:583 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f67000, "sceAudioOut2GetSpeakerInfo", "ff25b2354801",
     "Boundary import libSceAudioOut2 NID DImz2Ft9E2g; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2SpeakerArray.cpp:197 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:952 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f67030, "sceAudioOut2PortDestroy", "ff259a354801",
     "Boundary import libSceAudioOut2 NID cd+Rtw+D1x8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Port.cpp:285 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAudio2.cpp:738 (implemented); kind audio. Source: target/census/boundary.tsv."),
    (0x08f677e0, "sceKernelMprotect", "ff25c2314801",
     "Boundary import libkernel NID vSMAm3cxYTY; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:451 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2993 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f67810, "sceKernelVirtualQuery", "ff25aa314801",
     "Boundary import libkernel NID rVjRvHJ0X6c; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:606 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2677 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f67890, "sceVideoOutOpen", "ff256a314801",
     "Boundary import libSceVideoOut NID Up36PTk687E; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:131 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1207 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f678a0, "sceVideoOutGetOutputStatus", "ff2562314801",
     "Boundary import libSceVideoOut NID utPrVdxio-8; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:255 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1700 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f678c0, "sceVideoOutClose", "ff2552314801",
     "Boundary import libSceVideoOut NID uquVH4-Du78; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:150 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1216 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f678d0, "sceVideoOutSetBufferAttribute2", "ff254a314801",
     "Boundary import libSceVideoOut NID PjS5uASwcV8; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Buffer.cpp:136 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1222 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f678e0, "sceVideoOutRegisterBuffers2", "ff2542314801",
     "Boundary import libSceVideoOut NID rKBUtgRrtbk; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Buffer.cpp:186 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1312 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f678f0, "sceVideoOutSetFlipMaster", "ff253a314801",
     "Boundary import libSceVideoOut NID WkYtyOg30do; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:328 (NotImplemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1195 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f67900, "sceVideoOutSetGlobalBlendSpace", "ff2532314801",
     "Boundary import libSceVideoOut NID pA8xxaySl7A; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:575 (stub); KytyPS5 - (absent); kind present. Source: target/census/boundary.tsv."),
    (0x08f67910, "sceVideoOutSubmitChangeBufferAttribute2", "ff252a314801",
     "Boundary import libSceVideoOut NID HuViW4HnrOw; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Buffer.cpp:338 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1437 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f67930, "sceVideoOutAddFlipEvent", "ff251a314801",
     "Boundary import libSceVideoOut NID HXzjK9yI30k; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Event.cpp:115 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1279 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f67950, "sceVideoOutLatencyControlWaitBeforeInput", "ff250a314801",
     "Boundary import libSceVideoOut NID eb-gvTYQcoY; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:456 (stub); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1868 (stub); kind sync. Source: target/census/boundary.tsv."),
    (0x08f67960, "sceVideoOutLatencyMeasureSetStartPoint", "ff2502314801",
     "Boundary import libSceVideoOut NID MCJ8SkzsQxY; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:465 (stub); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1879 (stub); kind other. Source: target/census/boundary.tsv."),
    (0x08f67970, "sceVideoOutSubmitFlip", "ff25fa304801",
     "Boundary import libSceVideoOut NID U46NwOiJpys; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Buffer.cpp:414 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1507 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f67980, "sceVideoOutGetFlipStatus", "ff25f2304801",
     "Boundary import libSceVideoOut NID SbU3dwp80lQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:209 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1570 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f67990, "sceVideoOutUnregisterBuffers", "ff25ea304801",
     "Boundary import libSceVideoOut NID N5KDtkIjjJ4; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Buffer.cpp:371 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1479 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f679a0, "sceVideoOutClearFlipMaster", "ff25e2304801",
     "Boundary import libSceVideoOut NID T0ynQY3mH-0; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:336 (NotImplemented); KytyPS5 - (absent); kind present. Source: target/census/boundary.tsv."),
    (0x08f679d0, "sceKernelMapDirectMemory2", "ff25ca304801",
     "Boundary import libkernel NID BQQniolj9tQ; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:407 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2340 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f679f0, "sceKernelMtypeprotect", "ff25ba304801",
     "Boundary import libkernel NID 9bfdLIyuwCY; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/DirectMemory/Export.cpp:633 (implemented); KytyPS5 _ref/KytyPS5/src/kernel/memory.cpp:2999 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f67a00, "sceVideoOutSetFlipRate", "ff25b2304801",
     "Boundary import libSceVideoOut NID CBiu4mCE1DA; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Output.cpp:195 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1254 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f67a30, "sceVideoOutDeleteFlipEvent", "ff259a304801",
     "Boundary import libSceVideoOut NID -Ozn0F1AFRg; AnyPS5 external/AnyPS5/core/libs/prx/libSceVideoOut/src/Event.cpp:151 (implemented); KytyPS5 _ref/KytyPS5/src/graphics/presentation/videoOut.cpp:1274 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68a80, "sceKernelAprResolveFilepathsWithPrefixToIdsAndFileSizes", "ff2572284801",
     "Boundary import libkernel NID w5fcCG+t31g; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1113 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:422 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68a90, "sceKernelAprResolveFilepathsWithPrefixToIdsAndFileSizesForEach", "ff256a284801",
     "Boundary import libkernel NID C+Khtbbx2g8; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1195 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:460 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68aa0, "sceKernelAprGetFileStat", "ff2562284801",
     "Boundary import libkernel NID ApkYaHb8Sek; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1130 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:366 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68ab0, "sceKernelAprSubmitCommandBuffer", "ff255a284801",
     "Boundary import libkernel NID eE4Szl8sil8; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1162 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:478 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68ac0, "sceKernelAprSubmitCommandBufferAndGetResult", "ff2552284801",
     "Boundary import libkernel NID ASoW5WE-UPo; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1171 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:469 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68ad0, "sceKernelAprWaitCommandBuffer", "ff254a284801",
     "Boundary import libkernel NID rqwFKI4PAiM; AnyPS5 external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp:1177 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:496 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68b70, "sceAmprCommandBufferConstructor", "ff25fa274801",
     "Boundary import libSceAmpr NID 8aI7R7WaOlc; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:629 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1300 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68b80, "sceAmprCommandBufferDestructor", "ff25f2274801",
     "Boundary import libSceAmpr NID GuchCTefuZw; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:637 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1334 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68b90, "sceAmprCommandBufferReset", "ff25ea274801",
     "Boundary import libSceAmpr NID baQO9ez2gL4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:699 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1378 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68ba0, "sceAmprCommandBufferSetBuffer", "ff25e2274801",
     "Boundary import libSceAmpr NID N-FSPA4S3nI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:710 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1347 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68bb0, "sceAmprCommandBufferGetBufferBaseAddress", "ff25da274801",
     "Boundary import libSceAmpr NID RPCAhx-aabE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:642 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1679 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68bc0, "sceAmprCommandBufferGetCurrentOffset", "ff25d2274801",
     "Boundary import libSceAmpr NID GnxKOHEawhk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:648 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1653 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68bd0, "sceAmprCommandBufferWaitOnCounter_04_00", "ff25ca274801",
     "Boundary import libSceAmpr NID cQb8Zr8Q0Y0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:742 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1818 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68be0, "sceAmprCommandBufferWriteAddress_04_00", "ff25c2274801",
     "Boundary import libSceAmpr NID j0+3uJMxYJY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:760 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1848 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68bf0, "sceAmprCommandBufferWriteCounter_04_00", "ff25ba274801",
     "Boundary import libSceAmpr NID jK+yuYCI7MA; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:771 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1863 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c00, "sceAmprAprCommandBufferConstructor", "ff25b2274801",
     "Boundary import libSceAmpr NID a8uLzYY--tM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:445 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1312 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c10, "sceAmprAprCommandBufferDestructor", "ff25aa274801",
     "Boundary import libSceAmpr NID Qs1xtplKo0U; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:455 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1327 (stub); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c20, "sceAmprAprCommandBufferReadFile", "ff25a2274801",
     "Boundary import libSceAmpr NID mQ16-QdKv7k; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:478 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:1430 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c30, "sceAmprAmmCommandBufferConstructor", "ff259a274801",
     "Boundary import libSceAmpr NID EDq5bqCqYpA; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:893 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:983 (stub); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c40, "sceAmprAmmCommandBufferDestructor", "ff2592274801",
     "Boundary import libSceAmpr NID pvUFDOHilnE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:900 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:990 (stub); kind command. Source: target/census/boundary.tsv."),
    (0x08f68c50, "sceAmprAmmCommandBufferMapAsPrt", "ff258a274801",
     "Boundary import libSceAmpr NID ZJCgt+aPHAU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1028 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2180 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68c60, "sceAmprAmmCommandBufferAllocatePaForPrt", "ff2582274801",
     "Boundary import libSceAmpr NID d3lKWPM6odc; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1035 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2197 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68c70, "sceAmprAmmCommandBufferUnmapToPrt", "ff257a274801",
     "Boundary import libSceAmpr NID 3A2X6OCHtnA; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1051 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2242 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68c80, "sceAmprAmmGetVirtualAddressRanges", "ff2572274801",
     "Boundary import libSceAmpr NID wkQR9+xTFKY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1072 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2294 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68c90, "sceAmprAmmGiveDirectMemory", "ff256a274801",
     "Boundary import libSceAmpr NID Q07J7XpvhrU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1068 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2278 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68ca0, "sceAmprAmmSubmitCommandBuffer", "ff2562274801",
     "Boundary import libSceAmpr NID lwS-7y3jcBI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp:1090 (implemented); KytyPS5 _ref/KytyPS5/src/libs/libAmpr.cpp:2337 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68d50, "sceAgcGetRegisterDefaults2", "ff250a274801",
     "Boundary import libSceAgc NID 2JtWUUiYBXs; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/RegisterDefaults.cpp:20 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:334 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68d60, "sceAgcInit_0090", "ff2502274801",
     "Boundary import libSceAgc NID 23LRUSvYu1M; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Init.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:318 (implemented); kind other. Source: target/census/boundary.tsv."),
    (0x08f68d70, "sceAgcGetRegisterDefaults2Internal", "ff25fa264801",
     "Boundary import libSceAgc NID wRbq6ZjNop4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/RegisterDefaults.cpp:24 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:343 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68d80, "sceAgcGetIsTrinityMode", "ff25f2264801",
     "Boundary import libSceAgc NID BfBDZGbti7A; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/Platform.cpp:11 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1587 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68d90, "sceAgcDriverSubmitDcb", "ff25ea264801",
     "Boundary import libSceAgcDriver NID UglJIZjGssM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/Submit/src/Dcb.cpp:160 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4218 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68da0, "sceAgcDriverSubmitAcb", "ff25e2264801",
     "Boundary import libSceAgcDriver NID gSRnr79F8tQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/Submit/src/Acb.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4342 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68db0, "sceAgcSuspendPoint", "ff25da264801",
     "Boundary import libSceAgc NID h9z6+0hEydk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/Suspend.cpp:11 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1513 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68dc0, "sceAgcJumpPatchSetTarget_0300", "ff25d2264801",
     "Boundary import libSceAgc NID Ikfdt-rIqCE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/Jump.cpp:31 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2541 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68dd0, "sceAgcSetCxRegIndirectPatchSetAddress", "ff25ca264801",
     "Boundary import libSceAgc NID vcmNN+AAXnY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/IndirectRegisters.cpp:17 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:887 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68de0, "sceAgcSetCxRegIndirectPatchAddRegisters", "ff25c2264801",
     "Boundary import libSceAgc NID d-6uF9sZDIU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/IndirectRegisters.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:971 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68df0, "sceAgcSetUcRegIndirectPatchSetAddress", "ff25ba264801",
     "Boundary import libSceAgc NID 6lNcCp+fxi4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/IndirectRegisters.cpp:47 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:919 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e00, "sceAgcSetUcRegIndirectPatchAddRegisters", "ff25b2264801",
     "Boundary import libSceAgc NID vRoArM9zaIk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/IndirectRegisters.cpp:42 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:995 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e10, "sceAgcCondExecPatchSetEnd", "ff25aa264801",
     "Boundary import libSceAgc NID ORWsxIbk4TE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/CondExec.cpp:44 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3567 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e20, "sceAgcAsyncCondExecPatchSetEnd", "ff25a2264801",
     "Boundary import libSceAgc NID k-JpyR2dYAM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/CondExec.cpp:52 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3567 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e30, "sceAgcRewindPatchSetRewindState", "ff259a264801",
     "Boundary import libSceAgc NID ziVA3whp3p4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/Rewind.cpp:24 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3559 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e40, "sceAgcSetNop", "ff2592264801",
     "Boundary import libSceAgc NID K2mciNVxUCE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/Nop.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3512 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68e50, "sceAgcGetDataPacketPayloadAddress_0090", "ff258a264801",
     "Boundary import libSceAgc NID V++UgBtQhn0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/PacketInfo.cpp:22 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1430 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68e60, "sceAgcQueueEndOfPipeActionPatchAddress", "ff2582264801",
     "Boundary import libSceAgc NID 0fWWK5uG9rQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/QueueEndOfPipeAction.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3779 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68e70, "sceAgcQueueEndOfPipeActionPatchData", "ff257a264801",
     "Boundary import libSceAgc NID MlEw1feXcjg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/QueueEndOfPipeAction.cpp:33 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3803 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68e80, "sceAgcAcquireMemSetEngine", "ff2572264801",
     "Boundary import libSceAgc NID W0WEyog0f74; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Patch/src/WaitRegMem.cpp:118 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3563 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68e90, "sceAgcDriverRegisterOwner", "ff256a264801",
     "Boundary import libSceAgcDriver NID X-Nm5KLREeg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/Resource/src/Registration.cpp:27 (stub); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1634 (stub); kind resource_create. Source: target/census/boundary.tsv."),
    (0x08f68ea0, "sceAgcDriverRegisterResource", "ff2562264801",
     "Boundary import libSceAgcDriver NID W5z4eZrjEas; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/Resource/src/Registration.cpp:33 (stub); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1640 (stub); kind resource_create. Source: target/census/boundary.tsv."),
    (0x08f68eb0, "sceAgcDriverSetTFRing", "ff255a264801",
     "Boundary import libSceAgcDriver NID XlNp7jzGiPo; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/State/src/Configuration.cpp:52 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4415 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68ec0, "sceAgcDriverSetHsOffchipParam", "ff2552264801",
     "Boundary import libSceAgcDriver NID MM4IZSEYytQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgcDriver/State/src/Configuration.cpp:34 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4428 (implemented); kind memory. Source: target/census/boundary.tsv."),
    (0x08f68ed0, "sceAgcDebugRaiseException", "ff254a264801",
     "Boundary import libSceAgc NID T6xuVw0KUJo; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/Debug.cpp:16 (stub); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1936 (stub); kind other. Source: target/census/boundary.tsv."),
    (0x08f68ee0, "sceAgcCreateShader", "ff2542264801",
     "Boundary import libSceAgc NID f3dg2CSgRKY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Shader/src/CreateShader.cpp:16 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:598 (implemented); kind resource_create. Source: target/census/boundary.tsv."),
    (0x08f68ef0, "sceAgcGetFusedShaderSize_0080", "ff253a264801",
     "Boundary import libSceAgc NID dolOmWH+huQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/ShaderFusion.cpp:407 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:664 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68f00, "sceAgcFuseShaderHalves_0200", "ff2532264801",
     "Boundary import libSceAgc NID fd5Bp5tGTgo; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Misc/src/ShaderFusion.cpp:356 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:798 (implemented); kind resource_create. Source: target/census/boundary.tsv."),
    (0x08f68f10, "sceAgcCreateInterpolantMapping_10000", "ff252a264801",
     "Boundary import libSceAgc NID dbOlWdppb4o; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Shader/src/InterpolantMapping.cpp:164 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1354 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f68f20, "sceAgcCreatePrimState", "ff2522264801",
     "Boundary import libSceAgc NID D9sr1xGUriE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Shader/src/PrimState.cpp:29 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1025 (implemented); kind descriptor. Source: target/census/boundary.tsv."),
    (0x08f68f30, "sceAgcCbDispatch", "ff251a264801",
     "Boundary import libSceAgc NID k3GhuSNmBLU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Dispatch.cpp:11 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1706 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68f40, "sceAgcCbReleaseMem", "ff2512264801",
     "Boundary import libSceAgc NID wr23dPKyWc0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Sync.cpp:25 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1944 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68f50, "sceAgcCbNop", "ff250a264801",
     "Boundary import libSceAgc NID LtTouSCZjHM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Sync.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1686 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68f60, "sceAgcCbSetShRegisterRangeDirect", "ff2502264801",
     "Boundary import libSceAgc NID n2fD4A+pb+g; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Registers.cpp:26 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1819 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68f70, "sceAgcCbSetShRegistersDirect", "ff25fa254801",
     "Boundary import libSceAgc NID UZbQjYAwwXM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Registers.cpp:39 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1907 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68f80, "sceAgcCbNopGetSize", "ff25f2254801",
     "Boundary import libSceAgc NID t7PlZ9nt5Lc; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Sync.cpp:17 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1702 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68f90, "sceAgcCbQueueEndOfPipeActionGetSize", "ff25ea254801",
     "Boundary import libSceAgc NID hL7C0IRpWZI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Cb/src/Sync.cpp:21 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1995 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f68fa0, "sceAgcAcbAcquireMem", "ff25e2254801",
     "Boundary import libSceAgc NID KT-hTp-Ch14; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Memory.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2951 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68fb0, "sceAgcAcbCondExec", "ff25da254801",
     "Boundary import libSceAgc NID qyM2bxYFPAk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Sync.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2995 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68fc0, "sceAgcAcbDispatchIndirect", "ff25d2254801",
     "Boundary import libSceAgc NID j3EtxFkSIhQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Dispatch.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3162 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68fd0, "sceAgcAcbEventWrite", "ff25ca254801",
     "Boundary import libSceAgc NID cFazmnXpJOE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Sync.cpp:31 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2882 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f68fe0, "sceAgcAcbJump", "ff25c2254801",
     "Boundary import libSceAgc NID e1DFTg+Sd8U; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Control.cpp:47 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3006 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f68ff0, "sceAgcAcbWriteData", "ff25ba254801",
     "Boundary import libSceAgc NID eZ4+17OQz4Q; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Memory.cpp:57 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3191 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69000, "sceAgcAcbWaitRegMem", "ff25b2254801",
     "Boundary import libSceAgc NID htn36gPnBk4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Sync.cpp:23 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3947 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f69010, "sceAgcAcbAcquireMemGetSize", "ff25aa254801",
     "Boundary import libSceAgc NID ewobAQeMo5k; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Memory.cpp:17 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2957 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69020, "sceAgcAcbAtomicMemGetSize", "ff25a2254801",
     "Boundary import libSceAgc NID da1Sm8-QDoU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Memory.cpp:41 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2878 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69030, "sceAgcAcbCondExecGetSize", "ff259a254801",
     "Boundary import libSceAgc NID ozKzBP4aki4; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Sync.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3000 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69040, "sceAgcAcbJumpGetSize", "ff2592254801",
     "Boundary import libSceAgc NID b-oySn+G2tE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Control.cpp:51 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3027 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69050, "sceAgcAcbEventWriteGetSize", "ff258a254801",
     "Boundary import libSceAgc NID Y-5vneiBtzk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Sync.cpp:37 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2900 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69060, "sceAgcAcbRewindGetSize", "ff2582254801",
     "Boundary import libSceAgc NID 0ZOG0jc9nRg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/Acb/src/Control.cpp:71 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3039 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69070, "sceAgcDcbAcquireMem", "ff257a254801",
     "Boundary import libSceAgc NID 57labkp+rSQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Memory.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2904 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f69080, "sceAgcDcbContextStateOp_0100", "ff2572254801",
     "Boundary import libSceAgc NID qj7QZpgr9Uw; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/ContextState.cpp:34 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:1531 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69090, "sceAgcDcbCondExec", "ff256a254801",
     "Boundary import libSceAgc NID BIPexNBSGog; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2963 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690a0, "sceAgcDcbJump", "ff2562254801",
     "Boundary import libSceAgc NID xSAR0LTcRKM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Control.cpp:31 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3331 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690b0, "sceAgcDcbDmaData", "ff255a254801",
     "Boundary import libSceAgc NID WmAc2MEj6Io; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Memory.cpp:29 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3286 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690c0, "sceAgcDcbWriteData", "ff2552254801",
     "Boundary import libSceAgc NID i1jyy49AjXU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Memory.cpp:49 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3602 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690d0, "sceAgcDcbSetShRegistersIndirect", "ff254a254801",
     "Boundary import libSceAgc NID -HOOCn0JY48; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Registers.cpp:44 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2249 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690e0, "sceAgcDcbSetCxRegistersIndirect", "ff2542254801",
     "Boundary import libSceAgc NID ZvwO9euwYzc; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Registers.cpp:27 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2222 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f690f0, "sceAgcDcbSetUcRegistersIndirect", "ff253a254801",
     "Boundary import libSceAgc NID hvUfkUIQcOE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Registers.cpp:61 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2277 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69100, "sceAgcDcbSetUcRegisterDirect", "ff2532254801",
     "Boundary import libSceAgc NID w4-d0n60hdo; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Registers.cpp:53 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2203 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69110, "sceAgcDcbSetCxRegisterDirect", "ff252a254801",
     "Boundary import libSceAgc NID LHFXRrlTPD8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Registers.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2178 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69120, "sceAgcDcbDispatchIndirect", "ff2522254801",
     "Boundary import libSceAgc NID CtB+A9-VxO0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Dispatch.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2812 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69130, "sceAgcDcbDrawIndexAuto", "ff251a254801",
     "Boundary import libSceAgc NID Yw0jKSqop+E; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/DrawIndexed.cpp:22 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2572 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69140, "sceAgcDcbDrawIndex", "ff2512254801",
     "Boundary import libSceAgc NID q88lQ+GP5Yk; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/DrawIndexed.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2464 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69150, "sceAgcDcbDrawIndirect", "ff250a254801",
     "Boundary import libSceAgc NID 1q1titRBL6o; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/DrawNonIndexed.cpp:12 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2680 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69160, "sceAgcDcbDrawIndexIndirect", "ff2502254801",
     "Boundary import libSceAgc NID t1vNu082-jM; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/DrawIndexed.cpp:38 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2653 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69170, "sceAgcDcbEventWrite", "ff25fa244801",
     "Boundary import libSceAgc NID aJf+j5yntiU; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:31 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2839 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f69180, "sceAgcDcbSetBaseIndirectArgs", "ff25f2244801",
     "Boundary import libSceAgc NID RmaJwLtc8rY; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/Instancing.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2629 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69190, "sceAgcDcbSetIndexSize_0600", "ff25ea244801",
     "Boundary import libSceAgc NID -KRzWekV120; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/IndexBuffer.cpp:37 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3431 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f691a0, "sceAgcDcbSetIndexBuffer", "ff25e2244801",
     "Boundary import libSceAgc NID l4fM9K-Lyks; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/IndexBuffer.cpp:11 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2319 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f691b0, "sceAgcDcbSetIndexCount", "ff25da244801",
     "Boundary import libSceAgc NID 8N2tmT3jmC8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/IndexBuffer.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2338 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f691c0, "sceAgcDcbSetNumInstances", "ff25d2244801",
     "Boundary import libSceAgc NID tSBxhAPyytQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbDraw/src/Instancing.cpp:11 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2355 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f691d0, "sceAgcDcbStallCommandBufferParser", "ff25ca244801",
     "Boundary import libSceAgc NID u2T2DiA5hRI; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:46 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3218 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f691e0, "sceAgcDcbWaitRegMem", "ff25c2244801",
     "Boundary import libSceAgc NID VmW0Tdpy420; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:23 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3937 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f691f0, "sceAgcDcbRewind", "ff25ba244801",
     "Boundary import libSceAgc NID zfcxg-ewMK8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Control.cpp:49 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3374 (implemented); kind command. Source: target/census/boundary.tsv."),
    (0x08f69200, "sceAgcDcbWaitUntilSafeForRendering", "ff25b2244801",
     "Boundary import libSceAgc NID MWiElSNE8j8; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Control.cpp:57 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4093 (implemented); kind sync. Source: target/census/boundary.tsv."),
    (0x08f69210, "sceAgcDcbSetFlip", "ff25aa244801",
     "Boundary import libSceAgc NID YUeqkyT7mEQ; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbState/src/Display.cpp:13 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:4077 (implemented); kind present. Source: target/census/boundary.tsv."),
    (0x08f69220, "sceAgcDcbAcquireMemGetSize", "ff25a2244801",
     "Boundary import libSceAgc NID -vnlTPPXPrw; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Memory.cpp:17 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2945 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69230, "sceAgcDcbAtomicMemGetSize", "ff259a244801",
     "Boundary import libSceAgc NID oz6zQq1JwCE; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Memory.cpp:41 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2874 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69240, "sceAgcDcbCondExecGetSize", "ff2592244801",
     "Boundary import libSceAgc NID ou16V5hh5sg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:19 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2989 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69250, "sceAgcDcbJumpGetSize", "ff258a244801",
     "Boundary import libSceAgc NID VEGu4dixjUg; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Control.cpp:35 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3362 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69260, "sceAgcDcbEventWriteGetSize", "ff2582244801",
     "Boundary import libSceAgc NID C4l9fB17t8w; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:42 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:2868 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69270, "sceAgcDcbStallCommandBufferParserGetSize", "ff257a244801",
     "Boundary import libSceAgc NID +u6dKSLWM2o; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Sync.cpp:50 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3233 (implemented); kind query. Source: target/census/boundary.tsv."),
    (0x08f69280, "sceAgcDcbRewindGetSize", "ff2572244801",
     "Boundary import libSceAgc NID QIXCsbipds0; AnyPS5 external/AnyPS5/core/libs/prx/libSceAgc/DcbFlow/src/Control.cpp:53 (implemented); KytyPS5 _ref/KytyPS5/src/libs/agc.cpp:3368 (implemented); kind query. Source: target/census/boundary.tsv."),
)

# (zero-fill ELF VA, RIP reference VA, reference instruction bytes, disp32 offset, role, evidence note)
WAVE1C_DATA = (
    (0x0bdca9e0, 0x04179b08, "488b3dd10ec507", 3,
     "g_rendererGpuScratchReservation", "Publishing global for the acceleration-structure build scratch reservation (0x4000000 bytes); one-shot cmp/jnz at 063F0317. Source: target/handoff-rcb.md."),
    (0x0bdcaa10, 0x0091fffc, "488b150daa4a0b", 3,
     "TerrainGeometryRootCell", "Root cell of the 4 MiB terrain geometry root created by CreateTerrainGeometryRoot (029962A4 stores 0BDCAA18 alias; 02996272 region stores root). Source: target/handoff-prim-menugaps.md, target/census/readers.tsv."),
    (0x0bdcaa18, 0x0091fc0c, "488b0505ae4a0b", 3,
     "TerrainGeometryRawAliasCell", "Full-range raw alias cell of the 0BDCAA10 root (CreateTerrainGeometryRawAlias at 029962A4). Source: target/handoff-prim-menugaps.md."),
    (0x0bdcaa20, 0x0092023f, "488b35daa74a0b", 3,
     "TerrainGeometryTypedRootCell", "Typed 8 x 4 byte root cell from 025D58D0 in InitializeTerrainGeometryResources. Source: target/handoff-prim-menugaps.md, target/census/shard-row181.tsv."),
    (0x0bdcaa28, 0x0091f8e7, "488b053ab14a0b", 3,
     "TerrainGeometryTypedAliasCell", "Alias cell of the typed root 0BDCAA20 (site 029962FD). Source: target/handoff-prim-menugaps.md, target/census/readers.tsv."),
    (0x0bdcaa40, 0x02996309, "c6053047430901", 2,
     "TerrainGeometryReadyByte", "Ready byte; set to 1 by InitializeTerrainGeometryResources at 02996309 after both root/alias pairs. Source: target/handoff-prim-menugaps.md."),
    (0x0c161a00, 0x0226d8c6, "488d153341ef09", 3,
     "StreamingTextureSlotTable", "Streaming texture slot table read by ResolveStreamingTextureSlotById (0226D8B0 lea at 0226D8C6). Source: target/handoff-prim-menugaps.md."),
    (0x0e384120, 0x013652ec, "488d3d2dee010d", 3,
     "g_rtInstanceRecordBlock0", "Instance record block 0 of g_rtInstanceRecordBlocks (inference). Source: target/handoff-rcb.md."),
    (0x0e384128, 0x02e855ba, "488b3567eb4f0b", 3,
     "g_rtInstanceRecordBlock1", "Instance record block 1 of g_rtInstanceRecordBlocks (inference). Source: target/handoff-rcb.md."),
    (0x0e384140, 0x01364ec7, "803d72f2010d00", 2,
     "g_rtInstanceRingReady", "Instance ring ready byte; written at 02E8557F, read at 01364EC7 and 064080DB. Source: target/handoff-rcb.md."),
    (0x0e384144, 0x01364e95, "8b0da9f2010d", 2,
     "g_rtInstanceRingIndex", "Instance ring index dword; written at 02E855EE and 02870875. Source: target/handoff-rcb.md."),
    (0x0e3bec30, 0x002ef315, "488b0514f90c0e", 3,
     "TextureAliasSlabBase", "Texture-alias pool base read by the normalized texture-view path (01BCADB0). Census calls this pool the texture-alias pool. Source: target/handoff-prim-texfamily.md, target/census/census.md."),
    (0x0e3bec80, 0x000a046f, "4c8b250ae8310e", 3,
     "AgcAggregateDescriptorTableBase", "Census label for the aggregate descriptor table base (raw-view pool). SDK identity unverified. Source: target/census/census.md."),
    (0x0e3bef00, 0x000b4521, "488b15d8a9300e", 3,
     "RetailNamedRegistryRecordBacking", "Census label for the named registry record backing. Source: target/census/census.md."),
    (0x0e3bf128, 0x02e8556b, "488b05b69b530b", 3,
     "g_agcGlobalResourceTable", "AGC global resource table pointer; checked before the acceleration-structure scratch path. Inference. Source: target/handoff-rcb.md."),
    (0x0e3d1f08, 0x01bca796, "488b0d6b77800c", 3,
     "TransientAuxiliaryViewSlots", "Transient auxiliary view request list (node stride 0x40); queued by 040D4180 keyed arm and the 08516FE0/085177B0 wrappers. Source: target/handoff-prim-keyedtarget.md, target/handoff-r252.md. Role inference from queue writers."),
    (0x0e3d1f10, 0x0135de21, "488b0de840070d", 3,
     "TransientDeferredViewSlots", "Deferred view list appended by 0135DE21 and rewritten by 0135E0E4; drained by the texture-view and raw-view paths. Source: target/handoff-prim-rawview.md, target/handoff-prim-textureview.md."),
    (0x0e3d1f18, 0x01bc6866, "4c8b25abb6800c", 3,
     "TransientDescriptorRequestSlots", "Transient descriptor request list (stride 0x28), queued by the 040D4180 keyed arm and walked at 08530B3C..08530BBE. Source: target/handoff-prim-keyedtarget.md, target/handoff-r252.md row 24."),
    (0x0e77d1f8, 0x00269622, "488b15cf3b510e", 3,
     "RetailDefaultTransparentBlack2dSlot", "Default transparent-black 2D slot read at 03508FDE and 03509A7B. Source: target/handoff-deftex.md, target/handoff-rcb.md."),
    (0x0e7bbc58, 0x000239cb, "488b058682790e", 3,
     "RendererResourceRegistry", "Renderer resource registry (census label). Source: target/census/census.md, target/handoff-prim-keyedtarget.md."),
    (0x0e7c1ea3, 0x0000135b, "803d410b7c0e00", 2,
     "AgcToolkitInitAttempted", "Byte gate for the lazy toolkit constructor 00001340: tested at 0000135B, set at 00001374 before creation. Source: target/handoff-prim-f68.md."),
    (0x0e7c1fb0, 0x000019d3, "488d3dd6057c0e", 3,
     "ClearToPixelComputeProgram", "Published by 019E8 (cs_dcc_cleartopixel_frags_c); read at 001959F0. Source: target/handoff-prim-f68.md."),
    (0x0e7c2018, 0x00001c50, "488d3dc1037c0e", 3,
     "DeferredClearVertexProgram", "Published by 01C65 (deferred clear vertex program); read in the toolkit consumer path. Source: target/handoff-prim-f68.md."),
)

_CODE_ROWS = {ea: (role, bytes.fromhex(raw), note) for ea, role, raw, note in WAVE1C_CODE}
_DATA_ROWS = {
    ea: (ref, bytes.fromhex(raw), disp, role, note)
    for ea, ref, raw, disp, role, note in WAVE1C_DATA
}
if len(_CODE_ROWS) != len(WAVE1C_CODE) or len(_DATA_ROWS) != len(WAVE1C_DATA):
    raise ValueError('Duplicate wave 1c row')
if set(_CODE_ROWS) & set(_DATA_ROWS):
    raise ValueError('Wave 1c code and data rows overlap')


def sha256_file(path):
    """Stream a file digest so the 1.6 GB database never has to fit in memory."""
    import hashlib

    digest = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 24), b''):
            digest.update(chunk)
    return digest.hexdigest()


def run(mode, expected_db, receipt):
    """Apply or verify only this batch; the receipt compares exact persisted state."""
    import json
    import mmap
    import struct
    from pathlib import Path

    import ida_auto
    import ida_bytes
    import ida_idaapi
    import ida_loader
    import ida_name
    import ida_nalt
    import ida_segment

    verify = mode == 'verify'
    if mode not in ('apply', 'verify'):
        raise ValueError(f'Unsupported mode {mode}')
    database = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).resolve()
    if database != Path(expected_db).resolve():
        raise ValueError(f'Unexpected database {database}')
    receipt = Path(receipt)
    prior = json.loads(receipt.read_text(encoding='utf-8')) if verify else None
    db_before = sha256_file(database)
    expected_db_digest = prior['db_sha256_after'] if verify else EXPECTED_DB_SHA256
    if db_before != expected_db_digest:
        raise ValueError(f'Unexpected database digest {db_before}')
    ida_auto.auto_wait()
    if ida_nalt.retrieve_input_file_sha256().hex() != EXPECTED_SHA256:
        raise ValueError('Unexpected IDA input ELF digest')
    elf_path = Path(__file__).resolve().parents[2] / '_decomp/ps5-retail/eboot.elf'
    if sha256_file(elf_path) != EXPECTED_SHA256:
        raise ValueError('Unexpected disk ELF digest')
    mapping = {}
    annotations = {}
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        header = struct.unpack_from('<16sHHIQQQIHHHHHH', elf)
        loads = [p for i in range(header[10]) if (p := struct.unpack_from(
            '<IIQQQQQQ', elf, header[5] + i*header[9]))[0] == 1]

        def check_original(ea, original):
            end = ea + len(original)
            offset = ea + 0x4000
            if not any(flags & 1 and va <= ea and end <= va + size and off - va == 0x4000
                       for _, flags, off, va, _, size, _, _ in loads):
                raise ValueError(f'Not in ELF executable file mapping: {ea:#x}')
            if (ida_loader.get_fileregion_offset(ea) != offset or
                    ida_loader.get_fileregion_offset(end-1) != end-1+0x4000 or
                    ida_loader.get_fileregion_ea(offset) != ea):
                raise ValueError(f'Unexpected IDA ELF VA mapping at {ea:#x}')
            if elf[offset:offset+len(original)] != original or ida_bytes.get_bytes(ea, len(original)) != original:
                raise ValueError(f'Unexpected original bytes at {ea:#x}')
            return {'file_offset': f'{offset:#x}', 'original': original.hex()}

        for ea, (role, original, note) in _CODE_ROWS.items():
            mapping[ea] = check_original(ea, original)
            annotations[ea] = (role, note)
        for ea, (reference, original, disp, role, note) in _DATA_ROWS.items():
            ref_map = check_original(reference, original)
            if not ida_segment.getseg(ea) or not any(
                    va + size <= ea < va + mem for _, _, _, va, _, size, mem, _ in loads):
                raise ValueError(f'Missing zero-fill ELF VA mapping at {ea:#x}')
            if ida_loader.get_fileregion_offset(ea) != -1:
                raise ValueError(f'Unexpected IDA file backing for zero-fill at {ea:#x}')
            if reference + len(original) + struct.unpack_from('<i', original, disp)[0] != ea:
                raise ValueError(f'Unexpected RIP-relative data address at {reference:#x}')
            mapping[ea] = {'zero_fill': True, 'reference': f'{reference:#x}', **ref_map}
            annotations[ea] = (role, note)

    prior_conflicts = {c['ea'] for c in prior['conflicts']} if verify else set()
    planned_names = {}
    conflicts = []
    preserved = {}
    expected_lines = {}
    rows = {}
    for ea, (role, note) in sorted(annotations.items()):
        flags = ida_bytes.get_flags(ea)
        current = ida_name.get_name(ea)
        if ida_bytes.is_tail(flags):
            raise ValueError(f'Unexpected item tail at {ea:#x}')
        if not current or ida_bytes.has_dummy_name(flags):
            if verify and f'{ea:#x}' not in prior_conflicts:
                raise ValueError(f'Missing meaningful name at {ea:#x}')
            if not verify:
                owner = ida_name.get_name_ea(ida_idaapi.BADADDR, role)
                if owner not in (ida_idaapi.BADADDR, ea) or role in planned_names.values():
                    conflicts.append({'ea': f'{ea:#x}', 'role': role, 'kind': 'name-collision',
                                      'owner': f'{owner:#x}'})
                else:
                    planned_names[ea] = role
        else:
            preserved[f'{ea:#x}'] = current
            if current not in (role, f'plt_{role}_{ea:x}'):
                conflicts.append({'ea': f'{ea:#x}', 'role': role, 'kind': 'existing-name-differs',
                                  'current': current})
        expected_lines.setdefault(ea, []).append(f'{role}. {note}')
        rows[f'{ea:#x}'] = {'role': role, 'evidence_line': f'{role}. {note}', **mapping[ea]}

    planned_comments = {}
    for head, lines in expected_lines.items():
        old = ida_bytes.get_cmt(head, True) or ''
        old_lines = old.splitlines()
        missing = [line for line in dict.fromkeys(lines) if line not in old_lines]
        if missing:
            if verify:
                raise ValueError(f'Missing repeatable annotation at {head:#x}: {missing[0]}')
            planned_comments[head] = '\n'.join(filter(None, [old, *missing]))
    for ea, name in planned_names.items():
        if not ida_name.set_name(ea, name, ida_name.SN_NOWARN):
            raise ValueError(f'Unable to name {ea:#x} as {name}')
    for ea, comment in planned_comments.items():
        if not ida_bytes.set_cmt(ea, comment, True):
            raise ValueError(f'Unable to annotate {ea:#x}')
    for ea in annotations:
        rows[f'{ea:#x}']['head'] = f'{ea:#x}'
        rows[f'{ea:#x}']['name'] = ida_name.get_name(ea)
        rows[f'{ea:#x}']['repeatable_comment'] = ida_bytes.get_cmt(ea, True)
    snapshot = {'database': database.as_posix(), 'elf_sha256': EXPECTED_SHA256, 'rows': rows}
    if verify:
        if snapshot != prior['snapshot']:
            mismatches = [ea for ea in rows if rows[ea] != prior['snapshot']['rows'].get(ea)]
            raise ValueError(f'Reopened snapshot differs from apply snapshot: {mismatches}')
        receipt.with_suffix('.verified.json').write_text(json.dumps({
            'snapshot': snapshot, 'db_sha256': db_before}, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 1c verified exact reopened names, repeatable comments and ELF mappings for {len(rows)} addresses')
    else:
        if not ida_loader.save_database(str(database), 0):
            raise RuntimeError(f'Unable to save {database}')
        receipt.write_text(json.dumps({
            'db_sha256_before': db_before,
            'db_sha256_after': sha256_file(database),
            'snapshot': snapshot,
            'named': {f'{ea:#x}': role for ea, role in planned_names.items()},
            'preserved_names_kept': preserved,
            'conflicts': conflicts,
            'comment_heads_updated': len(planned_comments),
        }, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 1c applied and saved {len(rows)} addresses ({len(planned_names)} newly named, {len(conflicts)} conflicts listed)')


def main():
    import traceback

    import ida_loader
    import ida_pro
    import idc

    status = 1
    try:
        run(*idc.ARGV[1:])
        status = 0
    except Exception:
        traceback.print_exc()
    finally:
        # Apply already explicitly saved; verify must not save anything.
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
        ida_pro.qexit(status)


if __name__ == '__main__':
    main()
