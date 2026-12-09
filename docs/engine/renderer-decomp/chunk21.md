# chunk21 narrative (8 functions)

## Layers
pass 3 (03256CB0, 0369E590, 03837D00), sdk 2 (03E47C10, 03E47C60), frame 2 (0411B0F0, 044A2E60), resource 1 (0417C020). ctx 0.

## Key finding: three big passes are CPU engine code with ~one AGC pattern
The three pass jobs (0369E590 main view, 03837D00 temporal/post, 03256CB0 weapon red dot) contain almost no AGC calls relative to size. Hex-Rays decompile FAILED for 0369E590 and 03837D00 (too large); AGC sites were analysed from ELF disassembly (llvm-objdump, arguments before each call).

### Progress-marker CbReleaseMem pattern (28 of 40 sites in these 3 functions)
Shape (all identical): rdi=ctx+0x12610 (DCB), esi=0x28, edx=0, ecx=1, r8d=3, r9=label addr = RendererFrameRecordingBankLabels(0E3BEE18) + 32*(18*HIDWORD(RendererFrameRecordingBankResetWord 0E3BEE0C)) + 32*[ctx+0x1e838]; stack: value = per-phase magic (0x2F3633CA = RetailFrameProgressMarkerMagic 0E3F5374 at the red-dot job; other phases 0x4D197F32 0x0F16E0FC 0x6ECC2B38 0x26369D9D 0x427247B6 0x0356E3A7 0x7C6C0385 0x2BE0F391 0x499B246B 0x0FB32528 0x0FD5F581 0x5DC53C37 0x5EFAF509, or a register value for the r11/rax variants). Each is guarded by `byte [ctx+0x1218d+byte[ctx+0x12191]] != 0` and, in the first-person phase, by the byte index being advanced when RetailFrameProgressMarkerMagic==792081354. These are frame-progress breadcrumbs; no consumer in these functions. Whether any CPU code reads the label cells is NOT verified (inferred breadcrumb).
Owner: sv-frame/src/startup_sync_owner.rs LabelBoard (K_RELEASE). None of the sites checked (all 40 incl. non-markers) appear in tools/title-startup/installers/frame/attach_ps5_sync_primitives.py (grep by call_sceAgcCbReleaseMem_<va> names); only 22fd5 and 19892a0 are listed there. So they are not covered by name today.

### MainViewRenderPhase_ExecuteJob (0369E590) other sites
- Retire loop (036B7D81..036B89C7, rbx += 0x60 until r13): per record, ctx+0x125ec = index; table T = [r12+8*[E7BBBBC]+0x288]; T+0x38=1, byte[T+0x40][idx]=1, ctx+0x12124=1; kind=byte[T+0x3a]: 1 -> DcbEventWrite(dcb, 0x39, [T+0x50]+idx*0x100+8) then --[ctx+0x490e8]; when zero DcbSetCxRegisterDirect(dcb, [E3BF150]); 2 -> CbReleaseMem(dcb,0x28,0,1,2,[T+0x50]+idx*0x20,...0,3 args) (sites 036B897C/036B8E27/036B8EBE). Post-loop tail at 036B8D8B..036B8F93 repeats it for ctx+0x125ec once more and clears byte[T+0x40][idx]. Roles inferred (0x39 is an event-type constant; not decoded).
- ACB wait 036BEDB5: AcbWaitRegMem(acb=ctx+0x121b0, 0, 5, 0, [job+0x50], [E7BB964], 0xFFFFFFFF, 0x190); then job link pushed onto ctx+0x48be0 and [job+0x20] xchg 2. Same shape as the sync-owner test at 00265D2C (startup_sync_owner.rs line 1488).
- Effect set (header evidence): DownSample min/max depth, deferred_tiled 0B3EFA88, indirect_diffuse_lighting 0B3F0430, light_probes 0B3F2358, scattering_transmittance 0BE45370, weatherparticle 0D42B030, mirror/Row181 cells, Row180 subsurface roots. Call patches in cutcensus: 011DE090 ResolveRetailTechniquePassAndRecipe @036B7DE5.

### Callback roots
- 0369E580 thunk <- ViewObject_Slot70_EnqueueFrameJob 01912260 (lea r8 @019122F0).
- 03256CA0 thunk <- FirstPersonWeaponRedDotRenderPhase_BuildDrawList 01917080 (lea r9 @01917124).
- 03837D00 <- RenderRetailRegularCallback 0113C130 (@0113D6E1), RunRetailSecondaryTemporalReconstruction 011F5B30 (@011F5D78), sub_2DA4F70 (@02DA50E4).

## Packet size caches (03E47C10 / 03E47C60)
Nine u16 words written only here: 0E3BECF0 EventWrite type7, 0E3BECE8 type15, 0E3BECEA type16, 0E3BECEC StallParser; 0E3F57E2 AcquireMem, 0E3F5810 CondExec, 0E3F5812 Jump, 0E3F5808 QueueEOPAction, 0E3F5814 Rewind. Each of the first four has 58 reader functions / 137 sites: DCB reservation math in the draw/dispatch/flush emitters (RunRetailPassDrawIndirectAndDispatch_9B250, EmitRetail*StateFlush_*, RendererDrawAuto, DrawRetailDirectIndexAuto, SubmitRendererCommandSpan, Rollover/OutOfSpace callbacks, AcquireDcb/AcbCommandSegment, InitializeCommandSegmentPool, BeginRendererFrameRecording...). Their only caller is InitializeAgcDeviceState (call 0851988B), which per the brief does not run on PC. I found NO writer for these words in crates/ or tools/ (grep), so they may be zero on PC: UNVERIFIED, high-value open question. If zero, all reservation computations use size 0.

## Display
- 0417C020 PopulateDisplayCapabilities: patched (ArenaDisplayProbe interior 0417C02B..0417C104 + close nopped 0417C77F). Output object a1: +340 count, +344 array of 320-byte records (mode list ptr at +304 of record, 44-byte mode entries, +272 flags bit 2 HDR, +276 count, +64..+76 dims), +0x274/+0x27C luminance. 17 callers of CreateAndRegisterDisplayProbe 0417BF80 (primitive).
- 044A2E60 is a registered callback (no direct callers; registered at 041E2F1C/041E2F74 by RunRetailInstallStageTwo 041E2DC0). Reset decision at 044A2E83 already cut by sv-frame startup_frame_completion.rs (ResetCells). VideoOutClearFlipMaster is `missing` in the Kyty boundary table.
- 0411B0F0 is pure pacing (mode 1/4 TSC spin; mode 2 VideoOut latency control).

## Open questions
1. Are the nine packet-size words populated on PC by anything?
2. Do any consumers read the progress-marker label cells (frame-progress or fence)?
3. Retire-loop record layout (T+0x38/+0x3a/+0x40/+0x50) and the meaning of EventWrite type 0x39 (inferred only).
4. Hex-Rays failure for 0369E590/03837D00: rows are based on AGC-site disassembly, not a full decompile; their non-AGC bodies are not characterised here.
