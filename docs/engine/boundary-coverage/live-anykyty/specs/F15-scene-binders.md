# F15-scene-binders: per-view scene binding publishers (static map, read-only)

Sources: Hex-Rays `target/pseudoc/<AA>/<VA>.c`, Zword CLI (`tools/zword/retail.py`; only named VAs resolve; the `mcp__zword__*` MCP tools were NOT available in this session, so no Zword artifact_ids were used; unnamed functions were read from Hex-Rays only), raw ELF (`_decomp/ps5-retail/eboot.elf`) relocation scan, wave-1 rows `docs/engine/boundary-coverage/live-anykyty/backwalk/live-backwalk.tsv` (L06..L10, L30, L39), `producers.tsv`, `live-edges.tsv`.

## 0. Decisive facts (apply to every function below)

1. **None of the 18 calls an AGC/console import.** The only unresolved calls are `sub_0(...)` (5..138 per body), every one guarded by the weak cells `ThirdFinishWeakCell` (A3E9CC0, data; name in `_decomp-text/ps5-retail/names.tsv:267674`) or `RetailFrameConstantsWeakCell` (e.g. `if (ThirdFinishWeakCell) sub_0(..)` at 009296F0, 0092E340 +0x?, 00931B10 x19). These are optional-module hooks (profiling/marker style) that vanish when the cell is null. Reading `if (cell) sub_0()` as "skipped when the cell is null" is the static claim; the cell's live value is open fact O1.
2. **Every body except pure arithmetic reads the per-thread console context** `ctx = *(u64*)(fs:0 - 0x28)` (`__readfsqword(0) - 40`) and writes slot tables at `ctx+0x40+8*(slot>>2)` (texture value), `ctx+0x20` (dirty mask `|= 1<<(slot&3)`), `ctx+0xE780+...` (legacy ref, via `ReplaceLegacyTextureSlotRefAndRelease` 0092E0D0, which reads `[rdi+8*rsi+E780]` before any test), `ctx+0x6200+2*idx` (u16 shadow, +25088), and the wrapper fields `ctx+0x12090 (74000)` / `ctx+0x12080` / `ctx+0x12192`. In world, the context is null (SPEC-BRIEF). Therefore **stock CPU execution is NOT safe for any of these bodies**; none can be "proved to never touch the context". Count of `fs:0-0x28` reads: 009296F0 5, 0092B890 5, 00931B10 19, 0092C0E0 9, 0092E340 2, 009318B0 1, 00926570 3, 00927560 3, 00928100 3, 009289C0 2, 009293E0 1, 0092A310 1, 00929050 2, 0093C190 26, 0093F120 10, 0093F9B0 15, 0164DB80 27, 02349940 7.
3. Consequence for the AGENTS.md "Let the game's code run" rule: this is case (b) (stock continuation dereferences the absent console context). The publication itself is a slot-table write, whose engine meaning is "texture/view V is bound to semantic slot S (u16 slot id from a global `word_C03xxxx`) for the current phase". The native owner must therefore **consume the same semantic bindings from the engine objects** (values these bodies read: view objects, `+40` texture, `+8` wrapper) and publish them to the native bind tables (`crates/sv-prim/src/bind_tables/{table,entries}.rs`), not skip them. Slot-ids are `word_C0369xx..C036Axx` (u16 = slot<<2|lane).
4. The bodies are pure CPU readers of engine objects plus slot-table writers: GPU work = none. They are "bind publishers"; the draws/dispatches come later from the consumer pass (MainView MV-xx, row 22, cascade, water).

## 1. Dispatch (vtables, stubs)

Direct-call callers do not exist for the stubs; all are referenced only by R_X86_64_RELATIVE relocations (rela table at ELF file 0xABE54F0 = VA 0xE7C54F0, type 8, addend = function). Slot VA -> function (extracted from the raw rela table, verified by qword scan):

| slot VA (data seg 0x9ED...) | function | stub body |
|---|---|---|
| 09ED2AE8 | 00931AF0 | thunk -> 00931B10 (stub B) |
| 09ED2B00 | 00931AD0 | thunk -> 00931B10 (stub A) |
| 09ED2AF0 / 09ED2AF8 | 0648E8A0 / 0648E8D0 | MainView phase callbacks (MV publish, live caller of 00931B10 via thunks; wave-1 L08) |
| 09ED2B38 | 009296D0 | `sub_9296F0(10); return 1` (view type 10, edi=10) |
| 09ED2B40 | 009296B0 | `sub_9296F0(18); return 1` (view type 18) |
| 09ED2C38, 09ED2C48 | 0092B880 (twice) | `sub_92B890(); return 1` |
| 09ED2C80 | 0092C0D0 | thunk -> 0092C0E0 |
| 09ED2C88 | 0092C0B0 | thunk -> 0092C0E0 |

