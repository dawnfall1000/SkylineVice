# bc-rows: interface-selected rotating-row entry

Base: `11f6beb19bb13d8b9397e976859f7cf88149ce74`; branch `k/t_5515a99f`.

## Installed contract

`01209E40` now joins the r422 shared rotating-row owner at its six-byte stock prologue, before any context load/write or either callback call. All 34 original direct callers are served by the shared entry cut. The interface object's first qword is resolved through `sv_prim::bind_tables::entries::wrapper_route`; no read of interface+8 or ctx+0x12192 remains on the cut path.

Director correction to original card: `0A3DC5E8` is graphics/DCB, bank0; `0A3DC2C8` is compute/ACB, mask/dword/byte offsets `+0x14/+0x18/+0xC`. Historical IDA names are inverted. Corrected roles queued in `names/t_5515a99f.tsv` for the canonical batch; no database modified.

Uses the same `Callback::Skipped` policy as r422 (native bind proceeds true), retaining the existing pure-false callback exception. Replays title bound byte, full-path bank0 phase clears, selected-bank tail clears and return-class value through the shared owner. Full-path bank0 clears run before the bound-byte publication, unlike the older wrappers' deferred thunk path. Context stores and console descriptors remain absent. Unknown/null interfaces refuse rather than choose an unproved native bank.

## Verification performed (worker-allowed only)

- `cargo check --release -p skylinevice-arena-host --tests`: exit0, 423 warnings, 42.33s. Rust unit tests compiled, NOT executed.
- `unset PYTHONPATH PYTHONHOME; py -3.12 -B tools/title-startup/tests/sched/test_ps5_rotating_rows_cut.py --attach-arg=--arm-c11-aliases --attach-arg=--arm-p2-c11-cont`: exit0. Seven entry windows checked against original ELF/baseline PE; 442 direct callers scanned, 440 unchanged callers reach cuts, two existing setup bridge sites retain precedence. Unicorn validates thunk return/refuse/phase-clear mechanics and ABI for every entry; no deferred title phase-clear call for 01209E40.
- Full combined attach with both armed flags, then `py -3.12 -B tools/boot/stage_audit.py bc-rows-retail.exe bc-rows armed`: exit0, 2903 retarget rows, zero ELF-byte mismatches, unmapped windows, staged patch mismatches or overlaps. Stage SHA256 `59b926b52bf8949108f59b7c771e5e4e06192ea84de8312fe4a7349e83b72fb5`.
- `git diff --check`: passed.
- New Rust regressions use literal vtable identities and literal expected tail offsets; they do not derive expected cells from `tail_bank`.

## Director verification / integration

Pre-created child `t_7b974592` owns review, execution of Rust tests and the integrated boot. Run `cargo test --release -p skylinevice-arena-host native_rotating_rows` after integration; rerun the GPU-free installer test, full combined stage audit and boundary census for the merged batch. No Rust tests, GPU fixture or title boot ran in this worker.

Hotspots: preserve all append-only sibling exports at the end of `attach_ps5_arena.py` and merge named symbol rows in `retail-1.0-symbols.tsv` without losing sibling additions. The one new export is appended separately from the six pre-existing r422 exports to preserve existing IAT order.

Scope is the requested skip policy, not implementation of the skipped pass callbacks' GPU work or closure of other binds-2 rows.
