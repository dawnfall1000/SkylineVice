# Integrating a worker round, and triaging a boot stop

## Dispatching a round

- Write the shared worker context (base index tree from `git write-tree`, private worktree recipe, patch path pattern, Zword binary ID and pooled IDA rules, no-test rule, latest boot log and first stop) to one file in the scratch dir first, then put "Read <file> first" in EVERY task's `context`. A literal placeholder in `context` reaches the children as-is and they start with no base tree or rules; steering all of them afterwards costs a round of messages.
- Give each site exactly one owning package. Two packages that both fix the same site (e.g. one row-252 package and one wave-2 package on the same view) each merge cleanly and leave two competing paths; the next round has to reconcile them.

## Integrating a finished round (parent only)

- With the patch driver (`scripts/integrate_patches.py`), add the tree the round was dispatched on to its KNOWN base list before applying: workers base on that tree, and a patch whose base is not listed fails as NOBASE even though a per-file replay would succeed.

1. List branches: `git rev-list --count restructure/r21..restructure/<pkg>` for every handoff; compute files touched by more than one branch (`git diff --name-only r21...<pkg>`) before merging so conflicts are expected, not discovered.
2. Tag the tip (`git tag -f pre-rNN-integration`), then merge critical-path branches first with `git merge --no-ff --no-edit -q`, stopping at the first conflict. Resolve by intent: when two workers fixed the same thunk, keep the version that matches the stock instruction actually being replayed (disassemble the site), not the union.
3. Apply each handoff's separate patch with `git apply --check` first, then `git apply --3way`; a patch whose content already arrived through the merge applies to nothing (check `git status` is clean afterwards rather than assuming a double apply).
4. Apply integration lines exactly as listed, with two house rules:
   - New exports in `attach_ps5_arena.py` are APPENDED after the last `names` entry (IAT ordinals of existing exports must not move), even when a handoff says to insert them mid-list.
   - New pipeline providers are registered next to `register_menu_providers` / `startup_terrain_raster::register()` in `startup_output.rs`; a provider that only claims its own pass and stops typed is safe to register before it can draw.
5. Build and test before any boot: `cargo test --locked -p skylinevice-arena-host --lib`, `-p sv-shader --features fxdb --lib`, `sv-vkcore`, `sv-frame`, `sv-effects`; then `NO_BOOT=1 bash target/wk-integ-r21/cycle.sh <label>` (0 byte mismatches, no unresolved armed import). Run long test sets as background jobs; a foreground call is capped at 600 s.
6. When a shared struct gains a field in one branch (e.g. `NativePipeline.call`), every provider written in parallel branches fails to compile at merge; add the neutral value (`call: None`) in each new constructor.
7. Merge the round's census with `tools/census/merge_gates.py --through-round NN` and read the result through `map_gate.py` (shim path list must put the integration worktree first). Keep the pre-merge master outside `target/census/` or the merger ingests it as a shard and double-counts every row.

## Worker tests that fail only after integration

- Unit tests with hand-encoded RDNA words fail when the encoding is wrong but happened to pass on the author's branch. Decode the words before touching the code: write them to a .bin and run `target/wk-r21/debug/disasm.exe <bin>` (or `cargo run -p sv-shader --bin disasm`); opcode numbers are in `crates/sv-shader/src/optab.inc` (SOP2: `s_or_b32` 16, `s_lshl_b32` 30; SOP1 `s_mov_b32` 3). A decode that stops early means the word is not a valid instruction.
- Float tests that compare exact bytes of `a + b - c` must use dyadic values (0.125, 0.25, 0.75); decimal literals like 0.2/0.6 round differently and fail without any code bug.

## Triaging a stop or hang

1. A frozen window with frames still presenting is a worker-thread stall, not progress. Find the stuck thread with a second, noninvasive debugger while the boot's own cdb stays attached: `cdb.exe -pv -p <pid> -c "~~[<tid>]s; r; k 30; .echo ===ALL; ~* k 12; q"`. cdb ships in the WinDbg store package: `Join-Path (Get-AppxPackage Microsoft.WinDbg).InstallLocation 'amd64\cdb.exe'` (WindowsApps cannot be wildcard-listed), or `(Get-Process cdb).Path` while a boot runs. `tools/boot/boot_watchdog.py` does this automatically. Symbolize arena frames with `-y target/wk-r57/release` (the cycle build dir; the integration target dir has no PDB).
2. Read the survey: `site` is a PE RVA (ELF = site - 0x10000; >= 0x10000000 is our thunk area), `returns` words are ELF + 0x400000 and may be null. Disassemble the site and its callers from the ELF with capstone before guessing.
3. When a stop reads a null global slot that a native owner deliberately leaves null, it is a class, not a site: scan the ELF executable segments for every rip-relative reference to that slot family (and to any base the readers subtract, e.g. a descriptor-heap base) and hand the whole list to one worker, who builds one stock-shaped owner that serves every reader. One such scan turned up about 800 readers of 21 default-texture slots that a one-site patch would have hit one boot at a time.
4. When the faulting instruction is inside a function that a native owner already hooks at entry (staged PE shows the `e9` jump), the owner replayed stock: read its admission condition and grep for every caller of the claim/admit function. An admission flag set only from a test fixture never turns on in production, so every call falls through to the stock body and writes the retired console table. Admit from proof the owner can read itself, e.g. two null cells that only the skipped console initializer allocates (sampler table `0E3BECD0` + AGC global table `0E3BF128`, both from `InitializeAgcDeviceState 0851A1C5`, which the PC runtime never runs), and log the claim once.
5. A new stop right after a fix in the same effect/init function is usually that fix letting the init run further (e.g. serving its triple callers lets the lightning-strike init reach its sampler pack). Check the newly reachable tail of that init statically before booting again.
6. The title's own frame-end watchdog (deliberate `mov [0],0` at ELF `0847C55A` after ~30 s of unchanged `0E0E75D0`) is a stall, not a renderer bug until proven: boot with `SKYLINEVICE_HEARTBEAT_WITNESS=12 SKYLINEVICE_HEARTBEAT_DUMP_DIR=<dir>` and read the all-thread minidump (`cdb -z <dmp> -y target/wk-r57/release -c "~*kn 30; q"`). A frame thread inside `NtWriteFile`/`Stderr::lock` means logging to the pooled volume stalled it; keep the stderr relay (`abi/startup_stderr_relay.rs`, pipe + writer thread) enabled, and route rare pre-fault diagnostics through its unqueued `write_now` so a frozen process still shows them.
7. Dispatch the stop worker and the remaining census packages in the same turn, then merge, test, cycle and boot once.

## Build and git hygiene on this machine

- Path crates hash identically in every worktree, so a shared `CARGO_TARGET_DIR` (`target/wk-r57`) silently reuses another worktree's rlibs as fresh. Touch the arena sources before a build that will be staged (stage-gate does), or give a worker its own copy (`cp -a target/wk-r57 target/wk-<name>-ct`; a fresh target dir fails building sdl3-sys).
- Bash scripts must hand native tools (py, cargo, cmake) Windows-form paths: derive the repo root with `pwd -W` and convert `/d/...` args with `cygpath -m`; `/d/SkylineVice/x` reaches Python as `\d\SkylineVice\x`.
- `.git/index.lock` held while no commit runs is usually the desktop app's background `git status -u` polls hanging on the big tree: stop the `git.exe` processes (read-only) and remove the lock, then commit.
- A CMake build dir is bound to the source dir that configured it: building vendored KytyPS5 from main after a worker configured it from a worktree needs a clean build dir (`build-kyty.ps1 ... -SubmoduleCache <worker kyty-src>` for the first configure).
