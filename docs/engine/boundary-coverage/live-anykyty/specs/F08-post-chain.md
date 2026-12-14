# F08-post-chain static spec (read-only; partial where stated)

Binary id 8864ed04…679a. Pass list: `crates/skylinevice-arena-host/src/post/native_post/passlist_post_03837D00.tsv` (214 rows; seq numbers below are its `seq`). Pass table: `native_post/table.rs:81-86` (PO-06 seq13-15, PO-08 seq22-34, PO-11 seq58-61). Entry cut: `native_post/entry.rs` (`skylinevice_native_post_frame`, claims only view -1 / caller 0113D6E6; `SKYLINEVICE_NATIVE_POST=1`). Chain comments: `chain.rs:180-207`.

**Method limits.** Zword decompiled 062AAAC0, 062A9C40, 062A7CD0, 06429F00, 0642A860, 06492830, 01FED3A0, 0629EFB0, 0629F530, 062EAE60 (store `target/zword/ps5-retail/<VA>.c`). Zword has NO entry for 013397C0, 06427780, 0642B830, 0816D650 (`unknown PS5 name or VA`), so those four rest on Hex-Rays `target/pseudoc/<AA>/<VA>.c` plus live-backwalk rows only. 062AAAC0 body is mostly `__opaque` (SIMD) in Zword. Live-run gate truth values were NOT read (orchestrator holds runtime evidence); "live" below = live-edges.tsv hit counts only.

Common dispatch tail (062A7CD0/062A9C40/062EAE60/0629F530): `RecordScheduledItemComputeDispatch 00920B80(ctx,x,y,z)` (or `DcbDispatchIndirectWithStateFlush 00923CB0`), then pending-release check (`*ctrl&0xc000000`, `RetailPendingReleaseCountThresholdSource`), `WaitRendererWorkerSemaphoreOnce`, `RolloverRendererCommandContext 011F7180`. 062A7CD0/062A9C40 first bind the effect pass: `rdi[0x2433]=table(rsi+0xc70)+(idx+rcx)*3*8`, shader-slot diff mask (0x1011/0x2022/0x4044/0x8088, |0x20000) into `rdi[4]`, `rdi[2]=new pass`, `byte[rdi+0x12124]=1` (062A7CD0 only).

## 1. Lens flares 062AAAC0 (PO seq 88, call 03847C06, gate-less in list; live edge 062AAAC0->062A7CD0 @062AC0D3 x1, ->0006B7D0 @062AEE47 x1)
- Gates: entry `byte g_bf0e798 != 1` => return (VA 0BF0E798). Inner compute section gated by `g_b3cf66d` (0B3CF66D) then chain of non-null checks, `g_b3cf66c`, size compare vs `g_b3cf658/65c`, `g_b3cf7e0==2` (alt path). Live value of each: runtime-only.
- Inputs: arg rdi = 0x764-byte settings block, memcpy'd to `g_bf0e79c`; rsi/rdx = frame args; ctx via `[fs:0]-0x28`. Effects `g_LensFlaresEffect_0BF0E728` (raster, technique `g_bf0e730`, constants record size 0xa90 via `PublishTransientShaderConstantRecord`, slot `g_bf0e732`) and `g_LensFlaresEffect_0B3CF7E8` (compute). Resource cells `g_b3cf790/798, g_b3cf7a8, g_b3cf7c0/7c8, g_b3cf7b0` with type tags 0x488bef6e, 0x289affa4, 0xdbe9f702.
- GPU: two `RecordLensFlaresPrepass` (a0=0 with `g_bf0e794` index, a0=1); a 3-vertex rect (`ReserveRetailTransientVertexStream(ctx,3,0x18)`, `DrawRetailRectangleAndReleaseTransientVertices`) with `g_LensFlaresEffect_0BF0E728`; compute: DispatchPostFxComputeScheduled 062A7CD0 sites at 062AAAC0 body lines (Zword .c) 915 (dims from pass arrays, +clamp to 1), 1002 (x=v153,1,1), 1276 (1,1,1), 1354 (x=ceil/256-style `>>8`), 1545 (dims from two sizes); indirect `DispatchLensFlaresCompute 062A9C40` (DcbDispatchIndirectWithStateFlush, arg buffer = `g_b3cf678`, `g_b3cf680`, read by GPU; argument-buffer producer is an earlier flare compute pass writing it) at lines 1787, 2031 (+more past line 2200); then indirect draws via `EmitRetailDrawIndirectStateFlush 0006B7D0` (live-edge @062AEE47).
- Outputs: flare quads composited into the HDR color target selected by `SelectRenderPhaseColorTargets`; consumed by following bloom mip (seq 89) / tonemap.
- Coverage: `chain.rs:203` names PO seq88 as compute+indirect draws; installer fence only on nested display grid buffers (`attach_ps5_nested_display_grid_buffers.py:5`, per producers.tsv). Not natively implemented (r54wide PO-15 UNCOVERED). Change: native owner records the whole pass at 062AAAC0 entry (cut at 062AAAC0, return to 03847C0B), reading the settings block and 0x764 params; compute via sv-vkcore compute items, indirect draw via native indirect-draw path (0006B7D0 choke). Refusal only if effect `0B3CF7E8`/`0BF0E728` pipelines absent.
- Open (runtime): `g_bf0e798` and `g_b3cf66d/66c/7e0` values (svtrace `g_bf0e798 main:062AAAC0 ...`, byte reads at 0BF0E798, 0B3CF66D); producer + content of indirect arg buffers `g_b3cf678/680` (read at 062A9DAB, rcx arg); dims at 062A7E41 call (r8/r9).

