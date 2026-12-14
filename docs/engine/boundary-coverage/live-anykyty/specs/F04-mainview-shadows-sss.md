# F04 — MainView shadow and subsurface compute (static spec)

Binary `8864ed04…679a`. Method note: the Zword MCP tool was not exposed to this worker; I used the CLI
`py -3.12 -B tools/zword/retail.py decompile` (output `target/zword/ps5-retail/<VA>.c`) for the functions that
have names in names.tsv (0644AFF0, 0644C660, 0643AC90, 0644C9C0, 0643D350). The unnamed ones (0643B3A0,
0643BEE0, 064AB0F0, 064AB6C0, 064241B0, 064ABF40, 064ACBD0, 0647AF00) are rejected by Zword ("unknown name or VA"),
so those claims come from Hex-Rays `target/pseudoc/06/<VA>.c` only (0647AF00 is a stub there: 11 lines). I did not
run `site` byte checks. Treat Hex-Rays-only claims as leads.

Wave-1 live data: `docs/engine/boundary-coverage/live-anykyty/run5final-uncovered-entries.tsv`. Entries 0643D350, 064ACBD0 and
064241B0 were executing live. 064ABF40 and 0647AF00 were on-stack. 0644AFF0 was on-stack once. 0644C9C0 was not seen.

## 0. Answer: what CS131 (0644C660 min/max) consumes

Bank parity: `bank = (int)g_CascadeCameraBankParity ^ 1`, row = bank*0x3360, so scene row base = `0xBE8BB38 - 0x61B8 + bank*0x3360`.
Native `scene_flags_va(parity)` in `post/native_lighting/title.rs:198` uses the same `^1`. `cascade_live.rs:131` takes
`base = scene_flags_va(parity) - 0x61b0`.

Inputs read by 0644C660 (Zword 0644C660.c:38-79):
- **Cascade depth** = row `+0x61B8` (`v2[0x17d1767]`): a keyed-target wrapper (`+8` → backing; `wrapper+0x12 >> 1 & 0xF` = mip;
  backing `u16[0x38] >> mip` = width). It is only *sampled*. It is bound through the effect's own descriptors, not through
  the `g_be85b8x` semantic slots, so it appears in the CPU code only for width and mip. It is never bound by 0644C660 itself;
  its access record is made earlier in 0644AFF0 (see §1: `RecordResourceAccessBookkeeping(...,0,v58,...,0x83)` at 0644AFF0.c:~320, kind 0x83 = read).
  Width `W = backing.u16[0x38] >> mip`, and `backing.u16[0x3A]` is the height (stored at `rsp-0x60`, used by processing). Native checks (`cascade_live.rs:40-47`) require mip 0, key 0x00820036 and extent.width == W.
- **Four storage images** (`rdi[...]+0x39c0` descriptor slots indexed by the 16-bit semantic ids `g_be85b8a/8c/8e/86`):
  `B8A ← row+0x6278` (`v2[0x17d1780-0x17d1767…]`, literally `v2[0x17d177f]`: `+0x6278`), `B8C ← +0x6280`, `B8E ← +0x6288`,
  `B86 ← +0x6220` if `byte[0BE8777C]==0` (`v2+0x17d1774` → +0x6220) else `+0x61D0` (`v2+0x17d176a`).
  Native code has the reverse spelling at `cascade_live.rs:58-60` (alt != 0 → 0x61d0, else 0x6220). That agrees with Zword.
  The code only stores the wrapper pointer in the descriptor slot (dirty bit `0x10 << (id&3)` in `rdi[4]`). The shader decides read versus write.
- **Pass selection**: effect `g_CascadeshadowsProcessingEffect` (names.tsv; native comment calls it `[0BE85B78]`), selector byte
  `CascadeShadowComputeMinMaxSelector` = `[0BE85B80]`. Pass record = `effect+0xC68` dword array indexed by selector, `bits[0x90f]` (9 bits at 15)
  → entry index; record = `effect+0xC70 + 24*idx`; program ptr = `effect+0xC60[record.u8[5]]`. Wave-1 gives hash 6D3F2FA4 (`shadowProcessing_computeMinMaxCompute`).
  The Zword store has `rdi[0x2433] = record`; this is the technique record the Vulkan side must resolve.
