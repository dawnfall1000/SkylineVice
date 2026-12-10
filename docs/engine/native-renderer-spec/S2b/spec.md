# S2b — closure of S2 REVIEW entries + camera/viewport constant layout

Base: `docs/engine/native-renderer-spec/S2/{spec.md,entries.tsv}` (117 entries). This file does not replace it: it closes the 73 REVIEW rows (new columns `closure_family, closure_verdict, closure_decision, closure_evidence` in `entries.tsv`, same 117 rows) and fully specifies the camera constants. Marking: [R] read in pseudo-C / IDA / existing native code, line cited as `target/pseudoc/<AA>/<VA>.c:<line>`; [I] inference. Read-only work: nothing built, run or booted.

## 1. Closure of the 73 REVIEW entries

Method: per pseudo-C (a) `[fs:0]-0x28` renderer-context fetch, (b) AGC/DCB call, (c) context fields touched, mapped through `renderer-boundary/fields.tsv` classes (`engine` / `console-cmd` / `console-object` / `unknown`), (d) callee set (phase-job prologue, camera activation, technique bind, slot/const registry), (e) for gap labels, IDA `d:` through `qpool.sh`. 117/117 rows remain; 0 REVIEW rows remain unassigned.

| closure_verdict | rows | meaning / decision |
|---|---:|---|
| RENDERER-CONTEXT-BODY | 16 | Renderer fn over `engine`-class ctx fields only (e.g. `011E3040`, `01200C70`, `01201640`, `0646D340`, `081B4040/4100/41C0`, `081D2BF0/2C70`). Replaced with the call-boundary cut (S1: no context mirror). |
| PHASE-JOB-BODY | 15 | Calls `BeginRetailEffectRenderPassJob / BindRenderPhaseDefaultState / BindRetailRotatingFrameConstantRows / Switch...CommandRange / SelectRenderPhaseColorTargets / Begin...Visibility...`: job body replaced whole (S5/S6). Family -> PHASE. |
| CONSOLE-ENCODER | 11 | AGC/DCB calls (`0012B530`: 61 sites, first `.c:` see tsv), command-segment rollover (`00300000:138`, `011F7180` callers), or `console-cmd` fields `+0x12138/+0x12140/+0x12118`: dead once roots are replaced. |
| RENDERER-WRAPPER-SLOT | 8 | `RetailGfxContextWrapperVtable` / `RetailComputeContextWrapperVtable` slots `+0x260..+0x278` (`08541C10`, `08550C40/C90/CE0`, `08552A90/CE0/F10`, `08553170`): ctx = wrapper+8; target-view descriptor flag encoding (`EncodeTargetViewDescriptorFlags`, ctx `+74000`, `+0x12114`) and per-context registry generation. Console descriptor: replaced with the renderer; native target view identity is S1/TGT. |
| TECHNIQUE-BIND-CALLER | 7 | Call `ApplyEffectTechniqueBindingsToContext` / `UpdateModelGeometryContextState` (`002E8490`, `035BAF40`, `084E1C10`, `084E2CB0`, ...): technique/pass binding lowered by sv-effects at the draw; family -> PASS. |
| BIND-REGISTRY-CALLER | 3 | `ReplaceLegacyTextureSlotRefAndRelease`, `PublishTransientShaderConstantRecord`, `UploadAndBindTransientBufferViewDcb` (`011ED530`, `02601860`, `08C87730`...): S3 BindTables, native `retain_slot_token` / `publish_transient`. |
| CAMERA-ACTIVATION-CALLER | 1 | `064A88A0` calls `ActivateViewportCore@.c:166`, `ActivateCameraForRendererWorker@.c:394`. Body replaced; camera objects stay CPU data (section 2). |
| STOCK-CPU | 5 | `06560540/06560580/06577140/06583400/065C1D80`: no ctx fetch, no AGC; `06560540.c:7-12` allocates a 75024-byte object (vptr `0A1BDD18`, `+60008`, `+75012`, `+75016=255`); the two 8657/6691-line bodies only call allocator/memcpy. CPU object, runs stock [I: not the renderer context; size differs from the TLS context]. |
| NO-CODE | 7 | `062DB7A9 06339D89 0634FAA9 0635409B 063DFAF2 081B426A 0821818C`: IDA `d:` = "no function" (gap/padding). Drop; not entries. |

Family reassignment of the 73: STATE 37, PHASE 15, NONE 12 (5 stock CPU + 7 no-code), PASS 8, CAM 1. Rows that were `0 game-side sites, none enumerated` callers (e.g. `011E9820`, `012031A0`, `026A4070`, `06506980`) are phase-job bodies reached through registration records, so the closure for them is by body shape, not by direct caller.

[I] Residual gates (not blockers for the contract): roots of `0012B530` (single caller `08D39F90`) and of the 16 RENDERER-CONTEXT-BODY rows are replaced at their engine producers; if a producer is not replaced the row stays live, so each row's decision is conditional on all roots being replaced, as in S2.

## 2. Camera / viewport constants — native layout

