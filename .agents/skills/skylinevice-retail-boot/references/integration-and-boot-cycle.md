# Integration round and boot cycle

The parent's loop once workers report. Always-on rules are in SKILL.md; this is the procedure and its pitfalls.

## 1. Merge

- Merge finished worker branches as soon as a batch lands. Unmerged branches are not progress and cannot be booted.
- Merge order: critical-path owners first, then tooling and probe branches, then sv-shader, then off-menu work. Run `git merge --no-ff --no-edit -q restructure/X` in a loop, aborting on the first conflict and listing the files. The loop must `break` (not just `echo CONFLICT`) on failure: later merges refuse on the unresolved index and the test step then compiles conflict markers (`encountered diff marker`). Two branches that each add fields to one struct (e.g. `EnabledShaderFeatures`) conflict as adjacent hunks; keep both sides.
- `D:/SkylineVice/.git/index.lock` is shared by every `worktree add` and the main tree. If a commit there fails on it, list git processes (`Get-CimInstance Win32_Process -Filter 'Name="git.exe"'` shows command lines; `worktree add` legitimately spawns `git reset --hard` in the NEW worktree). Remove the lock only when no git process runs and its mtime stays unchanged; worktree indexes are separate and unaffected.
- Resolve conflicts by intent. Two workers fixing the same thunk keep the variant with the correct operand width; for example, reloading AX for a 16-bit store needs `66 8b 05`, not `0f b7 05`. A module-list conflict keeps both lines.
- Apply each worker's `.patch` and integration lines from its handoff section. Before applying a patch, check whether its commit is already on a branch you merged: `git apply --check` then reports `already exists`, and `--3way` on an already-merged patch can apply hunks a second time.

## 2. Gate the build

- Run `cargo test --locked` for arena-host lib, sv-shader (`--features fxdb --lib`), sv-frame, sv-effects and sv-vkcore. Keep each log under `target/wk-integ-r21/tests/rNN/`. A 600 s foreground cap can cut the sequence; run long batches in the background with notify.
- Workers and integration share `CARGO_TARGET_DIR=G:/sv-target-workers`; cargo does not separate artifacts by worktree path, so a sibling worktree's build leaves stale rlibs (missing new modules, old signatures, E0308 in files the branch never touched). Before every integration test run: `find crates -name lib.rs -path '*/src/lib.rs' -exec touch {} +`.
- Worker unit tests were never run by the worker, so when one fails at integration, check the test input before the code.
  - Decode hand-written instruction words with the crate's own disassembler: write the words to a `.bin`, then run `target/wk-r21/debug/disasm.exe file.bin`. A mis-encoded SOP2 opcode decodes as a different instruction and makes the analysis refuse. The real op numbers are in `crates/sv-shader/src/optab.inc`.
  - Float expectations built from non-dyadic constants are not exact in f32. Use 0.125, 0.25, 0.75 and similar values.
- Read every new refusal and every installer replay in the merged diff before booting; both classes passed `cargo check`, the stage audit and unit tests and still stopped the title at once:
  - A replay of stock instructions placed after a replaced interval must re-establish every register the stock code loaded INSIDE that interval and the continuation still uses (a lock pointer in a callee-saved register such as `r14`). Disassemble the replaced interval for `lea/mov <reg>` and diff against the replay's inputs.
  - A refusal must test the state its message claims. `Recording::dynamic_rendering` is a capability flag that the frame recorder always sets, not "a rendering scope is open" (native passes open and close their scope inside one call); a check on it refuses every call on that recording. When you find one misread field, `rg` every other use of it and fix the class in the same batch.
- Run `NO_BOOT=1 bash target/wk-integ-r21/cycle.sh LABEL`. It must report 0 ELF stock-byte mismatches, 0 staged-PE patch mismatches and no unresolved armed import.
- Run CPU `lower_all` over the r43 manifest and pass `--report` explicitly. Otherwise the report lands in the worktree's own `target/shader-cache/lower-report.tsv` and has to be moved. Compare against the previous report for zero regressions.

## 3. Boot

- The gate for a boot is step 2. Do not hold it for a refreshed census or a complete probe plan; the user wants the menu as fast as possible.
- Launch two background processes with notify:
  - the boot driver: `r25-witness-boot.ps1 -Batch NAME`, or `r53-w1-boot.ps1 -Prefix P -Only PROFILE` for the multi-profile witness plan, after `-PrepareOnly`;
  - the watchdog: `py -3.12 -B tools/boot/boot_watchdog.py --batch NAME --stall 75 --kill`.
- Check the first owner lines within minutes, for example the published-slot counts, rather than waiting for the end.
- Use a fresh `-Batch` name per boot, because the runner refuses an existing stage directory.
- Validated boot (after any batch that adds native world passes): `SKYLINEVICE_VK_VALIDATION=1 VK_ADD_LAYER_PATH='D:\VulkanSDK\1.4.363.1\Bin' BOOT_SECS=600 bash tools/boot/integrate-boot.sh <prefix> "" ""` from `G:/sv-wt/integ`, then histogram `grep -a -o 'VUID-[A-Za-z0-9_-]*' <log> | sort | uniq -c | sort -rn` and brief one worker per VUID class. `boot-only.sh` with an older plan produced no log at all; use `integrate-boot.sh`. When a class persists although the worker's owner check never fired, find the creating sites by usage (e.g. every `UNIFORM_BUFFER`-only `OwnedBuffer` creation) instead of the write site that was guarded.

## 4. Read a stop

- Address spaces:
  - survey `site` is a PE RVA, so ELF = site − 0x10000;
  - survey `returns` and `callback` words are ELF + 0x400000;
  - a PE RVA of 0x10000000 or more is inside the installer thunk area.
  - Convert before writing any address into the knowledge documents or IDA queues.
- A frozen window while frames keep presenting is a worker hang or a debugger-held fault. Neither frame counts nor growing logs mean progress.
- To see a live hang, attach noninvasively beside the boot's own cdb and dump the stacks: `cdb -pv -p PID -c "~~[TID]s; r; k 30; ~* k 12; q"`. The cdb path is that of the running cdb process (WinDbg Store package).
- A self-deadlock in our Rust shows as `WaitOnAddress` under a `skylinevice_arena` frame. Check `match <expr that returns a MutexGuard> {` first: the guard lives to the end of the match, and an arm that locks again deadlocks the thread. Bind the lookup result to a local before the match. In edition 2024, `if let` scrutinee temporaries drop before the following statement, so that form is safe.
- Kill a title only by PID (`taskkill /F /PID n`). The stop goes to one worker as a class: scan the ELF for every reference to the faulting global or callee and serve every caller through one owner. Dispatch the open census items to other workers in the same turn.

## 5. Watchdog notes

- `tasklist` prints in the console OEM code page, which is German on this machine. Decode it with `encoding="oem", errors="replace"`.
- Survey `returns` arrays contain nulls, so skip non-string entries.
- A startup-worker line is any `tid=` line that is not a frame line (FrameGeneration, presented image, began Vulkan frame). Stall = no such line for `--stall` seconds while the process is alive.