- **Dispatch groups (CPU values, not indirect)**: `x = W >> 5`, `y = (((W >> 2) & ~1) * (4 - mode3)) >> 3`, `z = 1`, `mode3 = (rsi == 1)` where `rsi = (scene row +0x3360*… `dword at bank+0xBE8BAC0` == 3`,
  i.e. the scene "cascade mode" dword at row offset `+0x6140` (native `cascade_live.rs:48`: `base + 0x6140`). Zword 0644C660.c:134 and 0644AFF0.c:284.
  Mode 3 gives three vertical bands (1 band less than 4). Height does not enter at all: y is a function of width only (height is 4× width bands). `cascade_live.rs:10-16` and its test are identical.

**Why MV-08 row 36 needs complete cascade depth.** CS131 reads the full 4-band depth (`4*W` tall). The depth is written by the shadow job
(`011F8700` through `011F9700` replay; docs/engine/native-firstframe-lightpost-contracts/shadows.md "depth producer") before the main-view
phase. If any cascade band is missing or stale the min/max outputs (B8A/B8C/B8E/B86) are wrong for every later reader (tile list
dilate, composite 0644C9C0, reveal 0643D350). Native currently refuses: `cascade_live.rs:113-116` `bail!("CS131 needs cascade depth writer receipt before {} storage writes")` after resolving the 4 storage images + depth (all of `missing` is empty at that point; the bail is unconditional).
The missing piece is a *writer receipt / ordering join* for the depth image (the `tracked_whole_access` state is read at `cascade_live.rs:102` but not turned into a barrier+dispatch). No new CPU facts are required: all inputs of the dispatch are resolved on lines 27-100.

## 1. MV-08 `RunCascadeShadowTileClassification` 0644AFF0 (call site 036A518B, seq 87 in native pass list, range 70)

1. Producer/call site: callee of `MainViewRenderPhase_ExecuteJob` 0369E590 at 036A518B (`run5final-uncovered-sites.tsv:982`, 0 hits: not seen live; wave-1 says on-stack once).
   Internal call sites into min/max: 0644B40F and 0644C4DB (wave-1), classifier work 0644BB71 (compute dispatch `RecordScheduledItemComputeDispatch`), 0644C3C4 (0643AC90 tail).
   Gates (Zword 0644AFF0.c:127-134, 270-300; native `cascade_processing.rs:21-39`):
   - `v3` (processing) = `scene row+0xBE8BB30-ish` byte `&2 >>1` with `row dword (+0xF0 from scene flags) - 0xD >= 0xFFFFFFFA` i.e. mode in 7..=12, and `float [0D79AF38] > 0`.
     Native: `processing = f32(0x0D79AF38) > 0 && (7..=12).contains(u32(scene_flags+0xF0)) && flags&2 != 0`.
   - classifier owner `CascadeShadowClassifierOwner`; `owner+0x108 == 1` = async active; `owner+0x122` = order (1 = classifier before min/max, 0 = after).
   - Order of CPU calls: if processing: `sub_26116c0(ctx)` (context/begin) → `DispatchCascadeShadowMinMax(ctx, mode==3)` →
     [if owner+0x108==1 and owner+0x122==1] `DispatchCascadeShadowClassifierWork(owner, ctx)`; then the "processing" body (per-cascade loop, up to 4, forced 3 in mode 3);
     tail: `if owner && owner+0x108==1 && byte[0BE85B85] != 0xFF` supplemental arm (BF0 alias bookkeeping) then tail `DispatchCascadeShadowClassifierWork` (line 849, tail call).
   - `ThirdFinishWeakCell != 0` wraps each call in `sub_0` helpers (weak-cell/profiling scope; not renderer state).
   Live: run5final shows 1 on-stack observation and no executed entry; the gate truth is not established by wave-1. See §7.