### 2.1 Producers (title CPU, writes the camera object; keep running)
- `ActivateViewportCameraConstants 019678A0` (`.c:133..565`, ends by `UpdateCameraConstantBinding(_RDI,_RSI,..)` `.c:565`) and `ActivateRetailCameraConstants 01969FC0` (`.c:188..853`, tail `.c:853`) and `ActivateViewportCore 0196C4A0` (`.c:800` memcpy, `.c:899` call) fill the camera object `C` and the per-camera ambient record. [R]
- `019678A0`: `C+0x00..0x3F` = 4 vec4 from source camera `rsi+0x00/0x10/0x20/0x30` (rows scaled by `(row.w+1)`; row 3 = packed viewport words: `cvtdq2ps(sra16(word)) * (32,32,0,0) + v`, `.c:85` `CameraProjectionOriginScaleVector`); `C+0x240/0x260` = copy of `C+0x00..0x3F`; `C+0x510..0x540` product with `C+0x5C0..0x5F0`; `C+0x470 = rsi+0x30`. [R: `.c:63-133`, stores listed by offset]
- `01969FC0`: `C+0x40/50/60/70` and `C+0xC0..F0` (matrix rows), `C+0x280..0x2BF` 4x4 scalar matrix A, `C+0x2C0..0x2FF` rows B, `C+0x300..0x33F`, `C+0x380..0x3BF` A2, `C+0x3C0..0x3FF` B2, origin record `C+0x400` (16 B), `C+0x430..0x630` derived matrices, clip planes `C+0x640 + 16*i`, flags `C+0x6C0/0x6C4/0x6C8`. [R: offset census of all `[rdi+X]` stores in the four functions]

### 2.2 Publication to the shader (this is the native constant contract)
Three constant blocks reach shaders, all through the context semantic table `ctx+0x5540 + 8*(semantic>>2)` (pointer), length `ctx+0x7080 + 2*(semantic>>2)` and dirty bit `ctx+0x20 |= 0x1000 << (semantic&3)` (S3 BindTables; the table is the **title-visible class-3/0 record** published through `PublishTransientShaderConstantRecord 00090520`, S3 CN-A). Native: three `publish_transient` records per camera, no ctx mirror. Semantic ids are resolved at startup by FXDB key (ids depend on registration order: replay values `0469/0045/0049` are not constants).

| Block | FXDB key / class | Title cell | Size | Source | Shader reader (user-data dword) |
|---|---|---|---:|---|---|
| **T** transform | `0x1D970B17` / 0 | `E3D1D10` (cold id `0x0469`) | 0x80 | `C+0x240..0x27F` ++ `C+0x340..0x37F` (`startup_output.rs::camera_constant_blocks`; `019678A0` stores `+0x240/+0x260/+0x340/+0x360`) | A0 kind5 (`prim/startup_water_draws.rs:593` ShallowWaterSim side 6: `A0:1d970b17/k5`); terrain_virtual_texture pass 0 `A2 1d970b17` (`startup_terrain_pass.rs:11`); UI VS 0-3 (`ui/startup_bink_ui_frame.rs:44`); composition `a` (`post/startup_composition.rs:49`) |
| **P** projection/ambient camera | `0x07487391` / 3 | `E3D1D12` (`AmbientLiveUploadSemantic`, cold id `0x0045`) | 0x1E0 (30 vec4) | per-camera slot `unk_E3D0920 + 480*camIdx`, memcpy at `01969FC0.c:763`, `0196C4A0.c:800`, bound by pointer at `019678A0.c:361` (`ctx+0x5540+8*slot = pool entry`) | F7 (water `F7:07487391/k0`), F6 (terrain `F6 07487391`), Table F dword 15 stage 1 (weathering Classify, `sched/startup_weathering_compute.rs:293-297`, pending size must be 0x1E0), SRT+0x30 (ambient ClassifyClear, `post/startup_ambient_compute.rs:1574`), UI VS (matrix at +0x160), composition `b` |
| **K** clip-plane / reflected vectors | `0x0AFC9DFB` / 3 | `0E3D03E8` `CameraConstantSemanticId` (cold id `0x0049`) | `16 * CameraConstantReflectedVectorCount` (`AB1FA00`, retail initial 1; set from FXDB record `+0xC>>4`) | `UpdateCameraConstantBinding 0196D630` (below) | published with `0196D630.c:384`; zero mask binds the static 128-byte zero record `CameraTrailingConstantRecord E3D03A0` (`.c:97-104`) |

Block P layout (480 B; 0x00 is the stack record copied into the pool, `01969FC0.c:636-745`, matches `startup_output.rs:1862-1880` exactly):

