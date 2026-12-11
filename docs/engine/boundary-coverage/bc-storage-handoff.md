# bc-storage implementation handoff

Base: `integ/r267` at `11f6beb19bb13d8b9397e976859f7cf88149ce74`.
Branch: `k/t_310ebed0`. No title boot or GPU/window test was run.

## Installed cuts

| Parent | Site | free selector | object | native rejoin |
|---|---|---|---|---|
| 002F20C0 | 002F2164 | 8 | RBX | 002F2196 |
| 01BCBCD0 existing-object arm | 01BCBD6D | 9 | RBX | 01BCBFD3 |
| 040D4180 existing-object arm | 040D425A | 10 | R12 | 040D4522 |

All use the existing `startup_lifetime::console_storage_bridge`, same decisions as selectors 6/7:
0 replays the ten-byte whole-instruction window with its RIP-relative input relocated, then
resumes stock; 1 skips both console-storage arms; 2 follows the existing focused refusal.
The original CPU gates, owned vertex-layout free, registry continuation and outer constructor
bookkeeping remain stock. No new export, renderer-context mirror, resource owner or CPU guard.
Six symbol rows and the matching IDA name queue are included.

## Executed verification

- `CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target cargo check --release -p sv-prim --tests`
  passed (42 lib-test warnings; 24.19 seconds). Unit tests compiled, not executed.
- `py -3.12 -B tools/title-startup/tests/prim/test_ps5_release_console_branches.py D:/SkylineVice/_decomp/ps5-retail/eboot.elf`
  passed: **5 cuts, 18 anchors, 34 texfamily windows**, no overlap. Checks selector, object register,
  native rejoin, stock resume and relocated storage-base read in each emitted thunk.
- `py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe bc-storage-stage.exe --arm-c11-aliases --arm-p2-c11-cont`
  passed.
- `py -3.12 -B tools/boot/stage_audit.py bc-storage-stage.exe bc-storage armed`
  passed: **2,905 retarget rows, 0 ELF stock-byte mismatches, 0 unmapped ELF windows,
  0 staged-PE patch mismatches, 0 window overlaps**. Exact reconstruction SHA256:
  `ae4a7fa04a9341adc9442142c74775ebae36a86bcb364f903624629b3c596983`.
- `git diff --check` passed.

The Python checker also retains the old three-site bucket-cell offset checks (original releases
and 002F20C0). The constructor branches have separate bucket tails; for these the checker verifies
the common base/length input and pinned gate/rejoin bytes rather than assuming old tail offsets.

## Director verification after merge

Run `cargo test --release -p sv-prim startup_lifetime::tests` using the director cache, then the
GPU-free checker above and the full-batch stage audit. Unit regression added:
`inline_storage_sites_share_the_lifetime_decision` (stock, native skip, segment refusal, missing
bucket refusal and null-object refusal for each new site). The director owns the integrated
boundary census and single boot. Diagnosis contradictions: none.

Shared integration files: the texfamily installer, texfamily free dispatch and symbol TSV. Merge
rows/arms without replacing other workers' additions. No changes to the census tool are included.
