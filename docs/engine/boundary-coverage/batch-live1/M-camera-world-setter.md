# M — `sub_11DE310` (camera world-matrix setter): contract and native port

Static map, read-only. Sources: Hex-Rays `target/pseudoc/01/011DE310.c`, `01/0196D630.c` (UpdateCameraConstantBinding), `01/019678A0.c` (ActivateViewportCameraConstants, the setter's twin), `03/03664810.c` (`sub_3664810`), caller disassembly `target/wk-spec-S5/mv_dis.txt` (036B8519..036B8564), shader disassembly (`disasm.exe` on `target/shader-cache/r380/in/e980000-0-{30,7}-*.sga`), native sources in `G:/sv-wt/integ/crates/skylinevice-arena-host/src/{sched/native_mainview/{camera,job}.rs, sched/native_renderer_context.rs, startup_output.rs}`.
[R] = read from code, [I] = inference. Companion to `K-mv15-context-block.md` section 3 (R4b, R5).

## 1. Signature

`sub_11DE310(C = rdi: camera object, M = rsi: 4x4 float matrix (64 B, rows 0..3), rdx/rcx unused except for the shim)`. Return value is the stack-guard word; no caller uses it.
MV-15 shapes 1/2/3 (036B8670, 036B8564, 036B874C) pass `M = rsp+0x380` and `C = [fs:0]-0x20` (TLS active camera). [R]
Rows 0..2 of `M` = `basis_i * extent_i` (w lanes ignored). Row 3 = box centre (record +0x30; w ignored). [R: 036B8519..036B8539]
Same shape as `ActivateViewportCameraConstants(C, M)` 019678A0 (first half identical, see section 5).

## 2. CPU stores to the camera object (all unconditional, in this order) [R]

Let `r0..r3` = rows of `M`, `o = C+0x400` (16 B: float x,y,z + i16 cellX at +12, i16 cellY at +14), `S = dword_9C7E004` (cell size; [I] 32.0, it is paired with scale vector `CameraProjectionOriginScaleVector` = (32,32,0,0)).

| C offset | bytes | value |
|---|---|---|
| `+0x00,+0x10,+0x20` | 3 x 16 | `r0,r1,r2` with **w forced to 0** (`vblendps xmm9=0, imm 7`) |
| `+0x30` | 16 | `r3` with **w forced to 1.0** (`vinsertps`, `InitialAuxiliaryClearOne`) = `P = (x,y,z,1)` |
| `+0x510,+0x520,+0x530,+0x540` | 4 x 16 | clip-space world: `row_i' = r_i.x*V0 + r_i.y*V1 + r_i.z*V2` (i<3), `row3' = r3.x*V0 + r3.y*V1 + r3.z*V2 + V3`, with `V0..V3 = C+0x5C0,0x5D0,0x5E0,0x5F0` (row vector times matrix; `r.w` inputs unused). Association order is the stock fma chain (see 6.1 step 3). |
| `+0x470` | 16 | `(fx, fy, z, bits(cx \| cy<<16))` where `t = P*(1/S)` truncated toward zero (`vroundps 3`), `cx,cy` = `int16(trunc(P.x/S))`, `int16(trunc(P.y/S))` (via `cvttps2dq`+`packssdw`, saturating), `fx = P.x - S*trunc(P.x/S)`, `fy = P.y - S*trunc(P.y/S)`, `z` and the w lane come from the **raw** `r3` (`vblendps xmm4,xmm1,3`; lane 3 then replaced by the packed cells). I.e. sector cell + in-cell offset of the world position. |
| `+0x480` | 16 | copy of the `+0x470` value |
| `+0x240..+0x26F` | 0x30 | copy of `C+0x00..0x2F` (= `r0,r1,r2`, w = 0) |
| `+0x270` | 16 | camera-origin-relative translation `Trel = (fx - ox + 32*dcx, fy - oy + 32*dcy, z - oz, 1.0)` where `dcx = cx - o.cellX`, `dcy = cy - o.cellY` (int16 sub, sign-extended, scaled by the (32,32,0,0) vector), w = 1.0. [I on the exact lane mapping of the PSHUFB `CameraProjectionOriginHalfwordShuffle`; it mirrors `camera_constant_blocks` P+0xC0 which is `-32*cell - o`] |
| `+0x100..+0x13F` | 0x40 | copy of `C+0x00..0x3F` (absolute world, row3 = (x,y,z,1)) |
| `+0x340..+0x37F` | 0x40 | copy of `C+0x240..0x27F` (after the `+0x270` store): second half of block T |
| `+0x715` (byte, 1813) | 1 | `= 0` on every exit (also when TLS camera != C). Marks "T/P/K currently derived from the caller's matrix, not from the viewport"; MV-15 R5 tests it and calls ActivateViewportCameraConstants to restore. |
| `+0x6C0 / +0x6C4` | 4 / 4 | only through UpdateCameraConstantBinding (below): `+0x6C0 = +0x6C8; +0x6C4 = 0` |

Not written: `C+0x40..0x23F`, `C+0x280..0x33F`, `C+0x380..0x40F`, `C+0x5C0..0x5FF`. So the view, projection, view-projection source (`C+0x280..0x2FF`) and origin (`C+0x400`) are unchanged, and **P (0x07487391) is byte-identical** before and after. K's matrices `C+0x40/0x80` and the planes `C+0x640` are unchanged too.

Non-memory effect: `call 0` weak shim at the head if `qword_A3E9CC8 != 0` (null in stock, ignore).

## 3. Publication: which blocks, which bytes [R]

Everything below runs only if `[fs:0]-0x20 == C` (the TLS active camera). Otherwise only the CPU stores of section 2 and `+0x715 = 0` happen.

Constant blocks (names/ids from `camera.rs`): T = FXDB `0x1D970B17`, class 0, 0x80 B (semantic `word_E3D1D10`); P = `0x07487391`, class 3, 0x1E0 B (`AmbientLiveUploadSemantic`); K = `0x0AFC9DFB`, class 3, `16*CameraConstantReflectedVectorCount` B (`CameraConstantSemanticId`).

1. **T republished** (changed every record). Context `[fs:0]-0x28` = `ctx`. `RendererPerContextCameraState[ctx+0x12274]` is compared with the context generation word at `ctx+0x12114`; if the generation changed or is 0, or the 64 B at `RendererPerContextCameraGenerationState + 128*ctxIdx` differ, the record is rewritten and rebound into the legacy slot table (slot `word_E3D1D10>>2`, dirty bit `1<<(sem&3)` in `ctx+0x20`, old record's segment refcount dropped with the usual rollover).
   * Bytes, inline path (`fs:-4796 == 0`, the one `011DE310` takes itself): record = `C+0x240..0x27F` (64 B), the other 64 B of the 128 B record are zero, slot length written as **64**. [R: var_88/var_68 are zeroed]
   * PS5 path (`byte fs:-4796 == 1`): `sub_3664810(ctx, C+0x240, C+0x340)`: record = `C+0x240..0x27F ++ C+0x340..0x37F` (128 B), slot length **128**. Both halves are equal here (section 2), so natively always publish `T = C+0x240..0x27F ++ C+0x340..0x37F`, which is what `camera_constant_blocks` already does.
2. **P not rewritten.** When `ctx` changed (`v81 = !same || gen == 0`) the P slot is re-pointed at the persistent record `unk_E3D0920 + 480*ctxIdx` (480 B), after `ReplaceLegacyConstantSlotRefAndRelease`. Bytes are whatever the last camera activation (011E6BB0 / 01969FC0 / 019678A0) wrote there. Natively: nothing to publish; only ensure the P slot still holds the last P generation (`holds_generation`), else republish the same P bytes.
3. **K via `UpdateCameraConstantBinding(C)` 0196D630**, only if `C+0x6C4 != 0 || C+0x6C0 != C+0x6C8` (dirty bits or a mask change, both unrelated to the world matrix). With `mask = C+0x6C8`: `mask == 0` binds the static zero record `CameraTrailingConstantRecord`; else `need = mask & (dirty | ~last)`; the K vectors are the clip planes `C+0x640+16i` transformed by `inverse((C+0x40..0x7F) * (C+0x80..0xBF))`, unchanged by the setter. Then `+0x6C0 = +0x6C8; +0x6C4 = 0`. Typically a no-op inside the im loop (no bits dirty), already implemented by `update_camera_constant_binding` + `Run::update_k`.
4. Other blocks: none. The setter never touches the 0x510 clip rows' constant block (these rows are CPU data, consumed by CPU culling/draw code, not by pass-93 shaders [I: no USER-slot binding of C+0x510 appears in the `im` VS/PS]).

## 4. What the pass-93 `im` shaders read

Reflection by `reflect_probe` is **unsupported** for these stages (`0xe8/0xec: shader reformats V# from load at 0x84/0x7c`), so this is read from `lower-report.tsv` descriptors plus the ISA disassembly.
* VS30 = manifest ordinal 30 `sga_dr_vs_pos_7873ce98_Wrapped`, key `d3b6778d6c7568e3`; lower report: `push=6d in=3 out=2 descriptors=[0:0:StorageBuffer:USER[0]+0x0, 0:1:StorageBuffer:USER[0][0x10]+0x0]`.
* PS14 = `PS_Rage_Untextured_09acc70a_Wrapped` (`bfb023408f1c0e07`), manifest links it by default to VS7 `VS_Rage_TransformPosCpv_7873ce98`, whose T/P reads are identical (below); the VS30 identity is the task's/startup_row180's stage id, not re-verified here.

Per-stage reads (ISA, `s_buffer_load_dwordx16`/`s_load_dwordx16`):

| stage | binding | block | bytes read | use |
|---|---|---|---|---|
| VS30 | 0 = `USER[0]+0x0` V# (`s_buffer_load_dwordx16 s36`, off 0) | **T** (0x1D970B17) | `T[0x00..0x3F]` = `C+0x240..0x27F` | `world = pos * rows0..2 (s36..s38,s40..s42,s44..s46) + Trel (s48..s50)`; **`s39 = T[0x0C] = row0.w`** is converted with `v_cvt_f32_ubyte0..3 * (1/255)` and exported as param0 (vertex colour RGBA8 packed in row0.w) |
| VS30 | 1 = `USER[0][0x10]` pointer, `s_load_dwordx16 s16, off 0x160` | **P** (0x07487391) | `P[0x160..0x19F]` = compose(`C+0x280..0x2BF` x `C+0x2C0..0x2FF`) = view-projection (`compose_camera_matrix`) | `clip = world * VP` (16 mads, rows `s16..s31`) |
| VS7 (alt link) | same two | T[0..0x3F], P[0x160..0x19F] | same | colour comes from vertex stream 1 (`buffer_load_format_xyzw`), not from T |
| K (0x0AFC9DFB) | none | not read by the VS | | |
| T[0x40..0x7F] | none | not read | | |

Consequences:
* The setter's effect on this pass is only **T** (+ its zero w lanes). P is invariant, so per-record P publication is never needed.
* **VS30's colour channel is T row0.w.** The setter zeroes `row0.w` (and row1/row2 w), so after `sub_11DE310` every shape-1/2/3 draw has vertex colour `(0,0,0,0)`. That is the stock behaviour (the unit-mesh draws are visibility probes; the colour/blend ids `0BDAF820/822/824` decide whether it matters) and must be reproduced, not "fixed" by packing a colour.
* Shape 0 (box, R4a) builds `C+0x510..` and the constants inline; its row0.w behaviour was not re-read here (open item 1).

## 5. Relation to ActivateViewportCameraConstants 019678A0 and the restore

019678A0 starts with the same stores (`C+0x100..13F`, `+0x480 = +0x470`, `+0x340/+0x360/+0x370` from `+0x240..`, same T publish: PS5 branch `sub_3664810(ctx, C+576, C+832)`/inline 64 B, same P re-point (480 B slot), same K tail `if (+0x6C4 || +0x6C0 != +0x6C8) UpdateCameraConstantBinding`, and `+0x715 = 0` at the end). It builds `C+0x00..0x3F` from its own matrix argument with another scaling (`xmm6 = (shuffle)+1.0`, per-row multiply), whereas 011DE310 stores the rows verbatim. MV-15 row 258 (`036B8A5F`) is the restore: `if byte[C+0x715] == 0 → ActivateViewportCameraConstants(C, args)` with `args` built inside 0369E590 (`T0Op::ViewportCameraConstants` is currently skipped as "not recovered", `job.rs:633`).

## 6. Native implementation

Build on `camera.rs` / `job.rs::Run` / `native_renderer_context.rs`; no new constant-block layouts.

### 6.1 New function (beside `update_camera_constant_binding`, `native_renderer_context.rs`)

```rust
/// CPU half of sub_11DE310(C, M): every title-visible store of section 2, in stock order.
pub unsafe fn set_camera_world_matrix(cells: &CameraCells, camera: usize, m: &[[f32; 4]; 4]) -> WorldSet
pub struct WorldSet { pub saved: SavedCameraWorld }
pub struct SavedCameraWorld { // taken BEFORE the stores, for the restore
    c00: [u8; 0x40], c100: [u8; 0x40], c240: [u8; 0x40], c340: [u8; 0x40],
    c470: [u8; 0x20],            // +0x470 and +0x480
    c510: [u8; 0x40], b715: u8,
}
```
Steps (all via `rd/wr`, `camera as *mut u8`):
1. Save the ranges above.
2. `rows[i] = [m[i][0], m[i][1], m[i][2], 0.0]` for i<3 -> `C+0x10*i`; `C+0x30 = [m[3][0], m[3][1], m[3][2], 1.0]`.
3. `C+0x510+0x10*i` = row-vector x (`C+0x5C0..0x5FF` as `V0..V3`): `i<3`: `m[i][0]*V0 + m[i][1]*V1 + m[i][2]*V2` (use `f32::mul_add` in the stock association order, `fma231` chain: `(((m.y*V1) + 0) + m.x*V0) + m.z*V2`), `i==3`: `m[3][2]` etc. likewise plus `V3` (`m[3][3]` is not used). Not consumed by the im VS; keep for CPU readers (open item 2).
4. `inv = rcp-refined(S)` where `S = f32` at ELF `09C7E004` (`rd(image+...)`; do not hardcode 32.0). For `x,y`: `q = trunc(P*inv)`, `frac = P - q*S` (single `fnmadd`), `cx,cy = (q as i32).clamp(i16 range) as i16`, `c470 = [frac.x, frac.y, m[3][2], bits(cx as u16 | (cy as u16)<<16)]`. `C+0x470 = C+0x480 = c470`. Note z uses the raw `m[3][2]`, lane 3 of the blend is raw `m[3][3]` then overwritten by the packed cells.
5. `C+0x240..0x26F = C+0x00..0x2F` (new values). `Trel` from `o = C+0x400`: `d = (cx - o.cx, cy - o.cy)` as i16 wrapping sub; `Trel = [frac.x - o.x + 32*d.x ... ]` implemented exactly as `fmadd(d as f32, 32.0, frac - o)` per lane x,y, `z = m[3][2] - o.z`, w = 1.0; store `C+0x270`.
6. `C+0x100..0x13F = C+0x00..0x3F`; `C+0x340..0x37F = C+0x240..0x27F`.
7. `C+0x715 = 0`.

Return the saved record. Do **not** run steps 2..7 skipping on an `if camera != active` check: the CPU stores are unconditional.

### 6.2 Publish (in `job.rs`, `Run`, next to `update_k`)

```rust
fn set_camera_world(&mut self, ctx: &mut JobCtx<'_>, camera: usize, m: &[[f32;4];4]) -> Result<SavedCameraWorld> {
    ensure!(camera != 0, "world setter with a null camera");
    let cells = CameraCells::from_image(self.env.image);
    let world = unsafe { set_camera_world_matrix(&cells, camera, m) };
    // T/P/K are bound only for the TLS active camera (011DE35x: [fs:0]-0x20 == C).
    if tls_read::<usize>(self.env, TLS_ACTIVE_CAMERA) == camera {
        let snap = unsafe { CameraSnapshot::read(camera as *const u8) };
        if self.publish {
            if let Some((binds, ring)) = services(ctx) {
                // T changes; P bytes are identical, so publish_tp's change filter publishes T only
                // (and re-publishes P only if its slot was rebound by someone else).
                let (t, p) = camera::transform_and_projection(&snap);
                binds.camera.publish_tp(&mut binds.tables, &mut ring.ring, self.ids, &t, &p)?;
            }
        }
        // stock tail: if (C+0x6C4 != 0 || C+0x6C0 != C+0x6C8) UpdateCameraConstantBinding(C)
        let (dirty, last, mask) = (snap.mask_dirty(), snap.mask_last(), snap.mask_enabled());
        if dirty != 0 || last != mask { self.update_k(ctx, camera)?; }
    }
    Ok(world.saved)
}
```
Notes:
* `snap.bytes[0x716] == 1` gating of `activate_camera` does **not** apply: the setter publishes T whatever the mode byte is. `transform_and_projection` already yields `T = C+0x240..0x27F ++ C+0x340..0x37F`, i.e. exactly the bytes in section 3.1 (PS5 path), and the unchanged P.
* `publish_tp` must not call `temporal.observe_*` (that is the camera-activation observer). Use `publish_tp`'s P filter; if it republishes P because the slot was rebound, that is correct but must not count as a new temporal source event.
* Recording order: each record's draw captures the T slice bound at record time; the next record's `publish_t` binds a new ring slice (change filter compares bytes and generation, so two identical boxes reuse one slice). Ring cost: 0x80 B per distinct record.

### 6.3 Restore (R5, 036B877F..036B8A14 / 036B8A5F)

Stock: after each shape-1/2/3 draw, `if byte[C+0x715] == 0 → ActivateViewportCameraConstants(C, args)`, which rewrites the same fields from its own matrix and republishes T (P re-point, K tail). Natively, since `args` are not recovered, restore from the saved record (taken in 6.1 before the first record of the loop, i.e. the camera state the loop entered with):

```rust
fn restore_camera_world(&mut self, ctx: &mut JobCtx<'_>, camera: usize, saved: &SavedCameraWorld) -> Result<()> {
    // write back c00,c100,c240,c340,c470(+0x470,+0x480),c510 verbatim, then b715 = 0
    // (stock leaves +0x715 = 0 after Activate too), then the same publish tail as 6.2 (T from the
    // restored span, P unchanged, K tail).
}
```
Call it once per record that used the setter (after the draw, matching row 258) or, equivalently and cheaper, lazily before the next record's setter and at block exit; the observable result at block exit must be `C+0x240.. == entry bytes` and the T slot rebound to the entry T. Do not run it for shape 0 (R4a never calls the setter; stock tests `+0x715` and skips). `Activate`'s exact stores equal the saved bytes only if the viewport matrix equals the entry matrix [I]; a boot check (below) confirms.

### 6.4 Ordering inside the MV-15 record loop (shapes 1..3)

1. `set_camera_world(ctx, C, M_record)`  (row 36b8670/36b8564/36b874c)
2. mesh draw with pass 93 pipeline (`SubmitDeferredLightingFullscreenHelper`, binds `T` class 0 / `P` class 3 current)
3. `restore_camera_world(ctx, C, &saved)` when `C+0x715 == 0` (row 258)
Shape 0 keeps the inline R4a path (its T/clip rows are built inline; `UnlitBoxRecord::box_clip_rows`).

## 7. Verification (one boot)

* Log once per shape: `C+0x470` (frac, cell), `C+0x270` (Trel), first 16 B of the published T slice, `ids.t` generation, `P` generation unchanged across the record loop (assert equal), `K` result string from `update_k` (expect `unchanged`).
* Check T[0x00..0x3F] equals `C+0x240..0x27F` after the setter and equals the entry bytes after the restore; `C+0x715 == 0` after each setter.
* Visual/downstream: the records' queries (R1/R6) report samples for boxes inside the view; box and unit-mesh draws of the same extents agree on screen position (shape-0 vs 1..3 matrix equivalence from K-doc).

## 8. Open items (not resolved statically)

1. Row0.w colour for the shape-0 inline path and whether colour writes are masked by `0BDAF820/822/824` (decides whether the zero colour of the setter matters visually).
2. Consumers of `C+0x510..0x54F` (CPU/other readers); the lane-exact formula of the `+0x510` rows (the fma chain was read but not re-derived to bit level) and the value of `dword_9C7E004` (assumed 32.0 from the paired scale vector).
3. Exact PSHUFB lane mapping for `+0x270` (halfword at bytes 12/14 picks cells; the formula matches the P+0xC0 derived vector in `camera_constant_blocks`).
4. `reflect_probe` could not lower VS30/VS7 (V# reformat); the descriptor map above comes from `lower-report.tsv` + ISA, not from reflection output. The VS30 vs VS7 identity of pass 93 is taken from the task statement.
5. Whether the PS5 path (`fs:-4796 == 1`, 128 B `sub_3664810`) or the 64 B inline path runs on this host; no VS reads the second half, so the choice only affects the recorded slot length (publish 0x80 as `camera_constant_blocks` does).
