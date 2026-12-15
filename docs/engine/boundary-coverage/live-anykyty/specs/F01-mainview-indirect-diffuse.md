# F01 — MainView indirect diffuse (MV-02, MV-08 slice, MV-10 slice, MV-11) + roots 062FEDB0 / 06301DE0

Static map, read-only. Method: Hex-Rays `target/pseudoc/06/<VA>.c` for every function, Zword CLI `retail.py lookup/site`, capstone disassembly of the ELF (file = VA + 0x4000) for call-site gates (the Zword MCP tools were not exposed to this agent, so the CLI fallback of SPEC-BRIEF was used; `0369E590` itself has no Hex-Rays body, so its call-site gates come from the ELF bytes). Facts are marked **[V]** verified in ELF/pseudo-C, **[I]** inference, **[R]** runtime read needed. Names: `F01-mainview-indirect-diffuse-names.tsv`.

## 0. Decisive facts (read these first)

1. **The "x2" call pairs are alternatives, not two executions.** Each pair is a `cmp qword [A3E9CC0],0` / `je` split (A3E9CC0 = `ThirdFinishWeakCell`, the trace/marker hook; non-zero adds `call 0` marker thunks around the same calls): 036B26F0/036B26F8 (MV-10: 036B2719 vs 036B273F), 0369E8D4/0369E8DC (MV-02: 0369E902 vs 0369E943), 036B38C8/036B38D0 (MV-11: 036B38F6/38FB vs 036B3926/392B). Exactly one arm runs per frame **[V]**. `passlist.rs` rows 7+9, 196 (`repeat: 2`), 202+205, 203+206 must therefore run **one** native pass body per frame, not two.
2. **One shared gate for everything**: `(byte)[0B3EFE0C]==1 && [0B3EFEC0]==1`. For MV-08 (`036A277E/036A2787`) and MV-10 (`036B26DE/036B26E7`) it is tested at the call site; for 06304050, 0630C720 and 0630D1D0 it is tested again at function entry (06304050 L130; 0630C720 L100; 0630D1D0 L258) **[V]**. MV-02/MV-11 call sites are unconditional apart from this entry test. 063051F0 and 06308CA0 have **no** entry test (the call-site test is the only gate).
3. `0B3EFE0C` is a word stored as `0x0101` at `062FE61A` in `InitIndirectDiffuseLightingEffect` (installer `tools/title-startup/installers/rt/attach_ps5_sr_enable.py:71`, `INDIRECT_DIFFUSE`, env `SKYLINEVICE_INDIRECT_DIFFUSE_ENABLED`; `=0` patches it off) **[V]**. `0B3EFEC0` is written only in `0149AF40` (`byte_B3EFEC0 = v274` at L1966, `=0` at L1456 when `dword_BF0BFB8==1`) **[V]**; v274's inputs are many per-frame settings (**[R]** read 0B3EFEC0 at 036A277E).
4. The whole family is **compute only**. No draw. Dispatch sizes come from CPU values except two GPU-written indirect families (§3.3, §3.5).
5. Technique pick: every site selects `effect = [0B3F0430]`; `base = ([[effect+0xC68] + 4*(byte)[0B3F0438]] >> 15) & 0x1FF`; pass record = `[effect+0xC70] + 24*(base + N)`; program = `[[effect+0xC60] + 8*byte[rec+5]]` (06304050 L795-805). Final gather (0630C720) uses `byte[0B3F0439]` the same way. `N` per site below (**[V]** from the `24*` immediates /24). Effect name `indirect_diffuse_lighting` (mode-1 FXDB ordinals 113 base / 114 BVH8, `docs/history/ps5-startup-indirect-lighting.md`); FXDB technique names per N are **[R]/[I]** — only `IndirectDiffuseLighting` and `IDL_FinalGather_Tiled` are named by the existing rmap evidence; the rest are variation indices of one effect.

## 1. Pass-list placement

