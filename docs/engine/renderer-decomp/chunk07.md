# chunk07 narrative (12 functions, grcore.context/state)
Layers: ctx 6 (001537B0, 00226E30, 00253390, 002546C0, 00265CF0, 002C73E0), resource 2 (001945B0, 0026A900), frame 2 (002546E0, 00259DA0), pass 2 (00257270, 0025B260). sdk 0.

Structure
- Renderer ctx (a1+8 of wrapper, or thread-local fs:-40): DCB at ctx+75280 (0x12610), ACB at ctx+74160 (0x121B0), submission state dword at *(ctx+74008), deferred-op array ctx+75408 (24-byte records, count ctx+124560), pending-draw dirty masks ctx+32/+74672/+74680, compute scalar shadow ctx+124584 (0x1E6A8), legacy storage page free list ctx+74112/74120, job list ctx+297952.
- RetailGfxContextWrapperVtable@0A3DC2C8: +168 = RetailGfxContextDispatch (00226E30); +230/+238 = EmitScheduledComputeJobWait_Acb (00265CF0). Both are called only through the vtable (0 direct callers) so a vtable-level native method is the hook.
- Deferred op records (24 B): +0 flags (low 29 bits = pending op bits, bit29 skip, bits 30+ group id), +8 size, +16 address. FlushScheduledComputeDeferredRecords_Acb coalesces them via a heap and emits one EventWrite+AcquireMem; ProcessDeferredRendererOperations (000227E0) is the consumer that reaches MaterializeColorTargetClear (001945B0, site 0002DDBC).
- End-of-job pattern shared by 00259DA0 / 002546E0 / 0025B260: sort+process deferred ops, ReleaseMem label write (value RendererFrameEpoch or -2), ticket ring publish (RendererAggregateTicketRing, 32B slots, 128-bit CAS), optional wait on event flag. => one 'lane/job completion' owner covers all three.
- 002546C0 is the default segment-overflow callback (DebugRaiseException(1,0)); ~135 data refs install it as a function pointer. It is a failure path, not a producer.
- RendererCopyRegion (0026A900): dest record a2 / source record a3; source kind dword 1 = CPU memory (staged then DcbDmaData to buffer, or AdjacentComputeFirstProgram upload shader for textures), else resource-to-resource compute copy / DrawAgcToolkitPrimitivePass.
- MaterializeColorTargetClear (001945B0): format tables ClearFormatEncodingLookupTable/NumericConversion/AliasFormat/ChannelRouting; clears pixels via ClearToPixelComputeProgram and metadata planes via buffer-view compute.

Surprising / notes
- 00257270 has no direct callers and no Rust owner; it is vtable-dispatched (members 0A38BEA8, 0A38C068). Class not identified.
- 0025B260 only skimmed (1700 lines); sole caller ProcessDecalHitDetectionPass_Candidate@03180380.
- 002C73E0 flags use ctx+299104/299112 (not yet named).

Open questions
- Which class owns vtable slots 0A38BEA8/0A38C068 (00257270)?
- Exact resource-type encoding (+16 & 0x1F80; 0x980 treated as buffer here by inference).
- Whether 002C73E0 passes a count buffer (sceAgcDcbDrawIndirect args fixed 0; count packet decided by ctx+299112 mask).