All slots sit in one contiguous run 09ED2AE0..09ED2C98 (8-byte stride) of the render-phase/job class vtable (neighbours: 0092A440 @2B08, 0092AC80 @2B58, 0091E010 @2B60, 0092CA20 @2B78, 0092A280 @2B80, 02349700 @2B90, 023FD7A0..830 @2BB8-2BD0, 02077E60/E40 @2BF8/2C00, 06491310 @2C28, 009347A0 @2C30, 0092B210 @2C50, 01888Dxx @2C58-2C68, 009389A0/0093F100/00934070/0093C170/009345D0/00933190 @2C90..2CC0). The run is a *slot sequence of the phase-object vtable shared by several classes* (0092B880 twice suggests two sibling classes, both ending at the same engine routine). The vtable BASE (offset of slot 0 / typeinfo) is not recovered statically: the rela table contains no symbol; adjacent preceding addends (09ED2AD8 etc. = 9C6xxxx) are string/rodata addresses, so the class starts at or before 09ED2AE0. 

Dispatch call site: not found statically (indirect `call [rax+disp]`). The disp = slot offset from the vtable base; if base = 09ED2AE0, disp = 0x08 (931AF0), 0x20 (931AD0), 0x58 (9296D0), 0x60 (9296B0), 0x158 (92B880), 0x1A0 (92C0D0), 0x1A8 (92C0B0). This base is an INFERENCE. Open fact O2 below.

The stubs' wave-1 live data: 009296D0 live (live-edges 009296D0->009296F0, 1 sample); 00931AD0/00931AF0 live (2 samples each, edges ->00931B10); 009296B0 not observed live; 0092B880/0092C0B0/0092C0D0 not observed live ("uncovered executing; no hit"; `target/rdecomp/live/targets.tsv:80,90`).

## 2. Per-function spec

Legend: IN = engine inputs; OUT = ctx slot writes; CONS = consumers; COV = SkylineVice coverage; DEC = decision.
Common DEC wording "native publication" = native owner publishes the same semantic bindings into `sv-prim` bind tables at the cut VA below; stock body is entry-cut because its first context deref (`mov rax,[fs:0]; mov rax,[rax-0x28]`) would fault.

