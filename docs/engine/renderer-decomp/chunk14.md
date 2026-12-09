# chunk14 notes (6 functions)
Layers: ctx 2 (011F1A40, 011F3230), frame 1 (011F5120), pass 3 (00BD5FD0, 011E1150, 011EEE70), sdk 0, resource 0.

## Structure
- ctx (renderer command context, TLS fs:-0x28): DCB state at +75280 (begin), +75296 cur, +75304 end, +75312 out-of-space cb (DcbOutOfSpaceCallback), +75320 cb arg, +75328 reserve dwords, +75352 current range record, +75360 prior jump patch, +75376/75384 cond-exec. ACB mirror at +74160 (begin) +74176 cur +74184 end +74192 cb(AcbOutOfSpaceCallback) +74208 reserve +74240 jump patch +74256/74264 cond-exec +74224 segment. Dirty mask qword +74672. Deferred op records: 24 B each at +75408, count at +124560. Descriptor slot table: +64 + 8*slot (pointers), dirty bits qword +32. Pending ticket list tail +75264, flag +74020, ticket ring ptr +74008.
- Legacy command ranges: ctx+8 = current range id (-1 none). SwitchRetailLegacyCommandRange (011F5120, 51 callers) closes the previous range: sort deferred records, group by id>>30, ProcessDeferredRendererOperations per group, pad/Rewind/Jump, new 64-byte range record, then resets the full state cache (ctx dirty masks, +0x1E728 vec, shadow constants). 011E1150 contains an inlined copy of the same body. sub_11E2E40 maps range id -> class (83..91); class 91 skips ticket flush at 011E1150 (a1+1888, via sub_11E2EE0 -> DcbWaitFrameEpochAndTicket).
- Range ids seen: 54 (phase22, 11F3450), 72 (sub_91F4A0), 0x4F (011E986C), 0xC0 (01A1E551, 06F65207).
- DcbWaitFrameEpochAndTicket: label address is *(rec+80), compare func 5, ref RendererFrameEpoch; plus CPU wait on ring slot (ticket&0x3F). Callable table v24[8] built on stack = {&arg, sub_220730, sub_836050, NullVirtual_ret, &arg2, NullVirtual_ret, sub_836050, NullVirtual_ret}: a std::function-like visitor pack; the visitor semantics are unknown.
- sub_11F1A40: TLS fs:-232 = current model draw state {model def*, constants*, resources*, ... +48 const-buffer table}. model def +3176: u32 per pass (bits15..23 program index into +3192 program ptrs; +3184 24-byte fixed-state records); program record +48/+56/+64/+72 = four stage shader recs (+80..83 variant bytes), +360/+376 SH register layout records (+6 base, +7 count, +8 reg). Dirty bit sets 0x1011/0x2022/0x4044/0x8088 per changed stage, 0x10000 any change.
- BD5FD0: item class vtable at 0A3DC8D0 (slot +40 = 0A3DC8F8 = this function; reads zero in static IDA because filled by relocation). Called only through BD2D00 indirect; BD2D00 <- 8D39F90 (08D3A114). The ctx interface vtable (*ctx) slot +184 = AcbIf_PublishTransientConstantRecord, +216 = default sub_226090 (bind-slot). Item record: u16 slot ids at idx 36,37,43,44,46.
- Phase22 (011EEE70): active-job bitmask at obj+18932; BeginRenderPhaseJob(obj, a2+23, a2==0); ReleaseMem marker label address = RendererFrameRecordingBankLabels + 32*(18*hi(RendererFrameRecordingBankResetWord)) + 32*ctx[+0x1E838]; only if ctx[74125+ctx[74129]] set; ctx[74129] incremented when dword_9AB4860[a2]==RetailFrameProgressMarkerMagic.

## Surprising
- No chunk function emits a draw/dispatch directly; all AGC calls are command-storage management (rewind/jump/condexec/nop), a fence wait, an EOP label, and 2 SH scalar-arg writes. 
- 011E1150 and 00BD5FD0 each carry inlined copies of out-of-space/range logic: patching only the imports (not callsites) covers all copies.
- cutcensus patches 00BD8167/00BD8F67 (AcbCondExec/AcbJump) in BD5FD0 but I found no Rust owner by address grep.

## Open
- Identity of BD5FD0's item class and what its ACB work computes (names of vtable +184/+216 consumers not walked); 8D39F90 callers.
- Visitor callbacks semantics (sub_6499970, VisitWeatheringTileResourceRanges, sub_220730/sub_836050).
- Phase22 real effect name (shadow cascade is inferred from CascadeShadowSceneState and a2<3 only).
- Stage identity of program records +48..+72.
