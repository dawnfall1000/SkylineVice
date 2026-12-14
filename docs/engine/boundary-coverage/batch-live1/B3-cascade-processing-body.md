# B3: MV-08 per-cascade processing body of 0644AFF0 (CS132..136) — implementation contract

Static map only; no code changed. Sources: ELF bytes of `0644AFF0..0644C652` (disassembled and cross-checked against `target/pseudoc/06/0644AFF0.c`), `02F2F9A0` (selector scan), `contracts/semantic-routes.tsv` (stage -> semantic -> USER offset), `contracts/selected-reflection.tsv`, native owners on `integ/live1` (`cascade_live.rs`, `cascade_record.rs`, `cascade_record/receipt_joins.rs`, `cascade_storage.rs`, `cascade_processing.rs`, `sched/startup_row252_placement.rs`), live log `target/ps5-kyty-live1a.log.err`.
Confidence tags: **[ELF]** read from instruction bytes/data, **[TSV]** from the lowered reflection/route tables, **[LIVE]** observed in a boot log, **[INF]** inference to be confirmed by the listed probe.

This corrects F04 §1.3 where it differs (selector order, post-loop dispatch, dispatch dims, row offsets).

## 1. Control flow inside 0644AFF0 (processing on) [ELF]

`r13b` = processing gate (`0644B025..0644B060`, already `cascade_processing::select`). With it off, none of the below runs (jump `0644B357 -> 0644C41E`, late classifier only).

| Step | VA | What |
|---|---|---|
| A | `0644B36F` | early path if `owner+0x108==1 && owner+0x122==1`: begin ctx `26116C0`, min/max `0644B40F` (`call 644C660`), early classifier work. Otherwise begin ctx, min/max at `0644B40F`. (Second copy of the early arm: min/max `0644C4DB`, classifier `0644C506/C527`, `jmp 0644B423`.) |
| B | `0644B423..0644B8DC` | read-only setup for the body: loads depth wrapper row `+0x61B8`, access bookkeeping (see §5), binds 8 slots (§3). |
| C | `0644B8E3..0644B947` | selector array + count (§2). `count<=0` skips C/D and goes to E. |
| D | `0644B947..0644BBC0` | **loop, one dispatch per cascade** (§2, §4). |
| E | `0644BBF1..0644C3C4` | **post-loop single dispatch, CS136 mip generation** (§6). Gate: `owner != 0 && owner+0x108==1 && byte[0BE85B85] != 0xFF` (`0644BC02/BC08/BC15`). Not gated on `owner+0x122`. |
| F | `0644C413` | late classifier `0643AC90` when `owner+0x108==1 && (!processing || owner+0x122==0)` (unchanged, `cascade_processing::select`). |

Native order = existing `steps()`: `MinMax, [Classifier early], Processing(body C+D+E), [Classifier late]`. "Processing" in `cascade_live.rs` becomes C+D+E; E is a separate step result so a CS136 refusal does not hide the loop result (collect failures together, rule in AGENTS.md).

## 2. Per-cascade selection and count [ELF]

- Effect: `[0BE85B78]` = `g_CascadeshadowsProcessingEffect` (`0644B448`). Native: `EffectReadiness` for `cascadeshadows_processing` (as `linked_paths` does); pass = `effect.pass(selector, 0)`; stock: `bextr [effect.C68 + sel*4], 0x90f -> idx; record = effect.C70 + 24*idx; program = effect.C60[record.u8[5]]` (`0644BA0E..0644BA3C`, record stored to `ctx+0x12198`).
- Selector bytes are written by `02F2F9A0` by technique-name hash (one-at-a-time hash of the lower-cased name; verified for all six) [ELF+computed]:

| Byte | VA | hash | technique | selector (= technique index) | CS |
|---|---|---|---|---|---|
| `B80` | `0BE85B80` | 6D3F2FA4 | shadowProcessing_computeMinMaxCompute | 1 [LIVE] | 131 |
| `B83` | `0BE85B83` | 10F865AB | minMaxDilate5x5Compute | 2 | **132** |
| `B82` | `0BE85B82` (hi byte of word `0BE85B81`) | 389933C9 | minMaxDilate3x3Compute | 3 | **133** |
| `B81` | `0BE85B81` | 1D4F594E | minMaxDilate1x1Compute | 4 | **134** |
| `B84` | `0BE85B84` | 93CE46D9 | minMaxCopyCompute | 5 | 135 (not referenced by 0644AFF0) |
| `B85` | `0BE85B85` | 7481C008 | minMaxGenerateMipMaps | 6 | **136** |

  Selector index = `inventory.tsv` selector column (131..136 -> 1..6). A byte of `0xFF` = technique absent.
- Per-cascade selector array (`0644B8DC..0644B922`): `vmovd xmm0, word[B81]; vpshufb` with mask `01 01 00 00 ..` (`09ABB740`); `vpinsrb xmm0,[B83],0`; stored at `rbp-0x34`. Result **`sel[0..3] = [B83, B82, B81, B81]`** = **cascade 0: CS132 (5x5), 1: CS133 (3x3), 2: CS134 (1x1), 3: CS134 (1x1)**. Loop index `i` selects `sel[i]`; `0xFF` skips the dispatch but `i` still advances (`0644B954`, constants of later cascades are unchanged).
- `count` (`0644B8E9..0644B914`): `n = row[+0x6140]` (dword); `count = (mode_at_minmax == 3) ? 3 : min(n, 4)` where `mode_at_minmax` is the same dword reloaded at `0644B42A`. Live: n=4 -> 4 cascades [LIVE]. Existing `processing()` already reads `base+0x6140`. Mode 3 therefore runs CS132, CS133, CS134.

## 3. Bindings (all rows are relative to scene row base `base = scene_flags_va(parity) - 0x61b0`, parity already `^1` in `scene_flags_va`)

Row offsets are byte offsets = `dword index * 4`; row stride 0x3360. `rdi+0x39c0` slot table = storage descriptors indexed `id >> 2`; `rdi+0x40` = texture slot table; both with dirty bits (`1<<(id&3)`, `0x10<<(id&3)`). Semantic ids come from `LookupClassedFxdbSemanticId` globals (written at `02F2F9A0`); native resolves ids with `slots::engine_semantic_id(image, class, hash)` exactly as `linked_paths` does for CS131 (path -> `(table, slot, hash)`), so the descriptor -> semantic join is by hash, not by hand-written offsets.

### 3a. Loop (CS132/133/134) — one set bound once before the loop (`0644B4F7..0644B8D3`) [ELF] + USER[2] paths [TSV]

| Semantic | Global (id) | Hash | Row offset | Kind | CS132/133/134 USER path | Lowered binding (CS132) |
|---|---|---|---|---|---|---|
| B9E | `0BE85B9E` | 60CAEA61 | `+0x6228` | sampled 2D float (texture slot) | `USER[2]+0x0` | 0:2 SampledImage |
| B88 | `0BE85B88` | 0E081C2E | `+0x61D0` | storage 2D | `USER[2]+0x20` | 0:3 |
| B94 | `0BE85B94` | 9E7E93C6 | `+0x61E8` | storage 2D | `USER[2]+0x40` | 0:6 |
| B98 | `0BE85B98` | 565ED6E4 | `+0x6238` | storage 2D | `USER[2]+0x60` | 0:8 |
| B96 | `0BE85B96` | A87062C0 | `+0x6230` | storage 2D | `USER[2]+0x80` | 0:7 |
| B9A | `0BE85B9A` | ADE7B7A7 | `+0x6240` | storage 2D | `USER[2]+0xA0` | 0:9 |
| B92 | `0BE85B92` | A2183B7D | `+0x61E0` | storage 2D | `USER[2]+0xC0` | 0:5 |
| B90 | `0BE85B90` | 39433184 | `+0x61D8` | storage 2D | `USER[2]+0xE0` | 0:4 |
| BA2 | `0BE85BA2` | C69BD429 | per-cascade constant, class 3 | 16-byte constant | `USER[2]+0x100` chain | 0:0 StorageBuffer `[0x100]` |
| frame row | `CascadeFrameAddressSemanticId` | A6D779F9 | not bound by 0644AFF0 | class 3 constant, 0x290 bytes | `USER[2]+0x108` chain | 0:1 StorageBuffer `[0x108]` |