### 2.1 009296F0 PublishPerViewSceneBindings (proposed name; sub_9296F0)
- Producer / site: dispatched from stubs 009296D0 (edi=10) and 009296B0 (edi=18) through vtable slots 09ED2B38/B40. Not in an MV list; phase-callback tier. Gate: `v4==18` selects the "wrapper-init" branch; `ThirdFinishWeakCell`, `qword_A3E9C98` select optional sub_0 hooks; `dword_BE44D6C` clamp and `BDCADD0+40*i+37 == 1` choose the sampled-record branch (BE457D8/BE45760/BE45770) vs `sub_92A2D0` default; `word_B3F3DD0` optional extra slot. Live: 009296D0 fired live; view 18 branch not seen.
- IN: `ctx` (fs:0-0x28), `ctx+0x12090` wrapper index, `g_RetailContextInterfaceWrappers[]`, `RetailAllocateFromCurrentThreadAllocator16` (16B wrapper objects with `RetailGfxContextWrapperVtable`/`RetailComputeContextWrapperVtable` chosen by `ctx+0x12192` mode 1/2 vs 0; mode 3 uses `int 41h` garbage = decompiler junk, treat as unreachable; installs `sub_853D700` at `ctx+0x12080` and saves old value in `qword_E3CF3E0[idx]`); globals `D796DB0`, `BF13AD4`, `InitialAuxiliaryClearOne`, `A91D310` (frame vector scalar -> `PublishFrameVectorAtDC`), `D6FF2F0` (ring of 3 scene views, 40-byte records, index from `RetailApplicationFrameSerial` or root serial pointer by `[fs:0-0xF0]&6`), `D6FF308`, `BF6DD40`, `D6FF2E8`, `TemporalReconstructionInputReference28` (D6FABE0), `RetailDefault{BlackOpaque3d,White3d,AllOnesScalar2d,BlackOpaque2d,TransparentBlack2d}Slot`, `RetailImOptionalContextImage`, slot-ids `C036ABA/ABC/ABE/AC0/AC2/AAC/C0369D8`.
- Work: calls (static, all in this body): PublishFrameVectorAtDC, 0091D500 (constant-slot publications, reads g_ambientCameraConstantPool C032C40), UpdateFramePoolFromViewAndTemporalState (01649DC0), 0164DB80, 009318B0, 00929050, 0092A310 x6, PublishSelectedSceneTextureBanks, 00929C60 (BindRetailSampledRecordBySemantic), 00926570? no (called by 0369E590 MV-15), BindRetailCascadeSceneTextures, 0092E990, UpdateFrameRowsAndBindTopDownInputs (-> 0093C190), BindOptionalRotatingSceneView, 009293E0, 0092E5C0, 0092E220, 00927560, PublishPendingGeometryRowsAndCallbacks, 009289C0(0), BindExtendedSceneRdpGraphicsInputs (01652EC0)(0), BindWaterHistoryGridAndViewInputs, BindTemporalSceneAndHistoryInputs, BindWaterSurfaceTextureAndState, BindSharedSceneViewFour/Five, PublishSceneRecordOrDefaultTexture, 00928100(0), BindColorPickerTableGraphics. No GPU command; one wrapper alloc.
- OUT: slot writes into both context domains; the 16B wrapper (kept only when view type 18) is console-context related and is the only allocation.
- CONS: later MainView passes (MV-xx lighting/weathering/post) and row 22 water via sv-prim bind tables; ring index rule (D6FF2F0+24 flags) drives which history view each frame.
- COV: no installer hit; `producers.tsv:4` lists partial: `water_row.rs:200` comment (00928100 publishes), `water.rs:194`, `water_frame_array.rs`, `mesh_top_down.rs`, `skylinevice_txd_view_edge`; r54wide unassigned at 0092A46C.
- DEC: native publication at body entry (cut at 009296F0, return value irrelevant: stub returns 1). Native owner: `crates/skylinevice-arena-host/src/sched/native_mainview/` (new `scene_bindings.rs` beside `job.rs`, `passlist.rs`), invoking the already-existing sub-publishers (`water_frame_array.rs`, `water_row_*.rs`, `cascade_lists.rs`, `weathering_inputs.rs`, `top_down_frame.rs`) in this body's order. The view-18 wrapper allocation is not needed by Vulkan: refuse it (reason (b): it writes the console wrapper vtables and `ctx+0x12080`). Keep the stub return `1`.
- Open: O1, O2, O3 (ring index per frame), O4 (view 18 reach).

### 2.2 0092B890 BindSceneViewResourcesBlock (stub 0092B880, vtable slots 09ED2C38/C48)
- Gate: none other than `ThirdFinishWeakCell` hooks (3x). Not observed live.
- IN/Work (wave-1 L07): BindSharedSceneViewTriplet (00928100), trig-constant slot, 009293E0, 0164DB80 (RDP shared resources), 00929C60 sampled record (live-edges 4066: 0092B8F9->00929C60), BindOptionalRotatingSceneView, BindRetailFrameTexturePairAndRecord (00927560), temporal inputs, cascade textures, PublishPendingGeometryRowsAndCallbacks; also calls UpdateTemporalViewFrameConstants (02557720; reads `D65C1D0+7C0+730*lane`, per-TLS-lane dirty stores through ctx).
- DEC: native publication, same owner as 2.1 (sibling class, same binder set minus default-textures). COV none. Open: O2 (what dispatches slot C38/C48), O5 (is this ever called in the retail flow: 0 samples).