| Pass | Entry (caller) | Callee | MV rows (`passlist.rs`) | range | gate in caller | gate in callee |
|---|---|---|---|---|---|---|
| MV-02 | 0369E902 / 0369E943 (alternatives) | 06304050 `DispatchIndirectDiffuseFrameSetup` | seq 7 (:70), seq 9 (:72); preceded by seq 6/8 `PrepareRetailSrCameraConstants` 0632BC00 at 0369E8FD/0369E93E (:69,:71), `SwitchRetailLegacyCommandRange 011F5120(ctx,0x3F)` before and `(…,0x40)` after | 63 (0x3F) | none | 0B3EFE0C/0B3EFEC0 |
| MV-08 slice | 036A2790 | 063051F0 `DispatchIndirectDiffuseRayBinsAndScreenProbeInputs` | seq 57 (:120, gate in `sv-frame/.../gate_tables.rs:165`) | 70 | 0B3EFE0C==1 (036A277E), 0B3EFEC0==1 (036A2787) | none |
| MV-10 slice | 036B2719 / 036B273F (alternatives) | 06308CA0 `DispatchIndirectDiffuseScreenProbePasses` | seq 196 (:259, `gate_tables.rs:193`); `BindRetailRotatingFrameConstantRows 01208090(ctx,0x2E)` before the call (036B2714/036B273A); `sub_1202760` after | 73 | same two bytes (036B26DE/036B26E7) | none |
| MV-11 | 036B38F6+036B38FB / 036B3926+036B392B (alternatives) | 0630C720 `EmitIndirectDiffuseFinalGatherFromLists`, then 0630D1D0 `DispatchBentConeDilateAndIndirectDiffuseTail` | seq 202,203 (:265,:266) / 205,206 (:268,:269); `011F5120(ctx,0x4A)`, `sub_256170` before (036B38E0..38F1) and `0x4B` after | 74 | none | 0B3EFE0C/0B3EFEC0 each |

Live: all five functions were reached in the AnyKyty run (`run5-console-sites.tsv` rows 104,374-621; 06308CA0 has ~6.9k `CtB+A9-VxO0` hits). Gate value live is therefore true for those frames (the `gates_runtime_r350a.json` early samples show 0B3EFE0C = 0 before init, 65793 = 0x10101 afterwards) **[V from live logs; R for the exact frame count]**.

MV-08 and MV-10 rows are only *slices* of larger groups (MV-08 range 70, ~35 callee kinds; MV-10 range 72/73 with the RT/probe chains, owned by the F-RT/probe family). Only the `Indirect…` callees are in F01.

## 2. Roots published by 062FEDB0 / 06301DE0 (shared inputs)

### 2.1 062FEDB0 `BuildIndirectDiffuseLightingResources(a1 = settings+0x410)` (1603 lines)
Callers: `062FED6D` in `InitIndirectDiffuseLightingEffect 062FE5C0`; `06301DC0` in `RefreshIndirectDiffuseLightingResources 06301D90` (display-settings callback, data refs 041E3E63/041E3EB5; it then sets `byte_A90E2BC=1`, `dword_A90E2C0=4`). Whole body is under `(byte)[0B3EFE0C]==1` (L295) **[V]**.

Inputs (all from `a1`): `a1[21]` quality level (clamped 0..2), `a1[80]` scaling mode (−1 → `g_retailScalingModeNumerators/Denominators[mode]`, 15 entries, identity if out of range), `a1[126]`,`a1[127]` base width/height. `g_optionalIntHelperHook_null` can adjust extents when enabled (hook disabled in stock) **[V]**.
Quality row table `09DCA910` stride 0x100 (index `clamp(a1[21])`): `+0` tile size T (v71), `+4` per-tile count (→`dword_A90E2A0`), `+0xC` float (→`dword_A90E2B8`), `+0x10` byte (L541-648) **[V]**; roles **[I]**.
Derived: `cellsX=ceil(W'/T)`, `cellsY=ceil(H'/T)`, `v329 = cellsX*cellsY*A90E2A0`, `v99 = ceil(H'/min(A90E24C,T)) * A90E2A0 * ceil(W'/…)`, `v323 = v329<<7`.
Published constants (tail, L1571-1583): `dword_A90E24C`, `byte_B3EFE60=1`, `qword_B3EFE98 = (v321<<32)|v333`, `qword_B3EFEA0`, `qword_B3EFEA8 = (v327<<32)|v340` (scaled full extent), `qword_B3EFE90 = (cellsY<<32)|cellsX`, `qword_B3EFEB0 = ((cellsX+15)>>4, (cellsY+15)>>4)`, `dword_A90E2A0`, `dword_A90E2B8`, `dword_A90E248 = T` **[V]**. 06308CA0 reads these (`v553 = hi(B3EFE98)*A90E2A0*lo(B3EFE98)`, L569), 063051F0 reads B3EFE90/98 for every group count.

