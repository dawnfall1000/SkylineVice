# Post / temporal required-output producer contracts (read-only recovery)

> Recovery working notes, not the implementation authority. Read README.md and contracts.tsv first. Later ELF-checked corrections in lighting-worklist-cut.md, temporal-detail.md and output-handoff.md supersede conflicting statements here; do not dispatch from a stale row. Unknown selectors are data inputs, not permission to disable a pass.

Pins: runtime `984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2` (via `git show`, abbreviated `984c0e8f:`), docs `38c22329403a4bb743425815d5c5bee0ede1e1bf` (`38c22329:`; the S5 passlist and spec.md in this workspace are byte-identical to it). PseudoC = `D:/SkylineVice/target/pseudoc/<AA>/<ADDR>.c`. Disassembly = `D:/SkylineVice/target/wk-spec-S5/post_dis.txt` (cited `post_dis:LINE`). No builds, boots, GPU or DB access, no code edits. Companion files: `post.tsv` (39 rows, fixed header), `post-names.tsv` (24 new names; existing names kept).

Gate status: the r350a gate sample (`S6b/gates_runtime_r350a.json`) covers loading only. It samples only `BF0C5F1` (0) and `BF6DF00` (0, x8) of the post cells. `B3D2128`, `E3BDD41`, `B3D2130`, `BF0E388`, `B3D1808/1848`, `BF0E700`, `E384158` are NOT sampled. Selected world gates are UNKNOWN. Nothing here forces quality or RT off; every skip below is an engine gate only.

## 1. What is proved

1. **Entry.** `03837D00` has a single parameter, `edi` = view (-1 main). Callers are `0113D6E1` in `RenderRetailRegularCallback` (`0113C130.c:855`, `RenderFrameWithTemporalReconstruction(0xFFFFFFFF)` run inline), `011F5D78` and `02DA50E4`. The decompile is skipped (`03837D00.c:1-8`, 138639 B), so every fact below comes from disassembly, named callee pseudoC and the S5 passlist. The runtime claims only view -1 from caller `0113D6E6` (`984c0e8f:entry.rs:51-53`).
2. **Recorders: none exist.** `RECORDERS` is `vec![None; 28]` (`chain.rs:43-47`). `PO-16, PO-20, PO-25, PO-27` are `RefuseOutput` (`table.rs:91,95,100,102`) and the preflight refuses (`chain.rs:214-237`). This is the known diagnosis. Other passes `Skip`, logged once (`chain.rs:101-110`).
3. **Next actual consumer of the post output.** After `03837D00(-1)` returns, `0113C130` chooses the owner `v205`. In the ordered-UI case it is `*(g_retailRegularCallbackColorOwner+8)`, or `g_orderedUiSourceCell5C0`, or the alternate output target (`0113C130.c:905-950`). It then runs the ordered UI/movie (`RenderRetailOrderedUiOrMovie`, `RenderRegularUiOverlayTraversal`) and `ActivateCameraForRendererWorker` (`:1235-1262`). Finally it calls `CompositeRetailSelectedColorIntoOutput(v205, 0)` (`:1285`) or `(sub_5308BB0(), v205)` (`:1293`).
   - `02F5F0C0` takes owner `a1` and destination `a2`.
   - `a1+8` is a resource-registry entry, with access recorded as `131` (`02F5F0C0.c:89-95`).
   - When `a2` is 0 the destination is `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`. If `g_retailHdrOutputEnable==1 && RetailTransientRendererMode==1` and `fs:-0x418` is non-null, it is `g_retailSceneModeSelectedColorTarget` instead (`02F5F0C0.c:98-112`).
   - It draws a 3-vertex rect-list, primitive 0x11 (`:163-330`; `984c0e8f:startup_composition.rs:1-14`).
   - **Therefore the post chain's output is the selected output colour target.** Which writes land on it before the UI is decided inside the PO bodies. Ordering is PO-28, then UI, then `02F5F0C0`.