## 2. DOF/temporal compute 013397C0 (PO seq 13 @0383992A, seq 68 @03843055; live 9 hits at 01339E45)
- Hex-Rays only (Zword missing). 3 compute items `RecordScheduledItemComputeDispatch`: lines 474 (dims v236,v238 CPU), 613 (1,1,1), 795 (1,1,1) in `target/pseudoc/01/013397C0.c`. Publishes transient constant records. Seq13 effect cell `DOF_recv`; seq68 gate vector gBED1F81/80/82..84==0.
- Coverage: PO-06 (table.rs:81) `Skip` strategy; chain.rs:180 comment only. Native change: unify seq13+seq68 callers under one owner at 013397C0 entry; needs the Zword name entry added first (names.tsv in the Zword store lacks it; see names tsv).
- Open: dims at sites 474 (registers rsi/rdx at 01339xxx call); LockRetailDynamicRingSlotForCpu edge at 0133A773 (ring slot CPU write — stock CPU, keep).

## 3. Scattering/transmittance compute (effect `g_ScatteringTransmittanceSystemEffect`)
- 06427780 (6 dispatch sites; Hex-Rays lines 253 (z=((w>>s==0)+(w>>s)+3)>>2), 418, 532 (1,1,1)…; caller 03256CB0; live edges 0642834B, 06427FB9 x3 each). Pass selection per dispatch: `effect+3184 + (effect[3176][byte_BE45378]>>15)*stride` (selector byte `g_be45378`).
- 0642B830 (live site 0642BCA3 via 00920B80): dims (v47, v46>>3, 1) (pseudoc line 246); caller 03256CB0; rebinds BE4538x/BE453F2/F4 slots (half-res depth, color companion, second R8Uint `g_retailSceneSecondR8UintPrimary`).
- 06429F00 (PO seq 25, 27 @0383BE23/0383BE71; Zword): `WriteComputeScalarArguments`, two dispatches (0642A2E3, 0642A799; live x1 / x3) using effect at lines 86, 219.
- 0642A860 (PO seq 26, 28): `QueryTemporalReconstructionCapabilityFlags` gate (`g_TemporalReconstructionCapabilityFlags` B3D212C, `TemporalReconstructionOverride*Byte`), indirect dispatch `DcbDispatchIndirectWithStateFlush` @0642B6AA; arg buffer `g_be45570/g_be45690` cells (resource cells), scene slot globals BE4537E..BE453F8.
- Coverage: PO-08 (table.rs:83) `Skip`; installers `tools/title-startup/installers` have the scatter job (producers.tsv row FirstPersonWeaponRedDotRenderPhase_Execute). Name correction: these are not DOF/postfx; real names in `-names.tsv`.
- Open: `byte_BE45378` value; indirect arg buffer producer for 0642A860 (read BE45570..78 resource cells at 0642B6AA); live whether 0642A860 ran (no live edge row).