CS132 (5x5, 1368 ins), CS133 (3x3), CS134 (1x1) share the identical descriptor layout [TSV], workgroup 8x8x1, push `4d` (user pointer only). None uses B86/B8A/B8C/B8E/B9C.

### 3b. Tail (CS136) — rebinds a second set (`0644BC22..0644C212`)

| Semantic | Row offset | CS136 USER path | Lowered |
|---|---|---|---|
| BA0 (`0BE85BA0`, hash 274EEE7B, class 0) | `+0x6210` | `USER[2]+0x0` sampled | 0:1 |
| B9E | `+0x6268` | `USER[2]+0x20` sampled | 0:2 |
| B88 | `+0x61F0` | `+0x40` storage | 0:3 |
| B94 | `+0x6208` | `+0x60` | 0:7 |
| B86 (`0BE85B86`, E71861C2) | `+0x6248` | `+0x80` | 0:4 |
| B98 | `+0x6258` | `+0xA0` | 0:9 |
| B96 | `+0x6250` | `+0xC0` | 0:8 |
| B9A | `+0x6260` | `+0xE0` | 0:10 |
| B92 | `+0x6200` | `+0x100` | 0:6 |
| B90 | `+0x61F8` | `+0x120` | 0:5 |
| frame row A6D779F9 | — | `USER[2]+0x140` | 0:0 buffer |
| static sampler | — | `USER[65535]` | 0:11 (static words, lowered, no binding work) |

Notes: the tail uses a different row set (`+0x61F0..+0x6268`) than the loop (`+0x61D0..+0x6240`). The min/max step's B86 (`+0x6220` if `byte[0BE8777C]==0`, else `+0x61D0`) is a third, separate wrapper; the tail's B86 is `+0x6248`. `+0x61D0` is both B88 of the loop and the alternate B86 of CS131 [ELF]. Do not infer aliasing from names; resolve each wrapper (see §8).

## 4. Dispatch and constants

### 4a. Loop dispatch (identical for every cascade) [ELF]
`W' = max(1, u16[backing+0x38] >> mip)` (`shrx` then `cmp 1; adc 0`, `0644B47D..0644B48F`), `H' = u16[backing+0x3A] >> mip`, with `backing = [row+0x61B8].+8` (depth wrapper), `mip = (u8[wrapper+0x12] >> 1) & 0xF`.
`groups = [W' >> 6, H' >> 8, 1]` (`0644B938`, `0644B941`, call at `0644BB71` -> `RecordScheduledItemComputeDispatch 00920B80`, ecx=1). Live depth is 1024x4096 mip 0 [LIVE] -> **[16, 16, 1]** per cascade. Same dims for CS132/133/134. Height is read from the title record (`backing+0x3A`), not from the Vulkan extent; `depth()` already asserts extent.width == `W` and mip == 0, add `extent.height == u16[backing+0x3A]>>mip`.