4. **Post output target producer.** `CreatePostFxSceneTargets 03868C30` (`03868C30.c:19-30`) builds, in order:
   - the legacy 6-target TemporalAA bank only if `GetSelectedTemporalReconstructionMode() <= 1`;
   - `CreatePostFxDisplayGridBanks` and `CreatePostFxOutputTarget 03868D10`;
   - `BuildLuminancePyramidTargets 01BC5CB0`;
   - `sub_3868F70`, `BuildRetailSmallTypedGridPair`.

   `CreatePostFxOutputTarget` calls `CreateKeyedRenderTargetAndView(key 12124323, …, {w=a1, h=a2, d=1, 1, fmt=(2*g_retailHdrOutputEnable)|0x18, 255…})` (`03868D10.c:12-24`). That is engine format code `0x18` (SDR) or `0x1A` (HDR). The Vulkan mapping was not looked up here (see section 6).
5. **Temporal mode selection (CPU, exact).** `029934D0.c:14-22` plus the nine inline copies listed in `table.rs:130-145` and `temporal.rs:25-96`:

   ```
   if (!byte E3BDD41 && byte B3D2128) mode = dword B3D2130
   else {
     flags = dword B3D212C
     if (!flags) { flags = Query02AFC290(); store B3D212C; if (!flags && !(B3D2128&1)) re-query + store }
     init-once E0E7650 = sceKernelHasTrinityMode()!=0   (guard E0E7658)
     mode = E0E7650==1 ? ((flags&0x10)==0)+5 : 6
   }
   ```

   Mode 5 is PSML, 6 is TAA2U, and <=1 is legacy TemporalAA. `Query 02AFC290` ORs both owners' vslot2 capability bits (PSML 0x10 usable, TAA2 `062E8030` ORs 0x20; `comments.tsv:2363,3749`).
   - The 9 copies are at `038410D5/03842003/0384202B` (PO-12), `0384C386/0384C41F` (PO-21) and `03856B0F/03856B38/03856B67/038570C2` (PO-27). Their 18 `B3D212C` stores live in the out-of-line blocks `03841A99, 03842697, 03842625, 03858104, 038583F3, 038581AB, 038583A5, 03858213, 03858267` (`global_writes_post.tsv:4`).
   - `B3D2130` is written only at `064B09E9/064B1060/064B1388` with values 5 or 6 (`029934D0.c` r66 comment). The post chain never writes it.
   - Overriding to TAA2 (PSML never runs) is already implemented as native state (`temporal.rs:66-69`).
6. **Temporal producer call (PO-13), proved from disassembly.**
   - **Mode >= 2 vs legacy.** `03842016` and `0384203E` compare `B3D2130` (>=2) to choose the engine-owner path against legacy TemporalAA; `post_dis:7950-7957`.
   - **Input record.** Inputs are filled into a 176-byte record at `rsp+0xD90` (`post_dis:7959-8021`, `8291`, `8318`).
   - **Owner dispatch.** The owner is `ActiveReconstructionOwner B3D2138`, which is `Taa2ReconstructionOwner B3D2DB0`. `03842910` stores `B3D2140 = input+0x3C`. If it is 0, `call [owner_vtbl+0x68]` (`0384295B`, `RecordTaa2Reconstruction 062EAE60`, vptr slot `A34C548`) runs with `rdi=&result(rsp+0x9C0)`, `rsi=owner`, `rdx=&input` (`post_dis:8340-8357`). If it is non-zero, `call [vtbl+0x80]` (`03842920`, `RecordTaa2OutputCopy 062ED320`: history copy with blit variant 7 via `RecordTaa2ResolveBlit`, `062ED320.c:12-24`) runs instead, and the result is `owner+0x58..0x78` and `owner+0x70..0x90` (`post_dis:8350-8355`).
   - **Nested compute.** `DispatchNestedTaa2Compute 062BB350` (edi=2, esi=[B3D3130], edx=[B3D3134], groups `(v+15)>>4`) runs at `03842D51` unless `B3D2140==0 && input+0x3E!=1` (`03842965-0384296F`).
   - **Result record.** The 64-byte record at `rsp+0x9C0` is copied to `rsp+0x2E0..0x318` at `03842D56` (`post_dis:8566-8571`). That is the scene tuple read as input +0 by this pass (`[rsp+0x310]` if non-zero, else `[rsp+0x2E0]`) and, by inference, by later passes. The same record is also copied to `rsp+0x1500` at `038438AE`. This is why TAA2 output is not optional for downstream passes.

### TAA2/TAA2U input record (176 B at rsp+0xD90; mode >= 2 path, `post_dis:7959-8021`)

