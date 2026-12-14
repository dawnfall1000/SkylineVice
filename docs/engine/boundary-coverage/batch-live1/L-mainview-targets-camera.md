# L — MainView rows 222..283: attachments, viewport/scissor, and camera-argument recovery

Static map of `MainViewRenderPhase_ExecuteJob` 0369E590 (ranges 79..82). Evidence: ELF disassembly
(`target/wk-spec-S5/mv_dis.txt`, VA = file offset − 0x4000), Hex-Rays/Zword pseudo-C of the callees
(`target/pseudoc/{00,01,06}/…`), `passlist_mainview_0369E590.tsv`, worktree `G:/sv-wt/integ` (branch `integ/live1`).
[R] = read from instructions or pseudo-C, [I] = inference. Row numbers are the S5 `seq` (= `native_mainview/passlist.rs`).
Companion to `K-mv15-context-block.md` (K); corrections to K and to `plan.rs` are in §0.

## 0. Findings that change the plan

1. **The color/depth bound at range-81 entry are not set by `ActivateViewportCameraConstants` (row 250).** K §2 says
   so; it is wrong. They are set by two inline `SelectRenderPhaseColorTargets`/`SelectRenderPhaseDepthTarget` pairs at
   036B6A0F/036B6A89 (after the Subsurface-scatter rows 235–239). Row 250 only guards camera matrices (§3).
   Targets at MV-15 entry (and at every MV-15 draw through row 264): **color0 = `[0BF1A3A0]`, depth = `[0D6663E0]`, depth flag = 1,
   viewport = (0,0,W,H,0,1) where W,H are the mip extent of the color view, scissor `ctx+0x12200` = (0,0,W,H) (gated).**
2. **Rows 235–239 are the Subsurface-scatter pass, not "context setup".** `sub_64AD440` (row 239) selects its own targets
   (color `[0BF1A3A0]`, depth `[0BF6DFC8]` writable) and draws with `g_SubsurfacescatterEffect` `[0BF1FD80]`. The attachments
   are re-selected at 036B6A0F afterwards (different depth).