### 4b. BA2 constant, published per cascade (`0644B968..0644B9FA`) [ELF]
`PublishTransientShaderConstantRecord(ctx, id, &c, 16)`; id from `word[0BE85BA2]` (skip if 0):
- dword0 = `i * W'`
- dword1 = `((H'>>2) * (i+1)) - 1`   (`H'>>2` uses `backing+0x3A >> mip`, i.e. last row of band i; live W'=1024: `[0,1023]`, `[1024,2047]`...) 
- dword2 = `byte[0BE86BF0] ^ 1`
- dword3 = not written in the function (stack padding); native writes 0 (the shader's reflected access of dword3 must be confirmed via the lowered constant-buffer size; if read, flag).
- Native: one `FrameRing` slice per dispatch (pattern `upload_plane_prefix` / `reveal_scalars`), `InputUse::Ring { path: USER[2]+0x100 chain, slice }`. Never share one slice across cascades (the value differs). Use `byte[0BE86BF0]` read at record time (`Addr::Global(0x0BE8_6BF0)`).

### 4c. Frame row A6D779F9 (CS132..134 `USER[2]+0x108`, CS136 `USER[2]+0x140`)
Not published by 0644AFF0; stock context keeps the frame-row constant bound from the earlier common refresh. Native owner already exists: `prim/native_geometry/mesh_frame_row.rs` (`F_ROWS`: cell `0C036B24`, source `0C035430`, stride/size `0x290`, row index = lane slot from TLS). The processing body runs on the render job, not the title thread: use the same selected row as the frame (`LaneSlot` of the frame's thread) or the row used for MV frame constants; **[INF]** `CascadeFrameAddressSemanticId` has class 3 hash A6D779F9 identical to the cell at `0C036B24` (name/hash equal per `02F2F9A0:3278/ docs/history/ps5-frame-context-semantic-inputs.md`). Probe: log-once `id[0BE85B..]` vs `[0C036B24]` at the call. Copy 0x290 bytes into the frame ring (one slice reused by the loop's 4 dispatches and CS136). If the lane-slot row cannot be determined for the job thread, that is a named refusal ("frame row A6D779F9 lane slot"), not a zero buffer.

### 4d. Tail dispatch (CS136, `0644C1CF..0644C3C4`) [ELF]
`dword_9C7D058 = 0.125f` [ELF data].
- `x = ceil( (W' >> 7) * 0.125 )`, if `x < 2` then `x = 1`
- `y = ceil( (((H' >> 7) & ~3)) * 0.125 )`, if `y < 2` then `y = 1`
- `z = 1`; `vroundss 0xA` = ceil. Live (1024x4096): `W'>>7 = 8 -> 1`; `H'>>7 = 32 -> 4` => **[1, 4, 1]**.
Selector `byte[0BE85B85]`; program/pass via the same effect-record lookup (`0644C22E..0644C290`). No constant published (no BA2 in CS136 reflection).

## 5. Stock access bookkeeping vs native tracking [ELF]
Before the body `RecordResourceAccessBookkeeping` is called with kinds: `0x83` (sampled read) for B9E `+0x6228` (`0644B4EA`) and, in the tail, BA0 `+0x6210` / B9E `+0x6268` (`0644BC8D`, `0644BCF6`); `0x85` (read-write storage) for the 7 loop storage rows (`0644B589..0644B861`) and the 8 tail rows (`0644BDFD..0644C18B`). These are the console's hazard registrations; they carry no extra data. Native equivalent: one `InputUse::Image { storage, write }` per reflected descriptor, and the image tracker (`preflight_dependencies`/`transition_inputs`) orders them; do not add a second bookkeeping layer. Stock also checks/rolls the command context after every dispatch (`0644BB76..0644BBEF`): console DCB management, do not copy.

## 6. Native mapping

### Owners to use (no new registry)
| Need | Owner |
|---|---|
| Selected pass + lowering + descriptors | `PreparedCompute::prepare(device, db, mounted_publication, ShadowProgram::Processing(132\|133\|134\|136), selector 2\|3\|4\|6, groups, &Default::default(), make)` with `make` = the `packet()` pattern of `cascade_live.rs` (reflection-driven: iterate `lowered.descriptors`, skip static samplers) |
| Storage view acquisition | `cascade_storage::acquire(image, wrapper, backing, device)` (row252 `resolve_transient_view`, `ViewRole::Storage`, narrows multi-mip views to the base mip) |
| Sampled view acquisition (B9E, BA0) | **gap**: `acquire` rejects non-Storage roles and narrows mips. Add `cascade_storage::acquire_sampled` using `resolve_transient_view` with `ViewRole::Sampled`, keeping the full `PlacedView::Image` range (sampled kernels may use the whole chain). Keep the same `PASS=70` window check and the same `Arc<PlacedTransientView>` lease. |
| Record + receipts | `PreparedProcessing::prepare(pass, frame, ProcessingSite{ source_va: 0x0644BB71, invocation: i }, rec, family)` then `record_processing_outputs`; CS136 site `source_va: 0x0644C3C4`, invocation 0 (the call sites quoted in F04 §1). Each distinct invocation reserves fresh `WrittenDependency` publications per output. |
| Results | `FrameCascade.processing` becomes a list (e.g. `Vec<(ProcessingSite, ProcessingResult)>`); `publish()` appends. MV-09 `0644C9C0` / MV-16 `0643D350` consume via `ProcessingOutput::input(path, sampled)`. |
| Constants | `FrameRing` slices (BA2 per cascade, frame row once) |
| Order/barriers | same job recording as CS131 (`services::with_job_recording`), `rec.key == Some(key)` check as in `minmax()` |

### Per-step contract (replace `processing()`; no gate-offs)
1. `mode`, `count` per §2. `count <= 0` -> go to the tail; no error.
2. Resolve the depth wrapper `[base+0x61B8]` -> `W'`, `H'` (§4a) via the existing `depth()` wrapper/backing reads. The body does not bind the depth image itself (none of CS132..136 reads it) — no depth receipt is needed here; the receipt dependency stays with CS131.
3. Resolve the 8 loop wrappers once: B9E sampled, 7 storage. Collect failures from all rows together (existing `missing` pattern) and log once with `{row offset, wrapper, backing, format, extent, mips, role}`.
4. For `i in 0..count`: `sel = [B83,B82,B81,B81][i]`; `0xFF` -> skip; map selector -> `ShadowProgram::Processing(131 + sel)`; prepare, record. Record order = i ascending (stock order; BA2 differs per cascade).
5. Tail (§4d): if `owner != 0 && owner+0x108==1 && byte[B85] != 0xFF`: resolve the tail row set (§3b), prepare `Processing(136)`, record. This sits inside `Step::Processing` but reports failure independently of the loop.
6. Publish all `ProcessingResult`s in the frame slot.

## 7. Producers, outputs, consumers, barriers

- **B9E (`+0x6228`)** is the only sampled input of the loop. **[INF]** it is a sampled view of CS131's pyramid output (B8A/B8C/B8E `R16_UNORM [512,2048]`, 3 mips, backing `0x10185c1a00` in the live log) or of B86 (`R16G16_UNORM [128,512]`). Probe: the log line of step 3 compares `backing` against the CS131 `resolved` backings. If B9E's backing equals a CS131 output: use the image tracker's tracked contents (CS131's `transition_inputs` already left GENERAL, write); if its placement `Arc` differs from CS131's output lease, `ProcessingOutput::input()` refuses (`processing sampled output alias mismatch`), so build the `InputUse::Image` with `dependency: None` and rely on the tracker + `preflight_dependencies` content check. If the backing matches no CS131 output and the tracker has no content, that is a genuine missing producer: keep the named refusal.
- **Loop storage rows** (7) and **tail storage rows** (8): decided by lowered SPIR-V (`PreparedCompute.write_only_paths`), not by name. Expected: write-only (outputs of the dilate/mip kernels), so Brief B2 decision 2 admits them as UNDEFINED -> GENERAL. Verification test: the reflection of CS132/133/134/136 must report which of these paths are read; any read storage image needs a tracked producer (for cascade `i>0` the previous cascade's output satisfies it through the tracker; for `i == 0` there is none -> refusal with the path name, not an invented clear).
- **Outputs:** the images behind B88/B90/B92/B94/B96/B98/B9A (loop set) and B86 + the tail set. Consumer: MV-09 composite `0644C9C0` and the MV-16 reveal `0643D350` (F04 §1.4). The classifier owner of the async path reads none of them.
- **Cascades i=0..3 write bands of the same images** (BA2 selects rows `[i*W', (i+1)*(H'>>2)-1]`). The recorder emits per-dispatch tracker barriers (whole image), so successive cascades are ordered compute->compute; the bands are disjoint so this is conservative, not required for correctness.
- **CS131 -> CS132..134:** CS131 storage write -> loop sampled/storage access: tracker barrier (STORAGE write -> SHADER_READ, layout GENERAL -> SHADER_READ_ONLY or GENERAL as the descriptor layout requires, `image_resource()` sets `GENERAL` for storage and `SHADER_READ_ONLY_OPTIMAL` for sampled).
- **Loop -> CS136:** tail reads BA0/B9E (sampled) and 8 storage; the tracker orders after the last loop dispatch. The tail rows differ from the loop rows (§3b): ordering exists only if the tail sampled views share a backing with loop outputs, which the tracker handles by image identity.
- **Early classifier (owner+0x122==1)** records between CS131 and the body in the existing step order; it shares no images with the body.
- Whole-pass: one frame primary (range 70 job recording), no splitting; segment rule of Brief B2 decision 3 applies unchanged.

## 8. Risks / things the first boot will answer (record them with one log-once line per item, collected)

1. Pass-range window: `resolve_transient_view(image, wrapper, PASS=70)` requires `first_pass..=last_pass` to contain 70 for each of the 15 new wrappers (loop rows `+0x61D0..+0x6240`, `+0x6228`; tail rows `+0x61F0..+0x6268`, `+0x6210`). A failure message names the wrapper.
2. `PlacedView::G4StorageMips` (whole-chain companion): `acquire` bails "needs a single image view"; if any loop/tail wrapper is this variant, the chain companion must be mapped to the base mip view (as storage_level does for Image) — extend `acquire`, do not skip the dispatch.
3. B9E/BA0 sampled mip range vs lowered `SampledImage` (not arrayed, non-ms, float): the format must be float-comp (`view_comp`), else named refusal.
4. Frame-row lane slot (§4c) and BA2 dword3 usage (§4b).
5. `PreparedCompute::prepare` is single-use: CS134 for cascades 2 and 3 is prepared twice; the pipeline cache (`TiledPipeline`) is shared, only descriptor/ring state differs.
6. F04 §1.3 stated dispatch `(W>>6, mipHeight>>8, 1)`: confirmed for the loop (`[16,16,1]` live). The spec's "selector bytes from B81/B82/B83" is incomplete: the order is `[B83, B82, B81, B81]` and B85 (CS136) is a separate post-loop dispatch.

## 9. Tests (for the implementer; orchestrator runs them)

- `selectors_are_83_82_81_81_and_skip_ff`: array order, `0xFF` skip keeps later `i`.
- `count_mode3_is_three_else_min4`: modes 0..=6.
- `loop_groups_follow_depth_extent`: `(1024,4096)->[16,16,1]`, non-power-of-two clamps (`W'=max(1,..)`).
- `tail_groups_ceil_eighth`: `(1024,4096)->[1,4,1]`, `(2048,8192)->[2,8,1]`, tiny extents -> `[1,1,1]`.
- `ba2_constant_matches_stock_layout`: `[i*W', (H'>>2)*(i+1)-1, flag^1, 0]` for i=0..3.
- `tail_gate_requires_owner_active_and_selector_not_ff` and `tail_independent_of_owner_order_byte`.
- Programmatic check that program -> descriptor USER offsets in §3 equal the lowered reflection (`selected-reflection.tsv`) for CS132/133/134/136, and that the semantic hash join (`linked_paths` generalised over ordinal) yields exactly the 7+1 / 8+2 slots with no extras.
- Receipt/ordering: second dispatch on the same image yields a tracker barrier; missing producer for a read storage image yields the path-named refusal.