| off | source | note |
|---|---|---|
| +0x00 | `[rsp+0x310]`, else `[rsp+0x2E0]` | scene tuple slot 0 (colour) [I] |
| +0x08 | `[BF1A428]` = `TemporalReconstructionInputReference08` | |
| +0x10 | `[D6FABF8]` = `g_retailSceneReconstructionDepthSampledAlias` | depth |
| +0x18/+0x20 | `[rsp+0x1B0]`, `[rsp+0xF8]` | locals; producers not traced |
| +0x28 | `[D6FABE0]` | |
| +0x30 | `[E769EF0]` (`RetailDefaultBlackOpaque2dSlot`) or `[BF0E718]+8` | `BF0E718` is written at `0383CB5E` (PO-09); selector is bit0 of local `[rsp+0x1A0]` |
| +0x38 | float `[E79118C]*[9C7A08C]` | |
| +0x3C | byte `[rsp+0xD0]` | becomes `B3D2140` |
| +0x3D / +0x3E | `BF0E5F2[idx]^1` / `BF0E5F0[idx]` | idx = `[rsp+0x30]`; +0x3E is also `owner+0x118` |
| +0x40 / +0x48 | `DCC8350[ ([E6B6F90+0x58 or 0x5C])*0x730 + 0x6D0/0x6D8 ]` (jitter) | `*[9C7E294]` on +0x48 |
| +0x50 | `[BF0E0F0 + idx*16]` | |
| +0x60 | `[rsp+0x60]` | flag `B3D2130>=2` |
| +0x68 | r12 | |
| +0x70/+0x78/+0x80/+0x88/+0x90 | `[BF6DF20]`, `[BF6DF28]`, `[rsp+0xE0]`, `[BF6DF30]`, `[BF6DF38]` | |
| +0x98 | `[BF6DF40]` (or 0 when +0x60 is 0) | |
| +0xA0 | 6-bit mask from `[r13+0x5D94/…/0x7774] > 0` (`post_dis:8300-8318`) | |

The fixed constants at `038429A…` set the TAA2 uniform buffer. The `0xD0`-byte constant block is published through `PublishTransientShaderConstantRecord` (`00090520`) at `03842AA5` and bound to the effect slot word `B3D3156`.

The record fields `+0x00..+0x98` are all engine resource or constant cells. Their formats are NOT resolvable statically in this pass (see section 6).

## 2. CPU global writes (proved set; extent unreproduced)

`global_writes_post.tsv` lists 38 direct-store cells: `AF08870`, `B3D18C0`, `B3D212C` (x18), `B3D2140`, `B3D2B48`, `BF00FC0/E0/E8/EC/100C`, `BF0D458/45C/460`, `BF0D5E4/E8/EC`, `BF0DC94`, `BF0DE50/51`, `BF0E389/38A/38B`, `BF0E444/44C/460/480/481/484/488`, `BF0E5F4`, `BF0E718`, `BF6DBE8`, `C036A00/20/30/38`, `C0664EC`, `CD26108`. The chain writes only `B3D212C` (and `E0E7650`) today (`chain.rs:9-16`). Every other store sits behind an undecoded renderer-context or per-pass branch, so a native completion must reproduce them at the stock program points before claiming the frame. Indirect stores are not enumerated (S5 open item 7).

## 3. Persistent histories and retirement (what is proved)

- TAA2 owner `B3D2DB0` (vtbl `A34C4E0`):
  - vslot6 `062EA560` returns `[owner+664+8*byte(+465)]` (history ping-pong).
  - vslot8 `062EA570` picks blit variant 5/9 by HDR/format.
  - vslot14 `062ECED0` rebuilds colour/history from render (`D6FABB0/4`) and output (`D6FF360/4`) extents.
  - vslot16 `062ED320` copies output to history (variant 7).
  - vslot4 `062E9F20` retires roots and deferred descriptors.
  - vslot1 `062E7FF0` retires the receiver effect.
  - The transient pair at `owner+0x58/0x60` and `+0x70/0x78` is created from `0386B639/0386B682` (`startup_taa_transient_pair.rs`).
  - Evidence: `comments.tsv:3748-3763`.
- Legacy bank (mode <= 1): `BuildLegacyTemporalAaSixTargetBank_Candidate 062B7200`; state block `BF0E2D0..BF0E4B4`, 0x4C-stride per view.
- Exposure adaptation (`RecordExposureAdaptationCompute 01FED3A0`) and luminance pyramid (`01BC5CB0`) are persistent. Their owner cells were not decoded.
- Unproved: the GPU first-writer and last-reader of the TAA2 history, and retirement ordering against the fence (`startup_taa_transient_pair.rs` header says the same).