2. Inputs: `CascadeShadowClassifierOwner` (owner+0x10..+0x40 buffers, +0x18 view, +0x108, +0x122), `CascadeShadowAuxResourceRecordRoot` (0C167830, +8 count ≥5 & +0x248 != 0
   gate the second dispatch of 0643AC90), `CascadeShadowAuxStateRecordRoot+0x184`, scene row views `+0x6228 (B9E)`, `+0x61D0 (B88)`, others via `B90/92/94/96/98/9A`
   at row dwords `6262/6264/6266/6284/6286/6288`, `g_be85ba2` (BA2: 16-byte constant, horizontal `i*mipWidth`, vertical `(i+1)*(mipHeight>>2)-1`, byte `[0BE86BF0]^1`),
   `g_be85b85` (B85 supplemental selector).
3. GPU work: (a) min/max §0; (b) classifier 0643AC90 (§2); (c) main "processing" compute: effect `g_CascadeshadowsProcessingEffect`, per cascade `i < count` where
   `count = (mode==3) ? 3 : min(4, row dword +0x…758)` (Zword 0644AFF0.c:~440), selector bytes from B81/B82/B83 (0xFF = skip); dispatch `(W>>6, mipHeight>>8, 1)`
   where W is the same backing width `>> mip` (`rsp-0x64 >> 6`) and the Y term is `(backing.u16[0x3A] >> mip) >> 8` (`rsp-0x6c`: `*(rsp-0x5c) >> 8`, `rsp-0x5c = height >> mip`). Inferred from decompile, not byte-verified.
   Access kinds: 0x85 read-storage for owner views `+24,+64,[0BE85BF0]`, 0x83 sampled for depth/tile views, 0x81 for one write. A tail arm uses `RecordResourceAccessBookkeeping(...,0x83)` on `[BE85BF0]` row +0xBE8BB90.
   Each dispatch ends with the command-context ring check (`WaitRendererWorkerSemaphoreOnce`/`RolloverRendererCommandContext`), i.e. rollover of the DCB segment: native must not copy that.
4. Outputs/consumers: tile masks and min/max for MV-09 (0644C9C0) composite and MV-16 reveal 0643D350; BF0 alias is `[0BE85BE8]`'s companion (composite colour).
5. Native: `post/native_lighting/passes.rs:367-396` declares `CascadeShadowTileClassification` (MV-08, range 70, `NativeStep::CascadeTiles`); `cascade_processing.rs` implements gate selection; `cascade_live.rs:121-146` records nothing
   yet: both arms `bail!`. Cut VA: 0644AFF0 entry (hook already at the MV-08 anchor). Native change:
   - CS131: add depth read barrier from the shadow depth writer's receipt (`keyed::sampled_depth_root` already resolves the view, `cascade_live.rs:34`), then dispatch `groups(W, mode)` with the four storage images
     (`cascade_storage::acquire`, base-level views, `cascade_storage.rs:90-134`); effect/pass via the same `PassStages::Compute` route used by `depth_processing.rs:~175`. Publish four output receipts.
   - Refusal justification (AGENTS "refusal kept only when native would otherwise compute the wrong thing"): refusing when the depth image has no writer receipt is legitimate (stale depth gives wrong min/max). It should log once and still allow siblings (processing arm, classifier) to be
     collected; currently `minmax(...)?` aborts the sibling classifier (`cascade_live.rs:138`). Change: collect min/max failure, still evaluate the classifier arm, report together.
   - Stock CPU that must keep running: `0298FF80`/`029905F0` quad builder → `0BE7EF20` payload and `dword[0BE846A0]` (see shadows.md), `PublishTransientShaderConstantRecord` data, owner field updates (`CascadeShadowClassifierOwner`).
6. Open facts: §7.

## 2. `DispatchCascadeShadowClassifierWork` 0643AC90 (Zword)

- Call sites 0643B1C4 (first) and 0643B304 (second, wave-1 "2 dispatch sites"); Zword shows `RecordScheduledItemComputeDispatch` at lines 121 (`((ceil(sH/16)*ceil(sW/16)) + 0x3f) >> 6, 1, 1`) and 291 (`ceil(sW/16), ceil(sH/16), 1`, selector arg 0x90f).
  `sW = WorldBatchScissorScreenWidth`, `sH = RetailRegularTailExpectedSecondDepthExtent` (globals as named; mixed width/height naming, check at runtime).
