# r33-z3: unlit frame bind 036B7DE5 / producer 01982240

Branch `restructure/r33-z3` (worktree `D:/SkylineVice-wt/r33-z3`, from r21 tip 609e3db). ELF VAs; PE RVA = VA+0x10000. No boot, no tests run.
NOTE: during the work `D:/SkylineVice/target/` was being emptied by something else (r33-packages.md, handoff-r32-*, rendermap/menu-x1 vanished). Deliverables are also force-added in the worktree under `target/`.

## Gate table (`target/census/r33-gates-z3.tsv`, 16 rows)
| kind | closed | open |
|---|---|---|
| stock-safe | 8 | 4 |
| guarded | 0 | 1 |
| uncovered | 0 | 3 |

## Findings
- **Virtual caller of 01982240**: vtable A1BAB80 slot +0x90 is RELA-verified (reloc A1BAB80+90 -> 01982240). The vtable is the single main view object (ctor 0394A420, called at 036E2961 in 036E01B0, stored in BF04DF8, registered in registry C167780 class-2 list; 036E01B0 is observed in menu-x1). **The call site of slot +0x90 is not resolved statically**: no direct xref; none of the 1191 functions with `call [r+90h]` / the 8 `jmp [r+90h]` thunks take the view; the registry loops (0627DFA0, 04A30C20, 064DAA70, 06239980) only call slots 10,18,68,70,78,80. Slot +0x70 (01912260) enqueues the frame job 0369E580 with the view as argument.
- **Static proof that the producer runs when the frame job runs**: the frame job (0369E590) starts from `view+770h` (0369E61A), the camera snapshot that only 01982240 writes (019822B0 memcpy [rbx+770h] <- [rbx+20h], 0x730). So 01982240 executes before every frame job, including on the menu.
- **Does the menu fill [0BDAF814]?** Not decidable statically. 01982240 resets the count (01982539) and sets it only for live items of pool 0BDAF7F8 (0x50-byte items) that are in frustum with item+4Ch == 0. The only allocator is the per-owner component update 007981B0 (00798B87; component at [owner+148h]); which menu owners carry it is scene data. Both consumers (036B7B6C, 036B7D2E) take stock-safe skips when the count is 0, so an empty list needs nothing native; the FRAME_BIND guard (036B7DE5) fires only if count > 0.
- **What the unlit boxes are** (inference from 036B8910..89B4): per-record proxy draws of a shared unit mesh (pass 93 VS30/PS14, sel 5c) followed by a GPU event write (sceAgcCbReleaseMem / DcbEventWrite 0x39) keyed by record+50h, i.e. an occlusion-style visibility result per pool item. Record layout (96 B): +0/+10/+20 basis rows (w=0), +30 centre, +40/44/48 extents, +50 query slot, +54 shape 0..3 (jump table 036B7E0C). Shape 0 = indexed draw of mesh BF00F30 (036B83D9) with WVP rows at ctx+510..540 from ctx VP rows +5C0..+5F0; shapes 1..3 use BF00F38/BF00F40/BF00F28 via 011DE310+01987310.
- Shared-state correction to y1: 06F663F0 (shutdown) also writes BDAF814 (06F66B38); it is a teardown zero, not a producer.

## Closed / prepared
- New `crates/sv-frame/src/startup_unlit_boxes.rs` (+1 line `pub mod startup_unlit_boxes;` in sv-frame lib.rs): decode of the 0x60-byte record, shape enum, `box_clip_rows` (the WVP math of 036B7E0E..036B7F9E), `UnlitBoxRecorder` trait for the Vulkan side, `record_frame` that refuses shapes 1..3 instead of skipping them. Pure PC types, no console layout, no ash calls. 3 unit tests (not run).
- `cargo check -p sv-frame --lib` and `--profile test` clean for the new file (3 pre-existing warnings elsewhere).

## Open (exact witnesses)
1. Count on the menu: at 036B7B6C read `dword [0BDAF814]` and `dword [[0BDAF7F8]+10h]` (live pool items) for the first ~60 menu frames. If both stay 0 the whole tail is dead and the guard needs no work.
2. If nonzero: wire a Vulkan recorder implementing `UnlitBoxRecorder` (needs sv-shader pass-93 VS30/PS14 pipelines, r31 API, plus the unit mesh at BF00F30: vertex/index sources at +10h/+50h, index count word +0Ah), occlusion query per `query_slot`, and recover shapes 1..3 meshes. Result consumers of the per-record event slot (item+4Ch/+4Dh path) are not walked.
3. Slot +0x90 call site: one bp on 01982240 recording the return word.
4. The box tail after 036B8D8B was not walked.

## Test commands for the parent
- `cargo test -p sv-frame --lib startup_unlit_boxes`

## Integration lines
- `crates/sv-frame/src/lib.rs`: `pub mod startup_unlit_boxes;` (after `startup_scene_retire`).
- IDA proposals: `target/ida-queue-r33-z3.json` (9 items). Private IDA copy deleted.