## 4. Effect / technique identities

Only identities already in the repo are listed. Technique names are not asserted beyond them.

| effect | evidence |
|---|---|
| `taa_utilities` hash `E3981F81`, 18 classed bindings (`startup_taa_utilities.rs`, `984c0e8f`) | verified in runtime source; S5 spec.md:189 |
| TAA2 technique `688111F6`, names `09C7440C` (TAA2), `09C73652` (TAA2U), shader cells `g_TAA2Effect B3D3138` (`startup_taa2.rs`; `062BB350.c`) | verified |
| `postfx_aces B3CFAD0`, `HeatHaze BF0DCA0`, `TrailIntersect BF0DD40`, `ScreenTrail BF0F060`, `EntityMask B3CEDC8`, `BilateralGrid B3CED18`, `LocalExposure B3CF900`, `BlurredEdges BF0EFB0`, `TelescopicSight D749108`, `postfx BF0E708`, `lens_flares B3CF7D8` | effect-cell loads in the passlist; hashes only in S5 spec.md:185-212 (spec-derived, not re-verified here) |
| menu `postfx` technique | NOT proved; resolved at runtime by `ResolveRetailTechniquePassAndRecipe` |

## 5. Proposed disjoint file ownership

The proposal covers only the `post*` files named in the task. Unresolved items (section 6) must close first. No "finished change" is proposed for passes with open input questions.

| owner | files | scope |
|---|---|---|
| A: post chain | `native_post/{table,chain,entry,mod}.rs`, tests | recorder registry, CPU store replay at stock points (section 2), RefuseOutput removal only as recorders land |
| B: temporal | `native_post/temporal.rs` (+ new `temporal_record.rs`) | exact input-record builder (section 1.6), result record to scene tuple, B3D2140 branch, owner history (section 3), TAA2U recorder over `startup_taa2.rs` / `startup_taa_transient_pair.rs` |
| C: composition | `startup_composition.rs` | consume the selected output colour target as in section 1.3. The non-null owner (+0x28 sampled view) path exists. Add the PO-chain colour as the sampled source; no mirror/debug-blit substitute |

The first finished change that can be specified now is B: replay the 176-byte record and the `rsp+0x9C0 -> rsp+0x2E0` publication around the owner call. Its formats and extents are blocked by open question Q1.

## 6. Unresolved exact static input questions (closure blockers)

- **Q1.** The scene tuple `rsp+0x2E0..0x318` and the override `+0x310`. We need the producers of its eight slots, with format and extent, in `0113C130 -> 03837D00`. Every pass reads them.
- **Q2.** The post output target format `0x18/0x1A` (engine enum) -> `vk_formats`. Also what the `255` field in `CreatePostFxOutputTarget` means (mip count?).
- **Q3.** The TAA2 input +0x18/+0x20/+0x28/+0x88/+0x90/+0x98 and the `+0xA0` mask. Name the cells and their producers. Also resolve `[rsp+0x1A0]` bit0 (selects black default vs `[BF0E718]+8`).
- **Q4.** Whether PO-13 runs at all in the selected world. It needs `B3D2128/E3BDD41/B3D2130/B3D212C/E0E7650` (unsampled).
- **Q5.** The decompile of `RecordTaa2Reconstruction 062EAE60` beyond line 150: output views/formats and the history flag at `062EB0A2`. Also `StoreTaa2RawJitterInResolveConstants` layout.
- **Q6.** Which of PO-01..PO-28 actually write the selected output colour target versus working targets. Only PO-16/20/25/27 are labelled by the runtime, which is a decision, not proof. Needs a per-pass `SelectRenderPhaseColorTargets` argument trace.
- **Q7.** The 38-cell CPU store points (indirect stores not enumerated).
- **Q8.** Retirement of TAA2 history (GPU last use) and the exposure adaptation history cells.
- **Q9.** The 7 PO rows' effect-technique identities (`postfx`, menu technique); the `ResolveRetailTechniquePassAndRecipe` argument values.
- **Q10.** PO-05's two code segments and the `taa_utilities` 5-dispatch input and output images, extents and formats (`BINDINGS` lists the 18 semantic hashes only).