- The 2nd dispatch is conditional on `CascadeShadowAuxResourceRecordRoot+8 >= 5 && +0x248 != 0` (line 243). The first dispatch returns early on the ring check.
- Constants: `PublishTransientShaderConstantRecord(ctx, size, owner+0xb8, 0x50)` (80 bytes from owner+0xB8, line 229). `g_e6b6fec` read at 168/228.
- Consumer: owner buffers (`owner+0x10..0x40`) read by composite and reveal. Native: `cascade_live.rs:140-144` refuses with the owner pointer dump; no recorder exists.
  `cascade_record.rs` (2665 lines) and `post/native_lighting/cascade_record/handoff.md` hold the CS121/122/123/124 recorders for the composite arm. The classifier-dispatch join to them is the item still open in handoff.md ("exact writer-to-argument allocation linkage").

## 3. MV-09 `RenderCascadeShadowComposite` 0644C9C0 (call site 036ABC5A; not seen live in run5/run5final)

- Zword 0644C9C0.c:1312-1320: `sub_643aa30(owner, ctx)` (not in my scope), `sub_643b3a0(owner, ctx)` (CS123), `sub_643bee0(owner, ctx)` (CS124 plus more), `sub_227890`, then second variant `sub_643aa30` at 1320 (paired 125/128 or 126/129 per handoff.md).
- `0643B3A0` (Hex-Rays): one compute `RecordScheduledItemComputeDispatch(a2, (w+7)>>3, ((715827883*(h+5))>>32), 1)` at line 559 (i.e. `(h+5)/6`), gate `byte_BF032F6 & 1` (lines 362, 444), uses `RecordResourceAccessBookkeeping` kinds 0x85/0x83.
  Constant upload via `UploadAndBindTransientBufferViewDcb` (00090C10) per wave-1.
- `0643BEE0`: five dispatch sites (wave-1: 0643C552/C7F7/CAEF/CE25/D13E); Hex-Rays shows `(v69+7)>>3 × (715827883*(v70+5))>>32` at line 472 and `(v93,1,1)` at line 594; same BF032F6 gate.
- Draws: rectangles/tinted (shadows.md Composite section). Native: `passes.rs:399`, `select.rs:133`, `decl.rs:74`; `cascade_record.rs` holds the CS123/124 recorders (see `cascade_record/handoff.md`: "implementation complete for supported paths").
- Open: whether it runs on the first world frames (not seen live). Runtime probes §7.

## 4. MV-16 `DispatchShadowRevealTiles` 0643D350 (call site 0643D656 inside 0644C9C0? No: wave-1 `run5-console-sites` lists 0643D656; MV-16 entry via 036BABDB in 0369E590; executed live 10 times)

- Zword: single `DcbDispatchIndirectWithStateFlush(ctx, argBuf, i<<5, …)` inside a loop of 18 tile classes `i`; indirect arg offset `32*i`.
- Per class: effect root `owner+8`, selector byte `owner+0x85`, pass record at `24*i` offset (identical encoding to §0), constants `PublishTransientShaderConstantRecord` publishing 4 bytes `i + 32*count` (`CascadeShadowRevealPayloadQuadCount`), upload of payload `[0BE7EF20, 64*count)` by `UploadAndBindTransientBufferViewDcb`,
  sampled `g_retailSceneTailTextureA4A0` (`[0BF1A4A0]` → `+8 → +0x40`, 80×45 format 0x3E).
- Indirect argument buffer = `owner+0x10`. Producer = classifier arm (0643AC90 + CS124). Consumer = deferred lighting/draw of reveal masks.
- Native: `passes.rs:484` (MV-16 compute lane), `decl.rs:83`, `contracts/reveal-native-index.md`, `cascade_record.rs` exact 18-way reveal behaviour (handoff.md). `hermes` coverage exists for the recorder; wave-1 "uncovered" means the title call had no native owner hit by the live AnyKyty run, not that Rust is missing.

## 5. Subsurface scatter family (Hex-Rays only)