Resources (114 create/view calls, full list reproduced mechanically from the pseudo-C; creator → destination global; `key` is the first arg to the creator):
- Textures via `CreateRetailColorTargetBacking` + `ConstructTextureViewOfExistingBacking` (C07 row-180 `01BC6540` sites): full-extent targets keyed `byte_510046` → `B3EFFF8`, `B3F0008`, `4915274`→`B3F0018`; half/tile-grid targets key `4784198`→`B3F01E8`,`B3F0200`; `4849737`→`B3F0160`; `4849738`→`B3F0028`,`B3EFEF0`,`B3EFF58`,`B3EFF48`,`B3EFF08`; `4849734`→`B3F0428`; key 0 (unkeyed) → the per-bank arrays at `B3F00E0..B3F0348` (ping-pong pairs indexed by `v121`, history parity `dword_B3EFE5C`). Formats are the 22 row-180 C07 sites in `startup_row180_c06c09.rs:132-168` (fmt 0x18, 0x22, 0x2A, 0x31, 0x36). Extents: `v354/v355` etc. from the scaled sizes above.
- Typed buffers via `CreateKeyedTransientBuffer(key,count,stride,fmt,…)`: `B3F00B0` (384*v329×4, fmt 42), `B3F00C0` (128*v329), `B3F02B0` (v329×2, fmt 57), `B3F0290`,`B3F02A0`,`B3F02C0`,`B3F02D0`,`B3F0208`,`B3F0228`,`B3F0218`,`B3F0380`,`B3F03E0`,`B3F03F0`,`B3F0410` (+ raw views `+8`).
- Typed grid buffers via `CreateRetailTypedDisplayGridBuffer`: **`B3F0400` (16×4 B, flags 152 → GPU-written indirect args, raw view `B3F0408`)**, **`B3F03C0` ((8n+8)×4 B, flags 144, view `B3F03C8` → indirect args for 06308CA0)**, `B3F0350` (8×4, flags 144), `B3F0360` (8n×4), `B3F0370`, `B3F0390` (8n×4), `B3F03A0`/`B3F03B0` (16385×4), `B3F03D0` (1×4), `B3F01D0` (v329×12), `B3F0280`,`B3F0300`,`B3F0310`, per-bank `B3F0190/01B0/0240/0260/02E0` arrays.
- `B3F0440` (34×16 B constants, 0x220 B) is created by `02C1F370` in `062FE732` (InitIndirectDiffuseLightingEffect, **not** 062FEDB0), cached as semantic `B3F0480`, uploaded by `RendererCopyRegion` at 06304DEC, retired by `06301DF5` (`ps5-startup-indirect-lighting.md` table) **[V]**.

Row-180 verdicts for the C07 `01BC6540` sites are `Keyed` (key != 0, texfamily replays stock transient arm) or `Readers` (key 0, open readers `0369E590`, `063051F0`, `06308CA0`, `RtTraceRecorderWindowsSite7/8`) — `startup_row180_c06c09.rs:132-168`. The readers that block native admission are exactly the F01 passes: a native owner for F01 closes the `open` lists of `062FFCDA, 062FFFAC, 063001F5, 0630032D, 06300465, 06300562` for 063051F0/06308CA0/0369E590.

### 2.2 06301DE0 `ReleaseIndirectDiffuseLightingResources` (2433 lines)
Caller `064DFF89` (via `064DAA70` common cleanup; `064DAA70` in rmap sweep). Retires the same 117 root cells `0B3EFE00..0B3F0500` via `01BCBAB0/01BCDF60/08516EF0` and `0330C590 ReleaseCameraConstantResourceRecordBacking` for `0B3F0440` at `06301DF5` **[V]**. Native owner = retirement of the same registry keys (§5).

## 3. Per-pass GPU work