| P offset | size | content |
|---|---:|---|
| 0x000 | 0x40 | `C+0x280..0x2BF` (A: 4x4 scalar matrix) |
| 0x040 | 0x40 | `C+0x2C0..0x2FF` (B: 4 vec4 rows) |
| 0x080 | 0x40 | `C+0x300..0x33F` |
| 0x0C0 | 0x10 | derived origin `{ -o.x - 32*px, -o.y - 32*py, -o.z - 0*px, 1.0 }` where `o=C+0x400` floats, `px,py` = int16 at `C+0x40C/0x40E` (`01969FC0.c:505-511`: `sra16`, `cvtdq2ps`, `fnmsub` with `CameraProjectionOriginScaleVector` (32,32,0,0), `insertps w=1`) |
| 0x0D0 | 0x10 | origin record `C+0x400` verbatim (16 B) |
| 0x0E0 | 0x80 | `C+0x380..0x3FF` (A2 at 0x0E0, B2 at 0x120) |
| 0x160 | 0x40 | **A·B**: `out[r][c] = sum_k A[r][k]*B[k][c]` (row 0 accumulation order 0,2,1,3; other rows 1,3,0,2: FMA order, `compose_camera_matrix`) — the projection used by UI VS (+0x160) |
| 0x1A0 | 0x40 | **A2·B2**, same rule |

The ambient record is only recopied when the compare of the 448 leading bytes against `RendererPerContextCameraGenerationState + 128*camIdx` differs (`01969FC0.c:517-540`, `.c:751-763`); native keeps the same change filter per lane (S3 bind change filter), uploads P once per generation.

Block K (`UpdateCameraConstantBinding`, [R] `0196D630.c`):
1. `mask = C.dword[434]` (`C+0x6C8`, enabled plane bits) ; if 0 -> bind `CameraTrailingConstantRecord` unless already bound (`.c:94-104`); dirty bit `0x1000 << (id&3)`.
2. else `need = mask & (C.dword[433] | ~C.dword[432])` (`C+0x6C4` dirty, `C+0x6C0` last published; `.c:168`); if 0 nothing published.
3. `M = A·B` with `A = C+0x40..0x7F` (4x4 scalars, broadcast per row, `+0x40/44/48/4C..`), `B = C+0x80/0x90/0xA0/0xB0` (rows); `Minv` = adjugate/determinant (`vrcpps` + Newton step; native: use IEEE reciprocal and require close-enough tolerance, tests compare with 1 ulp rcp error allowed [I]).
4. For each set bit `i < CameraConstantReflectedVectorCount` of `need`: `out[i] = p.x*Minv.c0 + p.y*Minv.c1 + p.z*Minv.c2 + p.w*Minv.c3` with `p = C+0x640+16*i` (loop `.c:348-379`); unset bits stay zero (memset of the 16*N scratch, `.c:240`).
5. `PublishTransientShaderConstantRecord(ctx, semantic, scratch, 16*N)` (`.c:384`), `ReplaceLegacyConstantSlotRefAndRelease` (`.c:386`), `C.dword[432] = mask; C.dword[433] = 0` (`.c:392`).

[I] Clip-plane role of block K is by arithmetic (plane transformed by the inverse composite); no shader read of K is in existing native code yet.

### 2.3 Viewport / target side and activation contract
- `0196C4A0` reads `C+0x6D8/0x6DC/0x710` (`.c` offsets in section 2.1 census) = camera fields read by the activation core (meaning unresolved [I]); `ActivateViewportForRender 0195B800/0196E600` and `SelectAndActivateIndexedCamera` choose which camera object; [fs:0]-0x20 identity compared in `019678A0` and `0196B950` (S2 shared ABI: keep title-visible).
- Native lane record per recording job: `{ camera: &CpuCamera (title object), idx: camIdx, T: slice, P: slice, K: Option<slice>, gen: u64 }` in `sv-frame::renderer_context`. Camera activation = publish T/P (and K when `C+0x6C8!=0`) to the lane's BindTables with change filter; there is no console camera mirror and no use of `-0x28`.
- Shader reads by reflection: sv-shader `reflect.rs` identifies a descriptor by `SlotKey { stage, table, slot, dword }` of the engine bind record (module doc, lines 1-25). The existing consumers above give dwords F6/F7/F15/A0/A2/SRT+0x30 for six pass families. The exhaustive per-technique list (every technique reading T/P/K) needs the reflection run over the mounted FXDB (`tools/census/r55_n1_pass_slots.py` has no hash column: `r55-n1-pass-slots.tsv` records only counts), so it is a **gate G-S2b-1** (offline, not implementable by reading): extend the census to emit `(effect,pass,stage,table,dword) -> semantic hash` and filter `1D970B17 / 07487391 / 0AFC9DFB`. The native layout above does not depend on it.

## 3. Tests (GPU-free) added by S2b
1. P layout golden: build P from a synthetic camera with `camera_constant_blocks` equivalent; byte compare of offsets 0x0C0 (origin derivation incl. negative packed words), 0x160, 0x1A0 against a straight Rust matmul with the listed FMA order.
2. T = `C[0x240..0x280] ++ C[0x340..0x380]`.
3. K: mask 0 -> static zero record, no new slice; mask bit i only -> only vector i non-zero; dirty clears after publish; `N=1` and `N=8`.
4. Change filter: identical P across two activations -> one upload; different -> new slice, previous retained until fence.
5. Two lanes, two cameras: independent records; no cross-lane read of `[fs:0]-0x20` identity.