Effect: `g_SubsurfacescatterEffect` (`+0xC68`/`+0xC70` tables; selector `byte_BF1FD89`; pass via `bits[15..24]` encoded index, same scheme as §0).
- 064AB0F0 (MV-15/16 call site 036B68E3 in 0369E590, `064AB63B` dispatch, 5 live samples): dims `(a1[10]+8)+63 >> 6, 1, 1` (a1+0x50 field dword `+8` = element/pixel count; `v50` at line 223). Access kinds: one 0x87 (135, indirect/other), several 0x85 reads.
- 064AB6C0 (call 036B6925, 036BA75F; 1 live sample): `RecordScheduledItemComputeDispatch(v15, v61, v60, 1, a7)` (5-arg form, lines 82-222). Dims `v61,v60` derived from args; pairs with 064AB0F0.
- 064ABF40 (036B698A MV-15 / 036BBB55 MV-16; on-stack in run5final, 8 sites): first dispatch `(1,1,1)` (line 266, a single-thread job: counter/args build) then a second stage under `word_BF1FD8A != 0` with access 0x83/0x85 and an indirect dispatch via `DcbDispatchIndirectWithStateFlush` (wave-1 00923CB0 8 live samples).
- 064ACBD0 (036B6994 MV-15 / 036BBB66 MV-16; 6 live samples): same as 064ABF40: dispatch `(1,1,1)` at line 227 then a second dispatch (line 361 selects the subsurface pass again).
- Gate for all: `byte_BF1FD89` selector and `word_BF1FD8A`. Outputs: SSS scratch/tile list consumed by the lighting resolve (later MV-15/16 draws). I did not recover resource identities.
- Native: no owner in `native_lighting` found by grep for these VAs (only listed names above). Proposed: one `SubsurfaceScatter` owner next to `post/native_lighting/passes.rs`, same FXDB route as `depth_processing.rs`; the indirect args buffer must be produced by the (1,1,1) stage of 064ABF40/064ACBD0 and consumed by the second stage; do not replace one without the other.

## 6. 064241B0 (MV-09 lighting step; called twice; sites 036A8A8C, 036A8AA8; 1 live sample)
- Hex-Rays: effect `g_ScatteringTransmittanceSystemEffect`, selector `byte_BE45378`; dispatch `((w+3)>>2, (h+3)>>2, mode==3 ? (d+3)>>2 : 1)` at 209 from three scene size dwords; constants row 11 plus per-frame textures from `BE454xx` tables indexed by `dword_BE45B74` with black default fallback (wave-1). 
- Native: not found by grep. Treat as a separate scattering-transmittance compute owner.

## 7. 0647AF00 (MV-16 lighting group; site 036BDCE0; on-stack)
Hex-Rays output is a stub (11 lines). Zword refuses the unnamed VA, so nothing new can be claimed. Wave-1: 1732 insn, 16× `RecordResourceAccessBookkeeping`, 2× `RecordScheduledItemComputeDispatch`, 2× `RendererDrawAuto`. Needs `names.tsv` entry then a fresh Zword pass.

## 8. Open facts that only a runtime read can settle
1. Gate truth for MV-08: read float `main:0D79AF38`, dword `scene_flags(parity)+0xF0`, `u8[scene_flags]&2`, `u8 owner+0x108`, `u8 owner+0x122`, `u8 main:0BE85B85`, and `u8 main:0BE8777C` (selects B86 source +0x61D0 / +0x6220). Probe: `name main:0D79AF38 f32`, etc., at the 036A518B call.
2. Mode word `scene row +0x6140` (base+0x6140 in native) = 3 or 4 on the live bank, and `backing.u16[0x38]`, `backing.u16[0x3A]`, `wrapper.u8[0x12]` of row +0x61B8 (native expects mip 0, key 0x00820036).
3. `[0BE85B80]` (selector) and `[0BE85B8A/8C/8E/86]` (ids, non-zero required) at 0644C660 entry; `[0BE85B78]` effect pointer (alternatively `g_CascadeshadowsProcessingEffect`).
4. Producer of the depth image: which job (011F8700 shadow draw replay) completes before 036A518B in the same frame and what its backing generation is. Needed to create the writer receipt that `cascade_live.rs:113` asks for.
5. For 0643AC90: `WorldBatchScissorScreenWidth` and `RetailRegularTailExpectedSecondDepthExtent` values at 0643AC90, and `[0C167830]+8`, `+0x248`.
6. SSS: `byte BF1FD89`, `word BF1FD8A`, argument buffer address at 064ABF40's second stage.
7. Whether 0644C9C0 executes in the first world frames (not seen in either live run).
