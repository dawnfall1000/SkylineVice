# plumbing-a: boundary-coverage findings (read-only static map)

Chunk: 74 UNCOVERED edges, 9 callees. Table: `plumbing-a.tsv`. Method: pseudo-C, ELF disasm, byte diff
stage `target/stage/retail.exe` vs stock `target/ps5-boot-current/retail.exe` over every callee body,
installers/symbols, S1/S4 specs, job table.

## Headline corrections to the boundary map

1. **The `command-plumbing` label (S1 "CP6 inlined-segment-release helper") is a name/offset heuristic and is wrong for 7 of 9 callees.**
   - `000012D0` is `xor eax,eax; ret` (shared null function, 29 edges): nothing to build.
   - `002EB080` is a **camera-matrix setter** that writes the camera object (title data); the S4 spec/lift map "sub_2EB080 -> nothing" would lose those stores.
   - `001FDB60`, `00220730`, `0023CC20`, `00149DD0` are **resource-access / slot-bind declarations** (S1 RA contract), not release helpers.
   - `002E0F30` is a game-logic drawable pass loop with TLS stores and TLS callbacks (MD driver), and is missing from the S4 lift driver list.
2. Only 2 patches exist inside the 9 bodies (stage vs stock): `002F90D5` (AcbCondExec site) and none else. All other "covered" status must come from callers.
3. `002F7270` early-outs without touching ctx on our build (TLS gate closed, no bit-0 writer): stock is safe.

## Per-callee summary (details in the TSV)

| callee | edges | native_action | reached today | note |
|---|---|---|---|---|
| 000012D0 NullVirtual_ret | 29 | cpu-replay | yes, harmless | allowlist in boundary_coverage.py |
| 001FDB60 | 7 | existing-owner: sv-frame resource_access declare | no (jobs / unknown visitor builder) | entry cut, shim-free |
| 00220730 | 6 | existing-owner: sv-frame resource_access declare | no | entry cut, shim-free |
| 00149DD0 | 1 | new-owner (blocked) | unknown | cut belongs at 00147360, not here |
| 0023CC20 | 2 | skip-logonce | RT frame job only | entry cut |
| 002546E0 | 1 | skip-logonce (return 0) | no (UD2 at 08BBD10C precedes) | other callers already cut/skipped |
| 002E0F30 | 4 | new-owner: S4 lift as MD5 | no (job/indirect) | add to md_lift_patterns DRIVERS |
| 002EB080 | 23 | new-owner: S2 CAM active-camera touch, internal cut | no (jobs/indirect; 02BB3BA0 route is cut) | cut 002EB38C -> 002EB510 |
| 002F7270 | 1 | cpu-replay (stock early-out) | only via MD2 | verify Q4 |

Counts per native_action (rows): existing-owner 2, new-owner 3, cpu-replay 2, skip-logonce 2. By edges: existing-owner 13, new-owner 28, cpu-replay 30, skip-logonce 3.

## Worker tasks (disjoint files)

- **W1 resource-access visitors** (`001FDB60`, `00220730`): new installer `installers/frame/attach_ps5_ra_visitors.py` and `abi/startup_resource_access_visitors.rs`; edit `sv-frame/src/resource_access.rs` only to add decode rows for codes 0x25/0x45 and the 220730 flag decode (kind = a4&0x1F, `0x10000000 | (a5&1)<<28 | ...`). Entry cuts, no TLS shim in the first 5 bytes. Depends on Q1 only for priority, not for correctness (entry cut serves every caller, also the indirect `v111==sub_220730` path and the `08541B10` jmp).
- **W2 plumbing skips** (`0023CC20`, `002546E0`): shared installer `installers/frame/attach_ps5_plumbing_skips.py`, `abi/startup_plumbing_skips.rs`. Both are void/ignored-result entry cuts with a log-once; `002546E0` returns 0 (its value feeds the title job record only in the UD2-fenced mode-zero child).
- **W3 camera set ctx block** (`002EB080`): `installers/frame/attach_ps5_camera_set_ctx_block.py`, export in `sched/native_mainview/camera.rs`. Internal cut `002EB38C..002EB392 -> thunk -> 002EB510`; keep stock CPU stores. Correct the S4 `RENDERER_CALLS` entry for `0x002EB080` (P5 "nothing") to `G`, regenerate `lift_table.rs`.
- **W4 MD5 lift driver** (`002E0F30`): `tools/census/md_lift_patterns.py` (DRIVERS, G list), `native_geometry/lift.rs` (`Driver::MD5`, `SKIPPED` array length), regenerated `lift_table.rs`. Same owner as the S4 MD worker; do not split from it.
- **W5 census hygiene** (`000012D0`, `002F7270`): `tools/census/boundary_coverage.py` allowlist/notes (12D0 not renderer; 2F7270 TLS-gated early-out), no runtime code.
- **Blocked**: `00149DD0` until Q2 is answered.

## Open questions, each with the static fact that closes it

- **Q1 reach of the pass-code callers.** `21A680` via `08212500`/`082124F0`/`08212660`, model drivers MD1-MD4 callers (`0634FFD0`, `06353EC0`, `063424C0`, `0032AF00`, `00330B90`, `037492A0`, `037B0A20`, `037B1660`, `02605850`, `06354370`, `0636E880`, `063A7970`, `06344EB0`), `03236FD0`, gap `06389FF5`/`0638A010`: all have no direct callers in the pseudo-C headers (indirect only). Closing fact: scan the staged image data sections for qwords equal to each entry (vtable/registration slots) and climb the registrant to a job body (skipped) or a frame callback (reached). `tools/census/boundary_coverage.py` only climbs direct edges.
- **Q2 `ApplyRetailDrawSlotStateRecords 00147360` callers.** Its callers `02605850`, `05C4D420` have no direct callers. Closing fact: the same data-slot scan (Q1) for these two entries, and the content of the record table at `001484A9` (what consumes the callback `063745D0`).
- **Q3 consumer of the job-record receipt `v547[2]`** (08BBCF30.c:4469, value `ctx[+0x12170]`). Closing fact: readers of the RenderJobQueue completion record field `+0x10` in `FrameMarkerWorkerThreadEntry 08BD10E0` and the scheduler; only matters if the `08BBD10C` UD2 fence is lifted.
- **Q4 bit 0 of `[fs:0]-0x1190`**: the 23 `mov word [reg-0x1190], reg` stores (list: grep `0x1190]` in the disassembly) preserve or copy bit 0 from a source register. Closing fact: show each source is a load of the same TLS word (save/restore) and none is an immediate or flag-derived value. Until then 2F7270 is "stock safe, conditionally".
- **Q5 kind decode for `220730`/`1FDB60`**: codes 0x25/0x45/5 are not among the 12 observed 0x8x immediates of S1 table `ENGINE_ACCESS_TABLE`. Closing fact: the consumer decode in `ProcessDeferredRendererOperations 000227E0` (no pseudo-C; S1 Q5). Mapping them to `OrderOnly` like the 12 known codes is the same non-guess policy.
- **Q6 `SKYLINEVICE_NATIVE_JOBS` default 0.** The 08BD241F->002546E0 edge and the RenderJob prologue are covered only when native jobs are armed. Closing fact: the integ boot configuration (not static).

## Limits

- `001FDB60` is 7462 lines; I read its callers, argument codes, callee census and the first/last structure, not every store. Title-store claim for it is [I].
- `00149DD0` read about 55 percent (all slot binds, the declare arms and the tail call).
- No code edited, built or booted. Scratch: nothing kept outside `target/census/out`.
