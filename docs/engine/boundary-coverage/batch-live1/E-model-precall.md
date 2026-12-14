# Brief E: the 002C7580 model pre-call is a frame-context store, not a draw callback

## Diagnosis

Boot live1b (integ/live1 74c04d97f, log `D:/SkylineVice/target/ps5-kyty-live1b.log.err` line 14406): slice 2 still leaves 6 alternate proxies pending, now with `standard_vehicle_2lyr_lod pass=87 missing shadow program ... depth_mesh routes={"earlier_callback": 2} first={"earlier_callback": "model=0x10859fd7580 callback=0x9002c7580"}`. Same class elsewhere: `caster_ordinary.rs:377` refuses `carried draw needs 002C7580`; ped models (`ped_standard_*` pass 67) show the same route.

`depth_mesh.rs::route` (line ~45) treats `model+0x31 & 0x80 && [0E381C58] != 0` as `Route::Callback` and returns no geometry. Stock does not stop there. ELF bytes at 000AA639 (in 0009B250):

```
000AA639 8B BD 9C FD FF FF   mov edi, [rbp-264h]     ; = ecx itemIndex, stored at 0009B26B (89 8D 9C FD FF FF)
000AA63F E8 3C CF 21 00      call 002C7580
000AA644 C4 41 20 57 DB      vxorps xmm11, xmm11, xmm11
000AA649 E9 D4 14 FF FF      jmp 0009BB22            ; normal geometry selection (0009BB22..34)
```

So the pre-call runs and the draw continues with the model's own geometry `ptrArray(model+8)[itemIndex]`. The other callers (002DF133, 002E4CE7, 00308CF9) use the same gate.

`002C7580(u32 a1)` (Hex-Rays `target/pseudoc/00/002C7580.c`) touches no renderer object on PC (context cells `[fs:0]-0x28` / `-0x3F0` are null-checked; weak cells null). It is the frame-context setter shape of `native_renderer_context.rs::set_frame_context_float` with a **u32 value at offset 0x5C** (dword index 23 of the 0x80-byte row of `RetailFrameBitZeroConstantSource` 0C0321B0): `sel = byte[TLS-0x3F8]`; `sel == 0`: for each of the five rows k: OR every `RetailFrameDirtyPhaseMasks` word (dword `[09C7C770]` into 0C036A00..1F, `|=` into 0C036A20..2F, `qword C036A30 |= 0x100000001`, `byte C036A38 |= 1`), store `a1` at row k + 0x5C; `sel != 0`: `sel == 1` ORs bit 0 of the thread row of the three mask rows (`tid = byte[TLS-0x144]`), other odd/even nonzero as the rest of the function shows, then stores `a1` at row `(tid + sel)` + 0x5C. Decode the `sel != 0` half from the ELF (002C7580..002C7B71, `tools/zword/retail.py site`) and confirm whether any path has the equality early-return the float setters have (the `sel == 0` path visibly has none).

## Change

1. Add `set_frame_context_u32(cells, tls, offset, value, function)` (or generalize the existing setter over the stored value and the skip rule) in `crates/skylinevice-arena-host/src/sched/native_renderer_context.rs`, exactly matching 002C7580 including the `sel != 0` paths you decode.
2. `depth_mesh.rs::route`: when the gate holds, perform the 002C7580 store with `value = item.output_index` (the itemIndex), then continue to the geometry selection (`Route::Geometry` / Path A rules unchanged). Remove `Route::Callback`; update `shadow_geometry`, `MeshStats::join` notes (keep a count `"model_precall"`), and `caster_ordinary.rs:377` / `carried_pass.rs` to the same rule (the store, then the normal geometry).
3. Stores happen in draw order on the thread that records (the depth list walk runs on the job thread whose TLS `guest_tls()` names). If `guest_tls()` is absent, refuse that draw by name (genuinely missing state), do not skip the store.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/E-precall -b w/E-precall integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.

Verify: `cargo test --release -p skylinevice-arena-host --lib depth_mesh native_renderer_context depth_lists native_lighting::caster` plus focused tests: gate on/off routes to the same geometry; the five-row store for `sel == 0`; the `sel == 1` thread-row path; value = output index at +0x5C.