### 2.3 00931B10 PublishRenderPhaseSceneResources (thunks 00931AD0/00931AF0; slots 09ED2B00/09ED2AE8)
- Producer/site: MainView phase callbacks 0648E8A0/0648E8D0 (adjacent slots 2AF0/2AF8) call the thunks (edges live 2 samples each); 0648E8A0 also named PublishMainViewPhaseAndTiledInputs. Pass-list: MV prelude before MV-07 lighting (comment `weathering_inputs.rs:221` "00931B10 publishes these before MainView"; `meshlet_slots.rs:28` "MainView callbacks 0648E8A0/D0 -> 00931B10", discriminator at `phase+8`).
- IN: phase object discriminator `+8` selects BC851C9B texture set; shadow backing via slot `C0369F4`; depth-pyramid parameters (`BindDepthPyramidMipAndParameters` 009331C0, called live 2x at 00931C71); `ThirdFinishWeakCell`.
- Calls: 0092E340 (call 00931D98), 009318B0 (00931FA4), 0092F9B0 (00931CDF), UpdateFrameRowsAndBindTopDownInputs->0093C190, 0093F9B0, 0164DB80, 02557720, ReplaceLegacyTextureSlotRefAndRelease (live 8 @009323E7).
- OUT/CONS: scene textures for MV lighting/weathering (`startup_row180_c06c09.rs` readers), shadows (`docs/engine/native-firstframe-lightpost-contracts/shadows.md`).
- COV: `producers.tsv:15` extend; `meshlet_slots.rs:28,47`; `weathering_inputs.rs:221`; r54wide 2077/2137/2147 UNCOVERED unassigned. 
- DEC: native publication, entry cut at 00931B10 (both thunks forward unconditionally). Native owner: native_mainview `passlist.rs` prelude plus `meshlet_slots.rs`, `weathering_inputs.rs`, `mesh_top_down.rs`. Open: O6 (phase +8 values).

### 2.4 0092C0E0 PublishFrameSceneBindingBundle (thunks 0092C0B0/0092C0D0; slots 09ED2C88/09ED2C80)
- Per-frame bundle: temporal scene/history inputs, C07 four-mip lane roots, RDP three-texture views, extended RDP inputs, constant slot D51B9A2, cascade textures, frame vectors, rotating scene view, shared scene views 3-5, ripple inputs; calls 0092E5C0 (@0092C3B0), 0092BDF0 (@0092C66D, live edge count 5). 14 sub_0 (hooks), 9 ctx reads. Live: `live-edges 2028` shows 0092C0E0->0092BDF0 live 5x (the body ran live under name unlabeled). The thunks: not sampled; the body is entered somewhere else or the thunks were inlined samples. 
- DEC: native publication, same owner as 2.1; ripple input subset already in `post/native_lighting/legacy_raster.rs` (ripple recorder; not re-read here). Open: O7 (who called live: sample the return address at 0092C0E0).

### 2.5 Leaf binders (called from the three roots above; each is a pure "texture view -> slot" write)
Common structure (verified 0092E340, 009296F0): `v = view?view->+40:0; if (slot!=0 && ctx.table[slot>>2]!=v){ctx.table=v; ctx.dirty|=1<<(slot&3); ReplaceLegacyTextureSlotRefAndRelease(ctx,slot>>2,0); ctx.u16[idx]=0}`; second domain (companion) via `fs:0-0x3F0` (0x1008-th byte: `[fs:0-1008]`) for 0092E340.
| VA | role | gate | native publication |
|---|---|---|---|
| 0092E340 | RetailDefaultOneScalar2dSlot (+40) -> slots C0369F0 and C0369F2, both domains; `RetailFrameConstantsWeakCell` second branch via fs-0x3F0 | called from 00931B10 @00931D98 | native; bind "default one scalar 2d" to both slots (`sv-prim bind_tables/entries.rs` default cells; test `tools/title-startup/tests/prim/test_ps5_default_cells.py`) |
| 009318B0 | `FixedColorTargetBankD51B960[+8]` texture(+40) -> slot C036AB8, both domains, with rollover | callers 00931B10(@00931FA4), 009296F0, 023FD850, 0648FEE0, 06491C80 | native; bind fixed color target bank |
| 00926570 | half-res depth/temporal view (arg0 main else toolkit target) -> context slots, exposure ring semantics (via 0091E330: `BF03728+38h` roots by `BF03ABC`, sems 0C036B20/B22), CPU structured buffer sized `dword_D170918*12` | MV-15 lighting call from 0369E590 (`live-edges 5139`: 00926627 -> 0) | native; the CPU structured buffer stays CPU (engine memory), only slot publication native. Open O8 |
| 00927560 | BF1A428/BF1A5E8 nullable views -> C0/D4 slots, raw D6FABF8 -> D6, mirrors C0 to companion; calls ->0 at 00927659 | from 009296F0 (@009298E7), 0092B890, 0092A440/0092A480, 02349xxx | native |
| 00928100 | shared scene view triplet (both domains) | 009296F0@00929B83 (live), 0092B890, 0092A480, 0092B210 | native; `water_row.rs:200` comment already assumes this publisher |
| 009289C0 | deferred tiled scene bindings; ReplaceLegacy... live (00928CF7) | 009296F0@00929911, 0092A280, 0092CA20 | native; `water_rdp.rs`, `water_scene_rows.rs` |
| 009293E0 | indexed scene array view -> slot by index | 009296F0@0092980B (live), 0092B210@0092B239 (live), 0092A440 | native; `water_frame_array.rs` |
| 0092A310 | texture slot id from auxiliary handle -> slot, texture+28h both domains | 009341E0 live, 0092A280 live, 009296F0 x6, 02349720, 02077E80 | native |
| 00929050 | frame array texture 12A7C75B -> slot (2 domains) | 009296F0 (2), 0369E590 (MV-08 lighting, @036A0966,036A0A5D), 0091E010, 0092AC80 | native; `water_frame_array.rs` |
All: stock CPU is unsafe (ctx deref). Entry cut at each VA is not needed when the parent root is cut (they are only reached through roots 2.1-2.4 and MV job 0369E590, which is already native: `native_mainview/job.rs`). Exception: 0369E590 MV-08/MV-15 sites (00929050 @036A0966/0A5D, 00926570) are called from the native job's stock continuation; confirm that `job.rs` already replaces these calls (not verified here: read only `job.rs:117` mention of 0164DB80 @0644F8D1/023499xx).