3. **Rows 245–249 are a DistantObjects indexed-indirect draw** (effect `[0CD29000]`, selector `[0A912C94]` = DistantObjects
   selector #2 hash `0x2a45447c`, recipe table `0B9A4900`), drawn into the same color/depth as MV-15.
   Row 250's guard runs *between* 245 and 246 (VA 036B79FE is the cold stub; the call site executes at 036B75C2..036B75E1).
4. **Row 274 (`036BA8AD..036BA8F1`, repeat 2) is not in MV-16.** Both calls are cold stubs of earlier blocks:
   036BA8AD belongs to the range-78 DistantObjects block (rows 217–221, MV-13, resumes at 036B4B15); 036BA8F1 belongs to row 240 (MV-15,
   resumes at 036B6DCB). Neither runs at the VA position in MV-16.
5. **Rows 69/250/258/274 all pass the same two things** (§3): `camera = [fs:0]-0x20` (the active camera), and a fixed
   64-byte "identity placement record" built on the stack from ELF constants. Row 69 is different (§4): its argument is
   `phase+0x770`, saved in a stack slot by row 47. `plan.rs` says "written by deferred-op callback 00220E40" — that is wrong
   (§4).
6. After rows 240–249 the MV-15 block, the prelude (276–283) and the im records (252–260) never call `Select*Targets` again [R]
   (checked every call in 036B6BC6..036B9090 and 036BAC12..036BB601). The prelude and im draws therefore see the §2 attachments.

## 1. Context and TLS cell cheat sheet

`ctx = [fs:0]-0x28` (renderer command context; `BindRenderConfigurationToContext`, `Select*` take it in rdi).

| ctx offset | Meaning (source) |
|---|---|
| `+0x124D0..+0x12510` (74960) | 8 bound color view pointers (view record, backing at view+8). `SelectRenderPhaseColorTargets` 011EBD40 [R pseudo-C] |
| `+0x12220..` (74400) | per-slot color format byte (= view+0x13) |
| `+0x1251C` (75036) | bound color count |
| `+0x12510` (75024) / `+0x12518` (75032) | bound depth view pointer / depth flag byte (= the `cl` argument of `SelectRenderPhaseDepthTarget` 011EB9D0) |
| `+0x12574/+0x12578`, `+0x1257C/+0x12580`, `+0x125F8` | render width/height (ints), reciprocals (floats), derived from the first color view (else the depth view): `(backing.w >> mip)` with `max(1)` |
| `+0x121E8..` | viewport (x,y,w,h,minZ,maxZ). Written only when the Select call is made with the viewport flag (`cl`/`dl` = 1). `(0,0,W,H,0,1)` |
| `+0x12200` / `+0x12270` | scissor rect (4×i32) requested / applied; dirty bit `0x10000000` of `+0x123B0` |
| `+0x1222C` | one-shot byte set to 1 by every Select pair (036B6554, 036B6A90…), cleared after each draw (e.g. 036B6805, 036B9EDA) |
| `+0x123B0/+0x123B2` | state dirty qword/bytes (`+0x123B2 |= 0x40` after a Select pair; `0x20` after the `+0x12228` push) |
| `+0x1221C/+0x1221E/+0x12228` | packed fixed-function ids (color / depth-stencil / raster, [I], see K §1) |
| `+0x12124` | "context touched" byte, set to 1 by every Select pair |
| `+0x125D8`, `+0x121E0`, `+0x121D0` | current draw recipe, pass state, vertex layout; zeroed after each draw (036B4FAA, 036B90C9…) |

TLS (`fs:[0]-x`): `-0x20` active camera object C; `-0x28` ctx; `-0xF0` flags (bits 1|2 = post-camera/secondary mode: selects `BF0BFC0` vs `BF0BFB8`);
`-0x144` thread slot byte; `-0xA40` axis byte (= `C+0x6CC`, written by 011E6BB0 only). `-0xA3C` dword: set to 1 at 0369E5D6, restored from
`[rsp+0x10]` at 036B681D [R] (writer of `[rsp+0x10]` at that point not identified — open item 1).

Camera object C: `+0x00..0x3F` world/placement rows, `+0x100..`, `+0x240..0x27F`, `+0x340..0x37F` T copies, `+0x400` camera origin, `+0x470/+0x480`,
`+0x510..0x54F` placement×viewproj, `+0x5C0..0x5FF` viewproj 4×4, `+0x640..` clip planes, `+0x6C0/6C4/6C8` K masks, **`+0x715` "camera matrices valid"
byte** (§3), `+0x716` mode.

## 2. Row-by-row state, 222..283

Targets in this table are engine cells; native owner mapping is §5.

### Range 79/80 (MV-14), rows 222–233: compute and bookkeeping only — no target, viewport or scissor change

| Row | VA | Callee | State [R] |
|---|---|---|---|
| 222, 224 | 036B50F0, 036B5142 | `sub_91B310` (range 79 via `Switch(0x4F)`) | RT-scene compute (`BindSelectedRaySceneResources`, `DcbDispatchIndirect…`); 27 bookkeeping calls; no `Select*` |
| 223, 225 | 036B511C, 036B5164 | `sub_651D300` (range 80 via `Switch(0x50)`) | water storage `0BF69328/0BF692B0` access declarations; `FlushRenderPhaseFrameConstants` before each |
| 226 | 036B561E | `RecordScheduledItemComputeDispatch` | gated 036B5183: `[0CC56818]≠0 && [0CC568AC]==1` (deferred-lighting state ring `0CC56918`); compute |
| 227–231 | 036B580A..036B59DF | ring lock, `SetFrameProjectionVectorC0` (065597C0), `sub_120EC70`, `sub_6559F60`, `sub_2611960` | frame vectors/constants; reads camera only through TLS thread byte, no camera write |
| 232, 233 | 036B5D5C, 036B5DE1 | `sub_11FC9A0` (`DeclareConditionalPhaseSampledInputs`), `sub_6519E20` | access declarations only |
| 234 ×30 | 036B664D..036B67C6 | `sub_63D4AF0(ctx, i)`, `i = 0..0xC, 0x1D, 0xD..0x1C` | **Targets selected at 036B6533/036B654D:** `SelectRenderPhaseColorTargets(ctx, n, {[0BF1A3A0], [0BF1A418]}, viewport=1)` with `n = 2` if `[0BF1A418]≠0`, else 1 if `[0BF1A3A0]≠0`, else 0; `SelectRenderPhaseDepthTarget(ctx, [0BF6DFC8], 1, 1)`. `+0x1222C=1`, `+0x123B2|=0x40`, `+0x12124=1`. Each call issues indirect draws through `[0BF6DFB0]` (`EmitRetailDrawIndirectStateFlush_6B7D0`) with `BindRenderConfigurationToContext`. After the 30 calls `+0x1222C` is cleared (036B6805). Also `CbReleaseMem` at 036B663F if `[0E3F5374]==0xEBB4DF24`. Bookkeeping 0x86 on `[0BF6DFB0]` at 036B65A1 |

### Range 81 (MV-15)

| Row | VA | Callee | State [R] |
|---|---|---|---|
| (entry) | 036B6805..036B68C4 | bookkeeping 0x85 `[0BF1A3A8]` (companion, 036B687A); `Switch(0x51)` | no attachment change |
| 235 | 036B68E3 | `sub_64AB0F0(&0BF1FDB0)` | init of `Row180NestedSubsurfaceOwner`; compute |
| 236 | 036B6925 | `sub_64AB6C0(owner, [[0BF6DFC0]+8]+0x28, w/4, h/4)` | sizes from the backing of `[0BF6DFC0]`; compute |
| 237 | 036B698A | `sub_64ABF40(owner, [[0BF1A418]+8]+0x28, byte[0BF1FEE1])` | bookkeeping 0x83 `[0BF1A418]` (036B6963); compute |
| 238 | 036B6994 | `sub_64ACBD0(owner, byte[0BF1FEE1])` | compute |
| 239 | 036B69BB | `sub_64AD440(0, owner, [[0BF1A418]+8]+0x28, color=[0BF1A3A0], depth=[0BF6DFC8])` | **Subsurface-scatter draw.** Inside: `SelectRenderPhaseColorTargets(ctx, 1, &color, 1)` and `SelectRenderPhaseDepthTarget(ctx, depth, 1, **0**)` (depth flag 0 = writable), `+0x12124/+0x1222B…`; `BindRenderConfigurationToContext(effect[BF1FD80]…)`, raster preset 2, blend preset 1, depth id `[0BF6DF94]`, prim 4, `RendererDrawAuto(…,3,0)` per list entry and `EmitRetailDrawIndirectStateFlush_6B7D0`. Raster id (`+0x1221C..`/74268), blend (74280), depth-stencil (`+0x1221E`) saved on entry and restored on exit [R 064AD440.c:233-236, 520-554] |
| — | **036B69CF..036B6A89** | inline | **Range-81 entry attachments.** `SelectRenderPhaseColorTargets(ctx, 1, {[0BF1A3A0]}, 1)` at 036B6A0F/036B6A5A (null color → count 0 at 036B6A6B/036B6BA8); `SelectRenderPhaseDepthTarget(ctx, [0D6663E0], 1, **1**)` at 036B6A89/036B6BC6. `+0x1222C=1`, `+0x123B2|=0x40`, `+0x12124=1`. Cold variant 036BB64F only reselects `+0x1222A` (depth sample byte, view→backing+0x41) |
| — | 036B6C2A..036B6D54 | inline scissor | If `[0BF6DF00]==0 && [0BF6DF11]==1 && [0BF6DF10]==0xFF`: `rect = (0,0,W,H)` with W,H = `ctx+0x12574/78` (defaults `[0E7BBA84/88]`); if also `[0BF6DF1D]==1` the rect is inset by margins derived from floats `[0BF6DF14]` and `9C7C534/9C7B784/9C7BC04`. Store to `ctx+0x12200` and set dirty `0x10000000` when it differs from `ctx+0x12270` (036BAE2B). Otherwise the scissor is not touched (inherits) |
| 240 | 036B6DE6 | `sub_6557440` | gated: `BF0BFC0` (or `BF0BFB8` if `(fs:-0xF0 & 6)==0`) `≠1` and byte `[0A912C54]≠0` (036B6D68..036B6D9A); camera = `[fs:-0x20]`; guard `C+0x715==0 → ActivateViewportCameraConstants` (the second call of row 274, 036BA8F1) then `C+0x715=1`; CPU frame vectors (xmm3 = `9AB0440`); no target change |
| 241 | 036B6F52 | `sub_11F3950` | binds `RetailImOptionalContextImage` / shadow aux record into slot `[B9A4426..]`; no target |
| 242 ×16 | 036B6F6D..036B7180 | `sub_63C7780` | each: `Row180InternAltImBind`, **same camera guard as row 250 inline** (`if !C[0x715] Activate(C, identity); C[0x715]=1`), `BindRetailCpuStructuredBuffer`, transient constants; no target |
| 243 | 036B718C | `sub_11F3BF0` | shadow-composite helper (laser/cascade aux); no target |
| 244 | 036B7191 | `sub_63CE900` | returns `[BF0BFC0 or BF0BFB8] != 1`; `0` jumps to 036B7B3C and skips rows 245..251 |
| 245 | 036B756E | `BindRetailCpuStructuredBuffer(slot [B9A48DC])` | |
| (inline) | 036B7584..036B75AF | `BindRenderConfigurationToContext` | effect `[CD29000]` (+0xC68/+0xC70), recipe table `B9A4900`, selector `[A912C94]` |
| 250 | 036B75C2..036B75E1 (call at 036B7A49) | `ActivateViewportCameraConstants(C, identity)` | §3. Guard `C+0x715==0` |
| 246 ×2 | 036B765C, 036B7689 | `BindRetailCpuStructuredBuffer` (slots `[B9A48D2]`, `[B9A48D4]`) | `ReplaceLegacyTextureSlotRefAndRelease` at 036B7631 |
| — | 036B776D..036B7796 | inline | `+0x1222D = 4` (primitive byte) |
| 247–249 | 036B77E6, 036B77F7, 036B7871 | `WaterScalarRangeWriter`, `EmitRetailDrawIndexIndirectStateFlush_71980`, `EmitRetailInstancedIndexedDraw` | **DistantObjects draw** into color0 `[0BF1A3A0]` + depth `[0D6663E0]` (read-only) |
| — | 036B7933..036B793D | inline | `+0x12228 ← ax` push (ids from `[B9A48..]`) |
| 251 | 036B7A6E (cold stub 036B7A53) | `BindRetailCpuStructuredBuffer(slot [B9A48D6])` | |
| (gate) | 036B7B3C..036B7B66 | prelude gate | K §0 |
| 276–283 | 036BAC12..036BB601 | horizon-light prelude | **No `Select*`.** Draws into color0 `[0BF1A3A0]`, depth `[0D6663E0]` RO, viewport/scissor as above. Draw recipe `[0B4234D8]` (color fmt 0x0A, depth fmt 0x14); see K §2 |
| 252–260 | 036B7D29..036B8D8B | im records | **No `Select*`.** Same attachments. Per record: `+0x1222D`, `+0x121D0`, `+0x122B0`, `+0x124C8`, `RendererDrawIndexed`; camera writes in §3 (rows 258–260) |
| 261 | 036B9459 | `EmitRetailComputeDispatchStateFlush_AF2A0` | after cleanup `+0x121D0=0`, `+0x123C0` block zeroed (036B90C1..036B9125) and ids `+0x12228 ← [E769E06]`, `+0x1221E ← [E392A52]`, `+0x1221C ← [E7691C2]`; `+0x12228` restored from r15 at 036B94BB |
| 262–264 | 036B9598, 036B95A4, 036B95BE | `sub_926570`, `sub_816D650` ×2 (264 gated `[D1707DD]==1`) | no target change |

### Range 82 (MV-16), rows 265–275 (only to place the prelude's neighbours)

| Row | VA | Callee | State [R] |
|---|---|---|---|
| 265 | 036B95EC | `Switch(0x52)` + `FireVolumeListNonEmpty` | |
| 266 | 036B95FD | `draw_row181_sphere_record0` (2609760) | draws with the inherited MV-15 attachments |
| 267, 268 | 036B9689, 036B97EE | `sub_820E130`, weathering driver `633B760` | |
| 269 | 036B9D6E | `RendererDrawAuto` | **depth-only**: `FlushRenderPhaseFrameConstants`, `sub_120ACB0(ctx,0x22)`, `SelectRenderPhaseColorTargets(ctx, **0**, NULL, 1)`, `SelectRenderPhaseDepthTarget(ctx, [0BF6DDA8], 1, **0**)` (036B9A86/036B9AA1, variant 036B9B02/036B9B1D). From here until a later select, color count = 0 |
| 270, 271 | 036BA246, 036BA669 | compute dispatches | |
| 272, 273 | 036BA71C, 036BA75F | `sub_64AB0F0`, `sub_64AB6C0` | SSS owner re-init |
| 274 ×2 | 036BA8AD, 036BA8F1 | `ActivateViewportCameraConstants` | **not MV-16**, see §0.4 / §3 |
| 275 | 036BABDB | `DispatchShadowRevealTiles` | compute |
| 276–283 | 036BAC12.. | horizon prelude | **belongs to MV-15, between rows 251 and 252** (K §2) |

Timeline of bound attachments (per ctx `+0x124D0` / `+0x12510`):

| Interval | Color | Depth (flag byte) |
|---|---|---|
| rows ≤221 (range 78) | not covered here | |
| rows 222–233 | inherited from range 78, no change [R] | |
| row 234 ×30 | `[0BF1A3A0]`, `[0BF1A418]` if ≠0 | `[0BF6DFC8]` (1) |
| rows 235–238 | unchanged | unchanged |
| row 239 (inside) | `[0BF1A3A0]` ×1 | `[0BF6DFC8]` (0, writable) |
| **MV-15 entry (036B6A89) .. row 264, prelude 276–283, im 252–260** | **`[0BF1A3A0]` ×1** | **`[0D6663E0]` (1)** |
| row 269 .. | none | `[0BF6DDA8]` (0) |

## 3. Camera arguments: rows 250, 258, 274 (`ActivateViewportCameraConstants` 019678A0)

### 3.1 Signature [R]

`ActivateViewportCameraConstants(rdi = camera C, rsi = placement record R)`; callee body 019678A0..01968276. All four call sites pass
**`rdi = [fs:0]-0x20`** (the active camera) and **`rsi = &stack[0x160]`**, a record built right before the call:

| Site (row) | VA | rdi source | Record build | Guard |
|---|---|---|---|---|
| 250 | 036B7A49 | `r12 = [fs:0-0x20]` at 036B75CB | 036B79FE..036B7A40 | `cmp byte [r12+0x715],0; je` 036B75D2 |
| 258 | 036B8A5F | `r14 = [fs:0-0x20]` at 036B8788 | 036B8A14..036B8A56 | `cmp byte [r14+0x715],0; je` 036B878F |
| 274a | 036BA8AD | `r14 = [fs:0-0x20]` at 036B4B00 (range-78 block, MV-13) | 036BA873..036BA8A8 | `cmp byte [r14+0x715],0; je` 036B4B07 |
| 274b | 036BA8F1 | `rbx = [fs:0-0x20]` at 036B6DB7 (row 240) | 036BA8B7..036BA8EC | `cmp byte [rbx+0x715],0; je` 036B6DBE |
| (inline in `sub_63C7780`, row 242 ×16) | `63C7780` pseudo-C | `[fs:-0x20]` | same record | `if !C[0x715]` |

Record R (64 bytes, ELF constants; bytes checked with the file):
`R+0x00 = (f32 [09C7A2DC]=1.0, 0, 0, 0)`; `R+0x10 = (qword [09ABEEE0] = (0.0, 1.0), 0, 0)`; `R+0x20 = 16 B [09AB6460] = (0, 0, 1.0, 0)`; `R+0x30 = 0`.
That is the identity placement (rows e0..e2, zero packed translation/sector). After the call every site sets `C[0x715] = 1` (036B75E1,
036B879D, 036B4B15, 036B6DD3), so the call is a one-shot "re-install identity placement" when the flag is 0. The function itself ends with
`C[0x715] = 0` (`01968276`, `*(_BYTE*)(_RDI+1813)=0`), and the im records (`sub_11DE310`, 036B82E5 tail) also clear it, so rows 258/274 re-run it
exactly after an im record overwrote the matrix.

**Therefore the "arguments computed inside 0369E590" are constants: camera = active camera TLS `-0x20`, record = identity.** Nothing else is
needed from the stack.

### 3.2 What the function does [R 019678A0 asm, pseudo-C 01/019678A0.c]

CPU stores into C (identity record shown in brackets):
- `C+0x00/0x10/0x20` ← `R.row_i × s_i`, w lane 0, where `s = 1.0 + shuffle(R rows' w lanes)` (all 1 for identity → rows `(1,0,0,0) (0,1,0,0) (0,0,1,0)`).
- `C+0x30` ← `(t.xyz, 1.0)`, `t = cvtdq2ps(int16 high halves of R+0x30 via pshufb [DrawableSectorHalfwordShuffle]) * (32,32,0,0) + R+0x30 (as float)` → `(0,0,0,1)`.
- `C+0x510..0x54F` ← rows × `C+0x5C0..0x5FF` (FMA chain, translation row `M3 + t·(M0,M1,M2)`) → copy of `C+0x5C0..0x5FF` modulo −0/+0.
- `C+0x470` ← `R+0x30` raw; `C+0x480` ← `C+0x470`.
- `C+0x240` ← `C[0x00..0x1F]`; `C+0x260` ← `C[0x20..0x3F]`; `C+0x270` ← camera-relative translation `(rel.xyz, 1.0)`, `rel` = same transform applied to `R+0x30 − C[0x400..0x40F]` (float `vsubps`, int16 `vpsubw`), so for identity `rel = −origin`.
- `C+0x100..0x13F` ← `C[0x00..0x3F]`; `C+0x340` ← `C+0x240` (32 B); `C+0x360` ← `C+0x260` (16 B); `C+0x370` ← `C+0x270` (16 B).
- If `ThirdFinishWeakCell` (`[A3E9CC8]`) ≠ 0 calls a shim (null in stock).

Publication tail (only if `C == [fs:-0x20]`, always true at these sites): per-context generation compare
`RendererPerContextCameraState[ctx+0x12114 index]`, copies of `C+0x240..0x27F`/`C+0x340..0x37F` (T, 0x80 B) and the P rows into the command-context
ring (slot words `[E3D1D10]` and `AmbientLiveUploadSemantic`), with `RolloverRendererCommandContext` on a full segment. Then
`if (C+0x6C4 != 0 || C+0x6C0 != C+0x6C8) UpdateCameraConstantBinding(C)`. Finally `C[0x715] = 0`.

### 3.3 How the native camera owner performs it

Existing owner: `native_mainview/camera.rs` (`CameraSnapshot`, `transform_and_projection`, `k_block`, `CameraPublisher::publish_tp/publish_k`) and `job.rs`
`Run::{activate_camera, update_k, publish_k}`; `update_camera_constant_binding(&cells, camera)` already performs the K CPU stores.

Plan (replaces the log-once skip in `job.rs:633` for `ViewportCameraConstants`, and a new call for row 242's inline guard):

```
fn ensure_identity_camera(&mut self, ctx, seq) -> Result<()> {
    let camera = tls_read(env, TLS_ACTIVE_CAMERA);              // [fs:0]-0x20, same cell all sites read
    ensure!(camera != 0);
    let flag = (camera + 0x715) as *mut u8;
    if read(flag) == 0 {
        // 1. CPU stores of §3.2 with R = IDENTITY_RECORD (build from ELF constants 09C7A2DC / 09ABEEE0 / 09AB6460;
        //    read them from the image, do not hardcode). Port the SIMD sequence 019678A0..0196xxxx bit-exactly
        //    (use f32::mul_add for the vfmadd chain); unit-test against a camera fixture (+0x400 origin, +0x5C0 viewproj).
        // 2. publish: snapshot = CameraSnapshot::read(camera);
        //    if snapshot.bytes[0x716] == 1 { transform_and_projection(&snapshot) -> binds.camera.publish_tp(...) }
        //    (same condition as activate_camera; T = C+0x240..0x27F ++ C+0x340..0x37F)
        // 3. if C+0x6C4 != 0 || C+0x6C0 != C+0x6C8 { self.update_k(ctx, camera) }
        // 4. write(flag, 0)
    }
    write(flag, 1);                                             // all sites, always
}
```
- Do **not** call `activate_camera` wholesale: it re-writes `TLS_ACTIVE_CAMERA`/`TLS_AXIS` (011E6BB0 does, 019678A0 does not) and feeds
  `temporal.observe_activation` as a new activation (`requested: true`). Factor its publish part (`publish_tp` + `update_k`) into a helper without the TLS stores or the
  temporal observer; keep the observer for the real activations (rows 3, 32, 35, 69).
- Row 242 (×16, inside `sub_63C7780`), row 240 (274b) and row 274a need the same helper; the im loop (rows 254/256/258–260) needs it after each record. Row 258's
  guard is `C[0x715]==0` too, so after `sub_11DE310` (which clears the flag, 036B82E5) the call re-installs identity and republishes T.
- Row 259 `sub_3664810(ctx, C+0x340)` is the per-record T publish (0x80 B from `C+0x340`); row 260 `UpdateCameraConstantBinding(r14)` has **`r14 = [fs:-0x20]`**
  (loaded 036B8788/036B7EAB, still live at 036B82C3/036B8CD6; condition `C+0x6C4≠0 || C+0x6C0≠C+0x6C8`, then `C[0x715]=0` at 036B82E5). `T0Op::UpdateKUnresolved`
  can be implemented as `update_k(ctx, tls_read(TLS_ACTIVE_CAMERA))` with that condition.
- What the geometry sees: T becomes "identity orientation, translation = −camera origin (sector units ×32)", P unchanged (`C+0x5C0` viewproj feeds P's clip rows).
  Stock keeps that until the next camera activation or an im record, so the horizon/DistantObjects draws use it. If native skips the call, those draws use the
  previous (world-placed) T; the flag byte `C+0x715` tells which case is live — log it once.

## 4. Row 69 (`BindRenderPhaseDefaultState([rsp+0x380])`, 036A3DA1) and row 305

`036A3D99: mov rdi,[rsp+0x380]; 036A3DA1: call 011E6BB0`. The slot is written by the `sub_6456C60(&[rsp+0x380], [rsp+0xa0])` call of **row 47** (036A0FBA),
whose first statement is `*a1 = a2` [R 06/06456C60.c]. `[rsp+0xa0]` is the value stored at 0369E621: `rdi = rbx+0x770` = **the phase camera** (`phase+0x770`),
the same argument as row 3 (0369E61A). So row 69 = `BindRenderPhaseDefaultState(phase+0x770)`, i.e. native `run.default_state(ctx, run.phase + 0x770, 69)`.
- Rows 47/48 open a bracket (`[fs:-0xF0] & 6 != 0 && byte [0BF0C5F1] != 0`, 036A0E63/036A0F9D); row 47 itself also rebinds default state to the *post camera*
  `[0BED1C68] + 0x7A0 + 0x730 * byte[fs:-0x144]` (or `[0BED1C70]` in the non-secondary case) and publishes dims/scale (`PublishWorkerRenderDimensions`, `sub_2611960`, `sub_120EC70`);
  rows 69–71 close it. Row 69 is only valid when row 47 ran: gate row 69 with the row-47 condition (the only writer of `[rsp+0x380]` that dominates 036A3D99; the other writers
  036A5ABE/0369EB98 store the command context pointer, which must never reach row 69).
- `plan.rs:23-25` states the camera is "written by the deferred-op callback 00220E40 through the closure built at 0369EB5D". That closure (0369EB5D..0369EBCC)
  stores `ctx` and `[B9A48F8]` in `[rsp+0x380/0x388]` for `sub_21CC00`, a depth-pyramid deferred op; it is a different use of the same stack slot (rows 12–16) and is overwritten by row 47.
- Row 305 (036BDDDF, same code) pairs with row 178's opener (`sub_6456C60` at 036B0A88, `rsi = [rsp+0xa0]` = `phase+0x770`) [I]; the 036BED5C/036BEED4 stores of
  `[fs:-0x3F0]` into `[rsp+0x380]` belong to a different path (a `sub_21CAB0` deferred call) and must not be taken as its argument. Confirm in the next boot by logging `[rsp+0x380]` vs `phase+0x770`.

## 5. Native owners of the attachments (for MV-15 entry state)

| Engine cell | Role | Native owner |
|---|---|---|
| `[0BF1A3A0]` `RetailSceneColorAttachment` (RGBA16F full extent) and companion `[0BF1A3A8]` | color0 for rows 234, 239, MV-15 | `sv_frame::startup_scene_registry::SCENE_COLOR` → `PublishedSceneColor::{color(), companion()}`; created by `startup_output.rs:2028 skylinevice_create_startup_scene_color`; extent via `scene_extent(&fields)` (`startup_scene_registry.rs:625`) |
| `[0BF1A418]` `g_retailSceneFullResolutionR32UintPrimary` (+ writable `[0BF1A420]`) | second color of row 234; SSS inputs | `SCENE_TARGETS[10]` (`PublishedSceneTarget`, producer `CreateRetailSceneFullResolutionR32UintTarget`, `startup_output.rs:2136`) |
| `[0BF6DFC8]` `g_RetailPass46To55DepthRoot` (key `0x00550046`, flags 0xC8, depth + readable) | depth of rows 234, 239 | keyed target factory + view registry `sv-prim/src/startup_prim_keyedtarget.rs` (producer 041FDD03 → `0386A690`; r23d recorded the factory refusing "storage depth root not lowered"; check it is lowered before relying on it) |
| `[0BF6DFB0]` indirect-args/state buffer (rows 234, 239) | | `sched/startup_row180_mode2_buffers.rs` (`Row180Mode2BuffersCell0BF6DFB0`) |
| `[0D6663E0]` `g_retailSceneReconstructionDepth11Alias` | **depth of MV-15 (read-only, view options (1,1))** | texfamily view record over the scene reconstruction depth backing `SCENE_ATTACHMENTS[5]` (`[0BF1A428]`, producer 042385FF; r290 `adopt_texfamily_scene_depth`, `startup_output.rs:2857`). No native token is published at 04239036 (`startup_output.rs:3171`), so resolve through `sv_prim::startup_reader_chokes::resolve_attachment(image, view)` / `startup_prim_texfamily.rs::resolve_view_with_format` with the live record read from the cell. Existing reader of the cell: `post/native_lighting/decl.rs:79`, `startup_deferred_tiled_cpu.rs:270`, `weathering_inputs.rs:195` |
| `[0BF6DDA8]` | depth of row 269 | not mapped (outside the requested span) |
| viewport/scissor | | derive from the color view mip extent `(extent >> view.mip).max(1)`, `(0,0,W,H,0,1)`; scissor rule at 036B6C2A..036B6D1F |

There is no ctx-free MRT+depth helper (`docs/engine/world-draw-path/E10.md` §B). Recommended shape: a job-scoped `MainViewTargets { color: AttachmentBinding, depth: resolved view,
depth_read_only: bool, viewport: vk::Viewport, scissor: vk::Rect2D }` captured at the row-239/row-240 boundary from the cells `[0BF1A3A0]`, `[0D6663E0]` (read the live
records; check `ctx`-free), handed to `horizon_lights.rs` (P9/P10) and `im_records.rs` (R4) in place of their `MISSING_TARGETS` refusals, and to the new owners of rows 245–249.

## 6. Open items

1. `[fs:-0xA3C]` restore at 036B681D from `[rsp+0x10]`: writer not identified; native `ThreadRenderState` must reproduce the 0369E5D6 set-to-1 / 036B681D restore pair.
2. Depth flag byte (`ctx+0x12518`) meaning (1 = read-only depth, [I] from `Depth11Alias` options (1,1) and the draws in rows 245–260 that never write depth); confirm with the first MV-15 depth barrier/layout in a boot.
3. Scissor gate cells `[0BF6DF00/10/11/1D/14]` are not named; their values at MV-15 entry are not sampled (log them once).
4. Row 240 `sub_6557440` argument registers (rdi) are not recovered; it reads `[fs:-0x20]` and the frame vector constants, no target effect [R].
5. Row 305's exact argument (see §4) [I].
6. Whether `[0BF1A418]`/`[0BF6DFC8]` are non-null in live boots decides whether row 234 selects 2 colors (the `n` computation at 036B6519..036B6529).