Common frame in every function (063051F0 L588-640, 06308CA0 L560-610, 0630C720 L100-150, 0630D1D0 L258-330): progress marker `CbReleaseMem` (labels in `RendererFrameRecordingBankLabels`, magics 063051F0 `0xA7…`=3515383943/`-1490549105`, 06308CA0 `1574294796`, 0630C720 `1895040399`; recorded only if `[ctx+74125+idx]` non-zero — i.e. frame-progress bookkeeping, not data); `BindRetailRotatingFrameConstantRows 01208090(ctx, 46)` (06308CA0 additionally `53` for the laser/RT bank); every dispatch is `RecordScheduledItemComputeDispatch 00920B80(ctx,x,y,z)` or `DcbDispatchIndirectWithStateFlush(ctx, buf, offset)`, followed by the standard "release-count threshold → WaitRendererWorkerSemaphoreOnce / RolloverRendererCommandContext" tail (that tail is command-ring management, not GPU work; native owner drops it).

### 3.1 MV-02 — 06304050 (one dispatch, variation base+52)
- Reads: per-view camera record via `fs:[-40]` context bank (`[ctx]+0x..` arrays indexed by `(byte)fs:[-240] & 6` and `TemporalAaPerViewFlagBytesA[thread+88/92]`), jitter record `RetailCameraJitterRecordArray`, globals `B3EFE40/E10`, `B3EFED0` (xmm), `B3F0530` (xmm), `B3EFFB0`, `B3EFFF0`, `B3EFEE0`, `A90E1D8/1DC/1E0/240/2A0`, `D7996D8/D79AD98` (jitter scalars), laser manager `g_laserLightManager_candidate`. These are packed into a 0x220-byte stack record (34 × float4) and copied by `RendererCopyRegion 0026A900` into `0B3F0440` (06304DEC) **[V]**.
- GPU: `RecordScheduledItemComputeDispatch(ctx,1,1,1)` at 0630506E with pass record `base+52` (offset 1248, `ctx+74136` ← record). UAV: raw view `[0B3F0408]` bound at legacy slot `word_B3F04FE` (`ctx+14784+8*(slot>>2)`), resource-access bookkeeping id 133 / 135 (`B3F0440` read at 135, `B3F0408` at 133). The mounted main FXDB effect 113, technique 1, variation 52 is pass 68, CS518. Its only descriptor is a writable storage buffer at USER2 +0. The shader does not read the preceding 34-vector constant upload. That upload remains a separate dependency for other passes.
- City35 verified the two active lanes of CS518. At +08 the lane index must be below two. At +10 it is shifted left by five and at +2C a three-word store writes [0, 1, 1]. This resets the X counts while preserving the other 20 bytes in each 32-byte record. See [the integrated result](../../../../design/ps5-upscaler-boundary.md#city35-diffuse-argument-reset).
- Gate: 0B3EFE0C/0B3EFEC0 at entry. If false the function only runs the epilogue.
- Output/consumer: `B3F0440` constants (read by every later F01 pass), `B3F0400` args (0630C720), also read by `0369E590` row bookkeeping.

### 3.2 MV-08 — 063051F0 (ray bins + screen probe inputs; no entry gate)
Dispatch list (RecordScheduledItemComputeDispatch; group counts **CPU-computed**; `N` = pass-record offset/24 added to `base`):

| # | pseudo-C line | N | dims | note |
|---|---|---|---|---|
| 1 | L917 | 25 (600) | `ceil(lo(B3EFE90)/8)`, `ceil(hi(B3EFE90)/8)`, 1 | ray-bin grid |
| 2 | L1167 | 26 (624) | `ceil(lo(B3EFE90)/8)`, `ceil(hi(B3EFE90)/8)`, 1 (second prep) | |
| 3 | L1319 | 27 (648) | `ceil(hi(B3EFE98)/8)`, `ceil(lo(B3EFE98)/8)`, 1 | screen-probe input grid |
| 4 | L1540 | 0 | `(dword[B3F0390+8]+63)>>6`,1,1 | count taken from CPU-visible header of `B3F0390` (8n×4 B) — **[R]** this is a CPU read of buffer content, see §6 |
| 5 | L2070 | 28 (672) | `1`? (v592 = `B3EFE90.x*B3EFE90.y`, x via `v592`) | |
| 6 | L2394 | 29 or 30 (`v372`) | `(4*v592*A90E2A0) & 0x7FFFFFF`,1,1 | probe-count × 4 |
| 7 | L2640 | 1 (24) | `(((dword[B3F0360+8])>>3)+63)>>6`,1,1 | |
| 8 | L2751 | 2 (48) | `(dword[B3F0390+8]+63)>>6`,1,1 | |
| 9 | L2891 | 31 (744) | `(A90E2A0*v592) & …`,1,1 | |

Pass-record selects: 063065EA/06306763 var 0, 06307ED8/06308055 var 1, 0630812A/063082A4 var 2 (rmap r63 evidence) agree with N=0,1,2 for sites 4,7,8 **[V]**. Branches: laser manager (`g_laserLightManager_candidate`; `+156|+172` or `[+216]+276` non-zero → `BindSelectedRaySceneResources`, RT-probe bank) and `byte_B3EFEC1==1` (history parity branches via `B3F00E0[8*(1-dword_B3EFE5C)]`, L1788), `word_B3EFE44` (writable-float-mip half-res depth source, L1591). Reads include `g_retailSceneHalfResolutionDepthPrimary`/`g_retailSceneWritableFloatMipBacking`, `g_retailSceneOptionalTileTargetPrimary` (+8 → +40 view), `B3F0440` bound at `word_B3F0480` (slot ctx+21824), plus the per-bank arrays of §2.1. 4+ `CbReleaseMem` progress markers (labels only).
Ordering: after `036A26B1…036A2733` (`001FCD50` compute with 4001 args, `B3F2B70`-family root reads) and before `0632D750`/`06335820` (SR/probe chain). Outputs: ray-bin/probe-input buffers and textures (`B3F0280..B3F0310`, `B3F0360/0370/0390`) consumed by 06308CA0 and by SR trace (`RecordRetailSrComputeSequence`).

### 3.3 MV-10 — 06308CA0 (screen-probe passes; no entry gate)
- Indirect: `DcbDispatchIndirectWithStateFlush(ctx, [B3F03C0], 32*i)` at L898 (laser/RT arm: `i=0`, preceded by `WriteComputeScalarArguments(ctx,&{i,0,0},4)`) and L1011 (`i = dword1(BDCAAA0)`, variation base+45=1080). **Group counts GPU-written** in `B3F03C0` (producer = 063051F0 site 4/7/8 variation family, [I]).
- Direct dispatches (dims all 1×? CPU): L1434 N=46 (1104) x=v553; L1920 N=47 (1128) x=v553; L2001 N=48 (1152) x=ceil(v553/32); L2396 N=49 (1176) x=v553; L2581 and L2654 N=50 (1200) x=ceil(v553/32) (twice, same record); L2922 N=51 (1224) x=v553>>1. `v553 = hi(B3EFE98)*A90E2A0*lo(B3EFE98)`.
- Branches: laser manager arm (`sub_11F3D80`, `BindSelectedRaySceneResources` w/ bank 53), `byte_BED56EC`, `byte_B3EFEC1==1` (history arm L2098). Reads: depth/normal/SR inputs, probe args `B3F03C0`, `B3F0440` etc. Progress markers: 6 `CbReleaseMem` (labels).
- Ordering: runs after the RT/probe prep chains of the rest of MV-10 (`RecordProbeRtScenePrepAndDispatch` etc., owned by the probe family) and before 036B2759 (`[B3F2F53]==1` chain, `RecordIndirectProbeComputeChain1E0`).
- Output: screen-probe radiance/occupancy textures read by 0630C720/0630D1D0.

### 3.4 MV-11a — 0630C720 final gather from lists (two indirect dispatches)
- `DcbDispatchIndirectWithStateFlush(ctx, [B3F0400], 0)` L421 and `(…, 32)` L499. Pass records: `base' = base_final + (B3F0020?2:0) + (B3EFFF0?4:0)`, first at `+0` (L356-366 using `byte[0B3F0439]`), second at `+8` relative (L442-447). `base_final` from `B3F0439`, offsets from CPU gates `qword_B3F0020` (non-null → +2) and `qword_B3EFFF0` (non-null → +4) **[V]**.
- Binds: `B3F0440` at `word_B3F0480`; ~21 UAV/SRV slots (`word_B3F04DA, 04CE, 0494, 0496, 0482, 04C2, 04C4, 0492, 049E, 049A, 04EA, 04DC, 04E8, 04E0, 04E4, 04EE`); `qword_B3F0028` as slot 04EE when `qword_B3F0020`; laser arm (`BindSelectedRaySceneResources`, `sub_11F3D80` at L521).
- **Group counts GPU-written**: producer of `B3F0400` args = 06304050 variation +52 (§3.1) [I]. `CbReleaseMem` progress marker once.
- Output: final-gather indirect diffuse (the lighting target consumed by deferred tiled lighting in the following pass, row 74 → `RecordRetailSrComputeSequence`/`DeferredTiled_FrameLighting 062F6D30` and the scattering/volumetric passes).

### 3.5 MV-11b — 0630D1D0 bent-cone dilation + tail
- Dispatches: L393 and L467 (same record base+7 = 168; two dispatches, dims `ceil(w>>mip /8)`, `ceil(h>>mip /8)` from `[view+56]/[view+58]`, i.e. image size words of the bound texture), L1181 pass record `base - (B3F0020==0) + 54` (index 54/53), dims `ceil(w/8), ceil(h/4)` of `qword_B3EFEE8` view (`*(byte)(B3EFEE8+18)>>1 &0xF` = mip). 5 `RecordScheduledItemComputeDispatch` sites total (wave-1: 0630D566, 0630D6FC, 0630E7FB ⇒ remaining two dispatch via the `00920B80` thunk inside the same lines). `CbReleaseMem` (0630D7D9), then the `qword_B3EFEF8`/`qword_B3EFF00` view branches (L517/528).
- All CPU dims. Output: bent cone normal/occlusion textures `B3EFEE8`, `B3EFEF0`, `B3EFEF8`, `B3EFF00` (consumed by lighting (MV-06 group) and SR).

## 4. Outputs and consumers

| Output | Writer | Consumer |
|---|---|---|
| `B3F0440` 34×float4 constants | 06304050 (RendererCopyRegion) | 063051F0, 06308CA0 (config 53/46 banks), 0630C720, 0630D1D0 |
| `B3F0400` args | 06304050 variation +52 [I] | 0630C720 (2 indirect dispatches) |
| `B3F03C0` args | 063051F0 [I] | 06308CA0 (indirect) |
| ray bins / probe input buffers & textures | 063051F0 | 06308CA0, SR trace, 0630C720 |
| final-gather targets | 0630C720 | deferred lighting/post later in MV list |
| bent-cone targets `B3EFEE8..B3EFF00` | 0630D1D0 | deferred lighting, SR denoise |

CPU readbacks: 063051F0 reads `dword [B3F0390+8]`/`[B3F0360+8]` (L1484, 2638, 2751) — these are `[bufferobject+8]` = the buffer's **element count field in the engine object** (CreateRetailTypedDisplayGridBuffer count), not GPU content **[I]** (object field +8 holds count in `ps5-startup-indirect-lighting.md`: "35 × 16" count/stride object). If so it is CPU-known; confirm **[R]**.

## 5. Existing coverage and the exact native change

Existing:
- Walker `sched/native_mainview/job.rs:509-563`: `Step::Group` only runs registered passes (`PassRegistry`); rows with no registered owner are logged once `"MV-xx: n rows without a native owner skipped"` (`:553-559`). No pass is registered for MV-02, the MV-08 `Indirect…` row, MV-10 `DispatchIndirectDiffuseScreenProbePasses`, or MV-11. `S5 spec.md:161` says MV-11 "not native" **[V]**.
- Roots: C07 `01BC6540` sites verdicts in `sched/startup_row180_c06c09.rs:132-168` (open readers = F01 functions). `post/startup_indirect_lighting_resources.rs:1-66`: native buffer registry for roots `B3F2D08, B3F0440, B3F4668, B3F2D50` (guard for stock reads). Selector prep cut `062FE681..062FE6EA` (`docs/history/ps5-startup-indirect-lighting.md`).
- SR/indirect enable cut: `installers/rt/attach_ps5_sr_enable.py:53-165`.
- Gate table rows: `sv-frame/src/frame_graph/gate_tables.rs:165,193`.
- Probe/RT neighbours: `.../post/native_lighting/`, `native_mainview/rt_*.rs` (do not cover the five F01 functions; grep of `crates/` for the VAs finds only row-180 reader lists).

Change (one owner, `sched/native_mainview/`, new module `indirect_diffuse.rs`, registered under PassIds `MV-02`, `MV-08` (rows 57 only), `MV-10` (rows 196 only), `MV-11`):
1. **Entry cuts / ownership by row**: rows 7 (0369E902) and 9 (0369E943) → record `MV-02` once (gate `0B3EFE0C&&0B3EFEC0`, read from gate cells `gate_tables.rs`), row 57 (036A2790), row 196 (036B2719/036B273F, run once), rows 202,203,205,206 (run MV-11a then MV-11b once). Stock continuation after the call returns unchanged (the `call 0` marker thunks are ThirdFinishWeakCell hooks; stock CPU).
2. **Resources**: take every cell of §2.1 from the engine registry (the keyed transient registry / `startup_prim_keyedtarget` factory view registry, `native_mainview/registry.rs`) via the 062FEDB0 creators. Hand Vulkan buffers/images by key; do **not** require the console `+18` id. Retire in 06301DE0 order (`01BCBAB0`).
3. **06304050**: build the 34×float4 block natively from the same sources (the stack record fields are listed in §3.1) and write into the native `B3F0440` buffer (replace `RendererCopyRegion` at 06304DEC); keep the independent CS518 reset in MV-02 after the constant upload.
4. **063051F0 / 06308CA0 / 0630C720 / 0630D1D0**: record the §3 dispatch lists in order with the CPU dims; indirect dispatches read the native `B3F0400/B3F03C0` buffers (offsets 0/32 and 32*i). Insert compute→indirect-args and compute→compute barriers from the recorded resource-access ids (133/135 etc.). Drop `CbReleaseMem` markers, rollover/semaphore tails and `RecordResourceAccessBookkeeping` (console bookkeeping).
5. **What runs stock CPU**: the `fs:[0]`-context-independent engine state (laser manager, TemporalAA flags, `0149AF40`, `062FE5C0/06301D90` settings paths) stay stock. **Refused** (AGENTS.md "refusal only where"): only the console-context stores/bookkeeping inside the five functions (`ctx+74124..74136`, `+75280` CbReleaseMem, `ctx+16/32` state) — they dereference the null per-thread context, so they are replaced, not guarded; no state-shape checks are added.
6. Failure policy: if a root resource is missing, log which of §2.1's cells are missing together and skip the pass (no partial dispatch); preserve inherited state.

## 6. Open facts (runtime only)

| # | Question | Probe |
|---|---|---|
| 1 | Is `0B3EFEC0` true on every live frame, and `0B3EFE0C` low byte | `svtrace name main:036A277E field=b3efe0c` (byte), `main:036A2787 field=b3efec0` |
| 2 | Which `ThirdFinishWeakCell` arm runs (single execution confirmed statically) | `main:0369E8D4 field=a3e9cc0`, `main:036B26F0`, `main:036B38C8` |
| 3 | Selector bytes and base values | `main:06304E72 field=b3f0438` and the `[effect+0xC68+4*sel]>>15&0x1FF` word; `main:036A2790 field=b3f0439` |
| 4 | Content of `B3F0440` (0x220 B) and the value `[B3F0408]` UAV after 06304050 | read memory at `rbp-0x2d0` (0x220 B) at 06304DEC (`rdi/rsi` = dst root, src record) |
| 5 | `B3F0400` indirect args (x,y,z at +0 and +32) at 0630C720 L421/L499 call | `main:0630C86x` capture of `[[B3F0400]+8]` and the args buffer |
| 6 | `dword [B3F0390+8]`, `[B3F0360+8]` — count field vs GPU content | read `[B3F0390]`,`[B3F0390]+8` at `063073D9`/`06307ED8` |
| 7 | Probe grid sizes `B3EFE90/98/A0/A8`, `A90E2A0/24C` and the active quality row | after 062FEDB0 returns (`062FED6D+5` / `06301DC0+5`) |
| 8 | `B3F0020` / `B3EFFF0` (non-null variants of the final gather) | `main:0630C720+0x13A..` read qwords; decides technique `+2/+4` |
| 9 | Variation names for N=0,1,2,7,25..31,45..54 | read FXDB `indirect_diffuse_lighting` technique list (mode 1 ordinal 113) |
| 10 | The two remaining `0630D1D0` dispatch sites' dims and which dispatches 0630D566/0630D6FC/0630E7FB are | `main:0630D566`, `main:0630D6FC`, `main:0630E7FB` (regs rsi/rdx) |
| 11 | CS518 stores verified statically and in a native GPU fixture. Confirm in reference gameplay | AnyKyty GPU readback of `B3F0400` before/after 0630506E |