### 2.6 Heavy binders into row records (0093C190, 0093F120, 0093F9B0, 0164DB80, 02349940)
- 0093C190 BindTopDownCascadeAndWeatheringInputs (2403 lines, 138 hooks, 26 ctx reads): reached by tail jump from 00939FE0 UpdateFrameRowsAndBindTopDownInputs, which 00931B10 and 009296F0 call. Writes cascade top-down shadow images and weathering inputs into phase/row records; calls ReleaseAndSetSlotRecordGroupAcbBound 00930790 @0093C3D7 (live 14). run5: 0 console sites. COV: `mesh_top_down.rs:1,25` ("0093C190 chooses both images for a frame ... 0093C190..1CF, then 0093CE0D..35"), `top_down_frame.rs:1` ("00939FE0 -> 0093C190. Only the two texture publications leave..."), `startup_row180_c06c09.rs:83`. DEC: native; the existing `top_down_frame.rs` publication already covers the two textures; remaining: weathering input slots -> `weathering_inputs.rs`.
- 0093F120 BindTessellationCaptureResources: meshlet tessellation capture/atomic table (`RetailMeshletTessellationUint1Binding@0BDB04B8`); `BDB0570` gates four optional bindings; sentinel 0x5B when called from 02349940@0234A114; from 02080EC0 (02081 5C8/1AEE). COV `meshlet_slots.rs:47` ("0093F135 and 00931B10 publish the same two scene resources"), `water_row_tail.rs:1`; r54wide UNCOVERED 0093F109. DEC: native at `meshlet_slots.rs`; gate `BDB0570` (read value O9).
- 0093F9B0 BindFrameResourcesIncludingStandardRdpTextures (1621 lines): frame textures + RDP shared textures into row records; callers 02080EC0, 02077E80, 02349940, 00931B10. COV: `water_row_frame.rs:1` ("0093F9B0, frame row and sampled views at 02349ED7"). DEC native, extend.
- 0164DB80 BindRetailStandardRdpSharedResources (3109 lines, ~29 callers, 109 hooks): class-0 RDP shared resources (1D `136D4AF8`, `C6F8AAEE` textures) into phase rows. Callers 011E5B70 RenderPhaseType22_ExecuteJobAlt, 02349940, 00931B10, 02080EC0, 0644F760 RenderCascadeShadowPrepass, 009296F0. COV: `cascade_lists.rs:65-68` ("MV-07 0164DB80 published"), `job.rs:117` ("Shared 0164DB80 publication at 023499xx and 0644F8D1"), `water_rdp.rs:1,28` (repeated at 02349E2F..02349EC6), `startup_row180_c06c09.rs:89-90` (listed `open`). DEC native; it is the single shared producer -> one native function `publish_standard_rdp_shared(row, class)` used by all callers.
- 02349940 PrepareRow22FrameAndWaterResources (565 lines): row 22 job body; calls 01649DC0 (@0234997F), 02557720 (@02349FC5/0234A02B), 0164DB80 twice, 0093F9B0 @02349ED7, 0093F120 @0234A114, 00930C20 BindSharedSceneViewThree @0234A11E (live 21, calls ReleaseAndSetSlotRecordGroupAcbBound). Not a vtable stub; in `producers.tsv` classed `extend:3 stock-cpu:2`: the stock-cpu portion is the arithmetic (01649DC0 frame pool, 02557720 dirty stores through ctx lane object `D65C1D0+7C0+730*lane`). COV: `water_row_frame.rs`, `water_row_tail.rs`, `water_rdp.rs`, `water_scene_rows.rs`, `water_row_textures.rs`, `water_row_resources.rs` (all native_mainview). DEC: native, row 22 job entry already owned; 01649DC0 arithmetic (reads C032C40 @0164A082, no ctx writes after view/state read) is the only candidate for stock CPU, but it is reached through the cut parent, so keep stock CPU only if the native job still calls it explicitly (open O10).

