# bc-constants handoff (t_6ed9425a)

Base `263a7e1d` (integ/r267 + contract `contracts/t_6ed9425a.md`). Scope = the director's decision
of 2026-12-11 11:50: CN-G `00090C10`, CN-D `01202760`, CN-E `009210C0` helper (no entry cut).
CN-A/CN-B/CN-C adapters named in the card body were not in that decision and are not touched.

| edge | owner | state |
|---|---|---|
| `00090C10` typed-view upload (6 chunk callers) | `prim/startup_boundary_constant_upload.rs` export `skylinevice_boundary_upload_typed_view(image, slot, src, bytes, stride, fmt)`; installer `installers/prim/attach_ps5_boundary_constant_upload.py` | entry cut installed (thunk: `rdi==0` -> native, else stock bytes + `jmp 00090C16`); source copied at the call, publish queued as a `DeferredJobOp::Services` on the running native job; receipt always 0; outside a job logged once |
| `01202760` + tail jump `08162444` | `sched/startup_boundary_frame_flush.rs` export `skylinevice_boundary_flush_frame_constants(image)`; installer `installers/frame/attach_ps5_boundary_frame_flush.py` | entry cut installed; replays phase masks (stock `s==1` / blanket 15 dwords), tail table `0E3D1BE0` (row count read from `0E3D1C28`), flags `0E63A7E0`, result `t+s`; `BindTables::mark_frame_dirty` queued on the native job; installer refuses a nonzero weak cell |
| `009210C0` | `ui/startup_boundary_ui_constants.rs` (`collect`, `scalars`, `apply_cpu_stores`, `StageStore`, `take_pending`, export `skylinevice_boundary_ui_stage_constants`); installer `installers/ui/attach_ps5_boundary_ui_constants.py` | helper + pending record implemented; **cut gated off** (`ENABLED = False`, `EXPORTS = ()`), per contract; `startup_sf_surface_fill::replay_constant_publication_cpu` now calls the shared `apply_cpu_stores` |

`sv-prim`: `bind_tables::constants::publish_view` / `publish_typed_view` follow the stock order
(`fmt == 0x27` raw; else `stride != 0` structured, format ignored; only `stride == 0` reaches the format
switch); `bytes == 0` clears without reading the format.

## Notes / deviations
- Contract section 0: the ELF-confirmed row count of the tail table is dynamic (`dword 0E3D1C28`), not the constant 3 the contract text used; the owner reads it like stock.
- `009210C0` scalars are copied into `PendingStageConstants.scalars`; no CN-C owner exists in this tree, so forwarding to `UserDataShadow::set_scalars` is left to the draw owner that takes the set.
- Entry thunks reuse `_Thunk` of `attach_ps5_row188_189` (full register + YMM save); the typed-view and flush thunks pass `image` in `rdi` (the original `rdi` is 0 in the native branch).
- Pseudo-C check of `009210C0`: the empty-bucket byte count wraps (`16*(-1-0x7FFFFFFF)` = 0 in 32 bits); implemented with wrapping arithmetic, a negative count is a named error.
- No new IDA names beyond `names/t_6ed9425a.tsv`.

## Verified (no tests run, per WORKER-COMMON)
- `cargo check --release -p skylinevice-arena-host --tests` (CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target): ok (existing warnings only; dead-code allowed in the CN-E module).
- `py -3.12 -B tools/title-startup/tests/frame/test_ps5_boundary_constants.py [--staged-pe <staged>]`: PASS (3 entry windows ELF + stock PE, weak cells zero, 6 Unicorn native/stock cases).
- Stage audit: `attach_ps5_arena.py ... --arm-c11-aliases --arm-p2-c11-cont` then `tools/boot/stage_audit.py <out> bc-constants armed`: 0 ELF stock-byte mismatches, 0 staged-PE patch mismatches, no window overlaps.

## Director test commands
- `cargo test --release -p sv-prim bind_tables` (new `typed_view_publish_follows_the_stock_branch_order`)
- `cargo test --release -p skylinevice-arena-host startup_boundary` (frame flush rig, UI stage collect/store, upload copy tests)
