# bc-camera handoff — t_f23a86ed

Base: `integ/r267` at `11f6beb19bb13d8b9397e976859f7cf88149ce74`.
Branch: `k/t_f23a86ed`, worktree `D:/SkylineVice-wt/t_f23a86ed`.
Director-owned review/integration: child `t_7b974592` (parent implementation completes to release it).

## Installed recipe

| Parent | Byte-checked cut (exclusive end) | Continuation |
|---|---|---|
| `002EB080` camera matrix setter | `002EB38C..002EB393`, 7-byte LEA | Shared native T/P touch, then `002EB510` stock K dirty/mask gate |
| `036640F0` camera refresh | `0366444C..03664459`, 13-byte CMP/JNE | Preserve `[rax-0x20] == rdi`: active -> `036645E1` common K gate; not-active -> `03664600` stock return path |
| `0198C9D0` active-camera derived matrices | `0198CBE8..0198CBEF`, 7-byte LEA | `0198CD6A` common K gate, then stock `0198CA22` writes camera+0x715=1 |
| `040A7040` context-only cache activation | first 6 bytes, whole prologue instructions | Log once and return to stock caller; RAX ignored |

All title CPU camera stores stay stock. The `0196D630` K update is already native
(r415); these cuts preserve its original caller dirty/mask gates, do not force K
updates, and do not write its last/dirty mirror themselves. `002EB080` retains its
stock camera+0x715=0 tail and r9 stack-guard pointer; `036640F0` retains r8;
`0198C9D0` retains rbx and r12. Native export logging/TP touches use the shared
full GPR/YMM/MXCSR/flags save/restore thunk. Inactive `036640F0` does not call the
export. Weak-hook detours re-enter the unchanged TLS shims and still hit the cuts.

The `002EB38C` native T/P touch captures owned constant bytes immediately and
queues publication on the running native job's S3 services/ring; it does not
retain a raw camera pointer. Outside a native job no job services exist: log once,
retain CPU stores, and leave GPU publication to the existing frame camera owners
(the same scope limit as r415). The two cache refresh cuts only log their omitted
context mirrors, exactly as the director recipe; no per-context-id arrays or
console context are reconstructed.

Removed `002EB080` from mechanical lift `RENDERER_CALLS`: its 11 generated model
driver call rows are now G rather than P5, so lifting cannot erase its CPU work.
Regenerated `lift_table.rs` (same 1,386 rows, updated pattern counts).

## Diagnosis corrections recorded

The director supplied exact cache cuts after the first blocked attempt. Both
original branch recipes were wrong: neither force-not-taken nor force-not-active
preserves the active common K tail. Corrected T1/Q1 in `plumbing-b-2.md` and the
two TSV `cut` fields. `plumbing-a.md`'s `002EB38C..002EB392` is an inclusive range;
the actual LEA is 7 bytes, exclusive end `002EB393`. Baseline converter shims at
`002EB383`, `03664443`, `03664459`, `0198CBDF` are left byte-identical.

## Verification actually run

- `cargo check --release -p skylinevice-arena-host --tests`, cache
  `D:/SkylineVice-wt/r197-u16lanes/target`: exit 0. No Rust tests executed.
- `py -3.12 -B tools/title-startup/tests/frame/test_ps5_camera_cache_cuts.py
  --staged-pe target/bc-camera/retail.exe`: PASS, 4 ELF/baseline-PE whole-instruction
  cuts, 4 converter shims unchanged, 10 Unicorn ABI/branch cases (5 emitter,
  5 actual attached-PE). GPRs, YMMs, RSP, red zone, argument ABI, alignment,
  active/not-active branch polarity and target continuations checked. AVX
  spill/restore and VZEROUPPER explicitly modeled in the emulator hook; all other
  instructions execute in Unicorn. Generated camera call rows also checked G.
- Full `attach_ps5_arena.py` with `--arm-c11-aliases --arm-p2-c11-cont`: exit 0.
- `stage_audit.py target/bc-camera/retail.exe bc-camera armed`: 2,906 retarget
  rows; **0 ELF stock-byte mismatches, 0 unmapped ELF windows, 0 staged-PE patch
  mismatches, 0 overlaps**. Reconstruction SHA256:
  `983dabbc19d0cda0f9b7eebff8cacc9bdf5699d7948720e880c9cfad5d1efa3c`.
- `git diff --check`: passed.
- No title boot, GPU fixture, Cargo test, shared-tree build or IDA write.
- Eight named sites queued in `names/t_f23a86ed.tsv` for the canonical IDA batch.

## Director verification and merge notes

```text
cargo test --release -p skylinevice-arena-host cache_cut_tests
cargo test --release -p skylinevice-arena-host native_mainview
cargo test --release -p skylinevice-arena-host native_geometry::lift
py -3.12 -B tools/title-startup/tests/frame/test_ps5_camera_cache_cuts.py --staged-pe <combined-stage>
```

Then normal full-batch boundary census/stage gate and director-owned boot.
The worker checks do not prove an in-game GPU publication or visible frame.

**hotspot:** `tools/census/md_lift_patterns.py` and generated
`crates/skylinevice-arena-host/src/prim/native_geometry/lift_table.rs`: MD5 worker
also edits them. Keep removal of `002EB080` from RENDERER_CALLS, add MD5, regenerate
once after merge. Do not select one side's whole generated table.
Additively merge the import, append-only export and install call in
`tools/title-startup/installers/abi/attach_ps5_arena.py`, and the eight new symbol
rows in `retail-1.0-symbols.tsv`. New installer file is
`frame/attach_ps5_camera_cache_cuts.py` (includes both set-context and cache cuts).
