# chunk22 (6 functions)
Common finding: in 5 of 6 functions the AGC imports are ONLY sceAgcCbReleaseMem calls writing a per-site constant 'progress marker' magic to a label.
- Call shape: CbReleaseMem(ctx+75280, 40, 0, 1, 3, label, 1, MAGIC, 0, 1, 0, 0)
- label = RendererFrameRecordingBankLabels + 32*(18*HIDWORD(RendererFrameRecordingBankResetWord)) + 32*ctx[+0x1E838]
- Gate: ctx[74125 + ctx[74129]] != 0. Before it, if RetailFrameProgressMarkerMagic (0E3F5374) == MAGIC, ctx[74129]++ and ctx[74125+idx]=byte_E3F5378.
- Reading: breadcrumb trail for GPU-hang diagnosis (inferred, not proven). Native plan: no-op or CPU label write, never a Vulkan signal.
- The real work is in non-import callees: RecordScheduledItemComputeDispatch(00920B80), DcbDispatchIndirectWithStateFlush, RecordResourceAccessBookkeeping (25-64 calls each), RecordRetailRtScene*. Those are the primitives needing native owners (other chunks).
- Magics: 063051F0: 2804418191,3515383943x2,3194395440,1811463916,2204740200,1454429495; 06308CA0: 1574294796,4242206473,2260496531,3090167693,927361068,3997484537; 0630C720: 1895040399; 0630D1D0: 2139511216; 063129F0: 1553263209,4152455547.
- All five lighting/RT functions have MainViewRenderPhase_ExecuteJob (0369E590) as only caller: that is the engine producer / hook point.
- 0B3F0430 = indirect_diffuse_lighting effect; selector 0B3F0439; 0B3F0440 lea sites patched (startup_indirect_lighting_resources.rs).
053C3D40: phase end. a1 picks ctx (0: fs:-0x28 primary; else fs:-0x3F0). Lazily builds wrapper objects (RetailGfxContextWrapperVtable or RetailComputeContextWrapperVtable) into g_RetailContextInterfaceWrappers[ctx[+74000]]. If a1!=0: flush, AcbWaitRegMem(ctx+74160,0,5,0,gfxTicket+80,RendererFrameEpoch,0xFFFFFFFF,400), push ticket onto ctx+297952 list. Tail: CbReleaseMem epoch to ticket+80, push onto ctx+297960. 'int 41h' in the decompile is a decode artifact of an unresolved switch.
Open: meaning of arg 40 and wait func code 5; whether ticket+80 labels are CPU-polled (native owner would then need real CPU-visible writes); types of qword_AFD68B0/AFD6928; the 'patched_sites=1' for 053C3D40 not found; Scarlett matches are rmap-inferred only.