## 4. LUT bakes
- 06492830 RecordPostFxLutBake (PO seq 94 x9 @03848176..03848269, seq 172 x2 @03853183/038531A4; live edge compute @06493827 x1): compute if second writable view exists else raster (LUT3DBlend*); base `postfx_lut`, effect owner +0x39088; compute dims `(v152,v152,a5)` (pseudoc line 799: cube edge x edge x layers).
- 01FED3A0 (PO seq 93 @0384814C, gate gA3E9C98==0; live 2960 calls at 01FEDB2D): calls `RecordEmbeddedPostFxLutBakeCompute(rdi+0x9d28)`, one dispatch `(v96,v96,v31)` (line 698); name RecordExposureAdaptationCompute is wrong (33-cube LUT bake per close_20261211).
- Coverage: no native owner for either; PO seq 92-95 draws in chain.rs:207 comment. Native: compute item per bake with 33^3 RGBA16F image; outputs read by RecordPostFxCompositeLayers (seq 95) and tonemap overlay (seq 98/104).
- Open: LUT image format/extent (read the `postfx_lut` view record at 06493827 args).

## 5. Bloom 0629EFB0 RecordBloomPass (seq 80 @038463DA, seq 86 @03847848) -> 0629F530 chain and mip pass (seq 89 RecordBloomMipPass x7)
- 0629EFB0 gates `g_d170722`, `g_bf0e2a2`; calls 0629F530 (live 1 site 0629FAAB, 726 calls). 0629F530 uses `g_BloomEffect` (line 172), `g_bf0e299`, slots `g_bf0e29a/9c/9e/2a0`. Dispatch dims: `x=y=((w+13)&0xffff>>1)*0x4925>>17 = ceil(w/14)` (lines 227-234), z=1 CPU values.
- Coverage: PO table covers seq 80-89 as draws/compute under PO-xx in `native_post/compute.rs` family; no dedicated bloom owner found by grep of native_post.
- Open: bloom mip sizes (g_bf0e29a..2a0 reads at 0629FA3D/0629FA49).

## 6. TAA2 062EAE60 (live site 062EBA61 x1; reached via DispatchNestedTaa2Compute seq 67 @03842D51 and secondary callers; caller edge unverified)
- Copies 208-byte constants into constant backing (0x39c0 table offsets), recipes 6,0 (optional 8, nested 1). Dispatch `(x>>3, y>>3, 1)` where x,y = view-extent fields at rsi+0x22/0x24 with signed bias 0xe (lines 613-615, dispatch line 672). Inputs `g_b3d1808`, `g_b3d1878`, `g_retailSceneR8UintPrimary`.
- Coverage: `native_post/compute.rs:7` and `temporal_cpu.rs:7,588` (record_normal 062EAE60 from 062EAEC0 to upload 062EB342); temporal_record.rs / temporal_blit.rs. Already native; extend only by wiring seq 67/69/70 gates.
- Open: whether bias 0xe means ceil(x/8) for the stored value (read rsi+0x22/+0x24 at 062EBA0x).

## 7. 0816D650 (live edge 0816F343 -> 009308D0)
- Hex-Rays only. Mixed rectangle/fullscreen recorder using `g_CoronasEffect` (not a generic post effect): ResolveRetailTechniquePassAndRecipe at lines 1132, 1578, 1631/1637 with technique bytes `byte_D170713/4`. Callers (per names.tsv): MainViewRenderPhase MV-15/16, RecordBloomPass, SecondaryTemporalReconstruction. Belongs to the coronas pass; coverage: none native (open). Open: rectangle vertex format (0x18-byte x3 via ReserveRetailTransientVertexStream).
