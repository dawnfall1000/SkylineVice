# chunk16 narrative (11 functions; all read from Hex-Rays; callers walked via qpool)

## Layers
ctx: 016707F0, 0195D300, 0195D440, 01984EA0, 01989580 (primitive family, >30 call sites)
frame: 01988680, 019889D0, 01A1D7F0
pass: 019850A0, 01A1FFA0
resource: 01A1AFD0
sdk: none. Most AGC sites here are NOT draws: they are (a) GPU timestamp query packets, (b) inlined DCB segment rollover, (c) user-data SH register emission, (d) one cache-invalidate AcquireMem.

## Findings
* 016707F0 (PatchLargeDrawSpanConditionalFlow) is misnamed. Its 5 AGC imports are the inlined DCB rollover (DcbJump + patch of CondExec end / SetNop / JumpPatchSetTarget_0300, tail DcbCondExec). Real job: bind resources C59FDF8/C59FE00/C59FE30[a1] (a1==-1 -> 0) into descriptor slots word_C59FDD2/DD4/DE2 of the C25 technique, with RecordResourceAccessBookkeeping(..,0xFFFFFFFFFFFF,129). Called only by three 20-byte wrappers 01670790/016707C0/063DFAD0 gated by (obj+294)&4 with args u32 obj+K, u32(obj+K+8)&0xFFFFFF (K=2680/2892/908).
* Context slot-table layout seen repeatedly (ctx = fs:[0]-0x28 thread-local): +0x20 dirty-slot bitmask, +0x40+8*(slot>>2) bound descriptor token, +0x6200+2*(slot>>2) (25088) per-slot offset words, +59264/56000/123528/124648 lists of pending legacy descriptor-pool blocks (release = decrement refcount in RendererLegacyStorageBaseInput block record (80 B, +32 refcount, +64) and push to ctx+74112 free list, count ctx+74120), +74008 submission fence word, +74020 'ctx dirty' byte, +74160 ACB-typed buffer, +75280 DCB, +74672 dirty-bit qword, +75408 deferred operation record list (24 B each).
* The context-interface objects (vptr 0A3DC2C8 graphics, 0A3DC5E8 compute, ctx = obj+8, built by 02D73FC0, held in E3CF390[ctx index]) have slot +0x90 = SetShUserData4. 0195D440 (graphics) stages at ctx+123464/min-dirty 0x1E2C8 and writes via ctx+74160; 0195D300 (compute) stages at ctx+124584/min-dirty 0x1E728 and writes via DCB ctx+75280. Looks inverted vs names; unresolved (open question 1). Callers are indirect virtual calls, not enumerated.
* GPU timer queries: query ring objects at RendererFrameRecordingReadyByte(0E7BB960)+616 (frame ring, 4 slots) and +648 (phase ring). Object: +8 count, +12 flags (&0xFFF stride), +56 used, +58 mode (1: EventWrite type 57 to (obj+80)+(slot<<8)+8, nest counter ctx+299240 with SetCxRegisterDirect(E3BF148 begin / E3BF150 end); 2: CbReleaseMem type 40 to (obj+80)+32*slot), +64 ready bytes, +72/+80 result arrays. Producers: 01984EA0 (begin), tails inlined in 019850A0, 01988680, 01A1D7F0. Consumer: 01A1D7F0 computes GPU ms into RendererInitialFrameSetupObject+0x38/0x3C only if both stamps are nonzero, so zero results are safe. Pure profiling; no native renderer owner needed.
* BeginRendererFrameRecording 019889D0: DcbJump placeholder + CbReleaseMem(type 40, bank label RendererFrameRecordingBankLabels[epoch%3]) = frame-begin fence value (epoch) + DcbAcquireMem(0,0,181120,..,400) full invalidate. Already covered by the native frame owner (see docs/history/ps5-native-first-frame-runtime.md, startup_output.rs).
* PrepareSelectedRenderTargets 01989580: console half = DmaData of clear-state metadata, colour fast-clear materialisation (001945B0), HTILE/aux clears by toolkit compute, RecordDefaultClearDraw. Native images skip these arms because +5A/+5C stay zero (startup_reader_chokes.rs). >30 call sites in 24 functions: primitive.
* RunDeferredLightingFramePass 019850A0: technique hash 0x3472EF9E (879947678) bsearch in effect table; draws via DrawDeferredLightingComposition (3 arms), GenerateTextureMips_ImCompute, fullscreen rectangle; only AGC calls are timer end. Single caller MainViewRenderPhase_ExecuteJob@0369E590 (0369F581/0369F5B1).
* DrawRetailUiPreparedPrimitiveBatches 01A1FFA0: emits VS/PS user-data SH ranges (shader info +360/+376, +6 base reg byte, +7 count byte, +8 reg base) inline, draws via HAL+896 (sub_8CF8080 -> RendererDrawIndexed on ctx HAL+39840) or SubmitRetailScaleformInstancedIndexedBatch for mode 2. Already native through startup_sf_hal_draw.rs family.
* 01A1AFD0: only AGC site is the one-time AcquireMem (gate byte ctx+75272) after first colour-target backing.

## Weak hook
`if (qword_A3E9CC0) sub_0(...)` appears throughout (weak cell ThirdFinishWeakCell, null in retail). Not an AGC path.

## Open questions
1. 0195D440 uses ctx+74160 and 0195D300 uses ctx+75280: is the name pair swapped, or does the 'graphics' context interface actually run on the async buffer? Needs a caller walk of vtable calls (E3CF390[ctx] users).
2. Identity of the C25 technique arrays (C59FDF8/FE00/FE30) and who holds the three wrapper objects (offsets 908/2680/2892).
3. Exact SetCxRegisterDirect register list meaning of E3BF148/E3BF150 (inferred profiling begin/end).
4. 01989580 DmaData payload semantics (clear-state words) inferred, not verified against a clear-state spec.
5. Whether ctx (fs:[0]-0x28) is non-null on PC for these CPU paths: the code dereferences it unconditionally; if null, every function here faults before reaching an import.
