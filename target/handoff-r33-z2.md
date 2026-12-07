# R33 z2 — first nonempty transient placement drain

Branch `restructure/r33-z2`, worktree `D:/SkylineVice-wt/r33-z2`, base `609e3db`. All addresses below are ELF VAs; staged PE RVA = VA + `0x10000`. No title, test, fixture, GPU/window/audio path, or canonical IDA write was run.

## Gate ledger

`target/census/r33-gates-z2.tsv` — 117 distinct entries. Closed means served, superseded by the existing placement cut, or ruled out for admissible stock first-drain inputs; defensive validation was not removed. Open entries specify the exact missing witness.

| Kind | Closed | Open |
|---|---:|---:|
| native | 18 | 0 |
| stock-safe | 7 | 0 |
| guarded | 6 | 0 |
| owner-refusal | 24 | 60 |
| uncovered | 0 | 2 |

## Static path and changes

- `0449D8C0` queues `0472CCC0` at `0449D8F5`; the job rechecks mode and enters the renderer handoff, calls `0852FE10` at `0472CCF1`, and completes the original scheduler/renderer protocol. Reset can also redrain via `0852FDC2`. At `0852FE83` an empty physical slot skips the stock list work; the native finish hook separately handles enrollment-only slots.
- `0852FEF2` receives slot, 0x18-stride scratch rows and count before stock planner `08530C20`. The existing placement bridge's status 1 rejoins `08530BC3`, bypassing the legacy ID directory and F08/F10/F18 descriptor builders. Status 3 retains the `INT 41` class; unexpected statuses stop. Keep the CPU reset/finish and `08530BEA` ready store in their original order.
- At the same placement owner: distinguish volume depth from array layers; admit the 36 observed dimension-3 stock texture bind exits as 3D geometry with one array layer. Lower ordinary F18 subresources and depth/stencil planes; F10's exact single-layer depth mode-1/2 companions resolve as sampled views, not storage writes. Admit the known C11 forced-2D request at `0386980E` and normalize `03869ADA`'s `0xFFF` only on the proved single-layer case. The combined F18 path (`08530BB4`) remains guarded.
- For `038695D3` and the other qualified C11 alias routes, use the actual G4 backing and lease rather than requiring mode 1 during creation; without a native claim replay stock. The attachment-role `0x57` BGRA route uses shared `vk_formats`; the exact `041EB2F5` keyed owner keeps its already-allocated RGBA8 format in the placement receipt. This does not implement or prove writer quantization for an unclaimed packed `0x73` target.
- Reuse the keyed buffer owner only after matching the physical row's backing, ID, inclusive pass interval, stride, format and byte count. Retain its lease; never rebind it or free its memory as placement-owned storage. Retain the existing byte-range fallback where a uniform-texel view cannot be constructed; an unknown typed consumer must be witnessed before claiming equivalent binding.

## Evidence and remaining witness

`target/census/r33-row252-stock-textures.tsv` preserves 516 observed texture-bind exits (480 dimension 1, 36 dimension 3) from the first stock planner invocation (resource report line 2515, TID 29540). The extracted rows are post-bind texture descriptors, not proof of complete physical membership, queued views, buffer recipes, or native admission. `target/ida-queue-r33-z2.json` contains 11 original-byte-pinned proposals for the canonical IDA writer.

For the integrator's next normal boot only: load `tools/title-startup/ps5-row252-placement-witness.js` against the fresh image. Run `dx @$row252Placement("check")`; then replace the existing first-drain probe at PE `retail+0x0853FEF2` with the one-shot input breakpoint documented in the script. Preserve `ROW252_POOLS`, `INPUT`, `ROW`, `VIEW_LIST`, `VIEW`, and count/end receipts keyed by token/TID/frame/slot. Keep unresolved recipes tied to backing and ordinal: F08/F10 six texture words or typed-buffer triple; F18 wrapper flags and mip/first layer/count/format/read-only bytes. At owner return capture `EAX` before the status compare, or pair the handle/count/error stderr receipt with that slot; verify the same drain reaches `retail+0x08540BC3` and publishes `retail+0x0E394158=1` after finish (`retail+0x08540BEA` is the finish cut). Do not require the old `0852FF57` directory consumer on native placement. For host allocation/capability failures retain the requested shape, bound requirements, features/limits and first VkResult; for packed/typed/compound consumers capture the actual consumer operation and binding/plane choice, not just enqueue. See each open row for the minimal discriminator.

## Verification and parent commands

Passed `CARGO_BUILD_JOBS=2 CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r33-z2 cargo check --locked -p skylinevice-arena-host --lib` and `git diff --check`. Passed `py -3.12 -B tools/census/r33_z2_row252_evidence.py D:/SkylineVice --bytes-only --pe D:/SkylineVice/target/wk-integ-r16/retail.exe`: checked 14 stock ELF/staged byte windows and independently emitted status branches/rejoin. The kit's current baseline `target/ps5-boot-current/retail.exe`, live `target/r33-packages.md`, and several prior census inputs disappeared from the shared target during the round. The package rules and stock evidence were recovered from earlier reads; r16 is an older staged image, not a byte check of the next integrated PE.

Parent-only follow-up (not run):

```sh
py -3.12 -B tools/census/r33_z2_row252_evidence.py D:/SkylineVice --bytes-only --pe <fresh-staged-retail.exe>
cargo test -p skylinevice-arena-host --lib row252_first_drain_recipes
cargo test -p skylinevice-arena-host --lib post_weather_rtx_5080 -- --ignored
py -3.12 -B tools/title-startup/tests/sched/test_ps5_row252_placement.py
```

The last two commands exercise GPU paths; reserve them for an appropriate parent validation pass. No `attach_ps5_arena.py`, `lib.rs`, `startup_output.rs`, shader, or integrator-worktree edits. No new installer/export; use the existing placement/viewlist ordering. Keep `--arm-c11-aliases` on to exercise the exact C11 path; `--arm-p2-c11-cont` still optionally bypasses the proven readerless `0386980E` continuation. Deliverable mirrors are tracked under `target/` in this branch so shared target cleanup doesn't erase the handoff.