## 3. Stock CPU vs native, summary

| VA | stock CPU safe? | reason | decision |
|---|---|---|---|
| 009296F0, 0092B890, 00931B10, 0092C0E0 | no | first ctx deref; wrapper alloc; 14-22 hook calls | native publication, entry cut at each VA (thunks/stubs forward to them, keep return 1) |
| 0092E340, 009318B0, 00926570, 00927560, 00928100, 009289C0, 009293E0, 0092A310, 00929050 | no | slot writes `[ctx+...]` via fs:0-0x28; 0092E0D0 reads `[ctx+8*slot+E780]` before any test | native publication (reached only via roots above) |
| 0093C190, 0093F120, 0093F9B0, 0164DB80 | no | row-record binders also write ctx slot tables; 0093C190 calls 00930790 | native, existing partial owners; consolidate |
| 02349940 | partially | job body; arithmetic helpers (01649DC0) are stock-safe | native job, stock arithmetic only where it does not touch ctx |
None passes the "never touches the context" test.

## 4. GPU work
None in this family. Dimensions and indirect args: not applicable. Ordering: these run on the render-job thread before the consumer pass records (MV callbacks 0648E8A0/D0 precede MV-07+; 0369E590 MV-08/MV-15 call 00929050/00926570 inline).

## 5. Open facts (runtime reads)
- O1: value of `ThirdFinishWeakCell` (A3E9CC0) and `RetailFrameConstantsWeakCell` and `qword_A3E9C98`: svtrace `weakcells main:009296F0 a=[0A3E9CC0] b=[0A3E9C98]`; if nonzero, the `sub_0` hooks run and need identification.
- O2: vtable base and dispatch site: probe at the first instruction of 009296D0 `main:009296D0 ret=[rsp] rdi=rdi` and read the call site; and 0092B880/0092C0B0/0092C0D0 `ret=[rsp]` (same). Confirms slot offsets 0x58/0x60/0x158/0x1A0/0x1A8 (inferred base 09ED2AE0).
- O3: `D6FF2F0` ring: `main:009296F0 ring=[D6FF2F0] flags=[D6FF2F0+24] serial=[RetailApplicationFrameSerial]` to check the frame-modulo index at the 92E5C0 call.
- O4: does the view-18 stub (009296B0) ever execute? probe `main:009296B0`.
- O5: does 0092B880 execute in retail (no live hit)? probe `main:0092B890`.
- O6: phase discriminator `[phase+8]` at 00931B10 entry (`rdi+8`): probe `main:00931B10 rdi=rdi disc=[rdi+8]`.
- O7: caller of 0092C0E0 (live edges show its callee 0092BDF0 firing): probe `main:0092C0E0 ret=[rsp]`.
- O8: `dword_D170918` and exposure ring `BF03ABC` values at 00926570.
- O9: `[BDB0570]` at 0093F120 entry.
- O10: whether native job still reaches 01649DC0/02557720 (check `job.rs`).
- Unverified in this pass: (i) Zword MCP not available, so no Zword artifact; ELF byte check of decisive instructions via `site` was not run for these VAs (only names resolved); (ii) native owners' contents (`native_mainview/*.rs`) were located via grep but not read line by line; line numbers cited are grep hits from the first lines of the files; (iii) vtable class identity.
