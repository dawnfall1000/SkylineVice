# Unattended boots: scripted input, stuck processes, saves, self-describing refusals

Drive input yourself; never ask the user to press buttons for a diagnostic boot. For hangs, title asserts and intermittent crashes see `references/hangs-and-intermittent-crashes.md`.

## Scripted input

- Export `SV_INPUT_SCRIPT=D:/SkylineVice/tools/boot/input-advance-landing.txt` before `run-kyty.ps1`. The env var is inherited by the title; `crates/sv-input/src/script.rs` parses it.
- Grammar: time is ms from the first pad read. Lines: `<ms> <button> [hold_ms]`, `<start> repeat <every_ms> <count> <button> [hold_ms]`, `stick left|right <x> <y> <start> <duration>`. Buttons: cross circle square triangle options touchpad l1 r1 l2 r2 l3 r3 up down left right, joined with `+`. `#` starts a comment.
- `input-advance-landing.txt` presses cross every 2 s from 6 s (8 times). It gets past the narration landing screen and through the 450-frame intro movie; 150-180 s of boot time covers that stretch.
- Reusable runners: `target/r120-run.sh <prefix> [branch-to-merge] "<cargo test filters>"` (merge, gate, tests, plan export with automatic `--accept-unmapped` collection, scripted boot, result summary) and `target/boot-only.sh <prefix> <existing-plan-prefix>` (boot only; staged plans in `target/kyty-plan/` let an older build be re-booted without rebuilding). Both live in gitignored `target/`; recreate from this description if missing. The terminal tool refuses `&` in a foreground command: put backgrounded helpers (PNG trigger timers) inside the script file.

## Stuck kyty_emulator processes

- Symptom: a `kyty_emulator` that reports `HasExited`, has one thread, cannot be killed (`Stop-Process`/`taskkill` fail), and still holds ~12 GB commit. A few of them exhaust commit and the next boot dies at startup with `heap slab ... rejected`.
- Cause: an exit path that ends in `ExitProcess` on the render thread runs the arena DLL's thread-local destructors, which call Vulkan; the driver waits for its own already-killed threads. A process already in exit refuses `TerminateProcess`.
- Clear them without a reboot: `powershell -ExecutionPolicy Bypass -File tools/boot/reap-kyty-zombies.ps1` (terminates the one remaining thread, which lets the process finish).
- Confirm the cause before blaming anything else: `cdb -pv -p <pid> -c "~*kn 40; q"` shows `LdrShutdownProcess -> <arena> -> nvoglv64 -> WaitForMultipleObjects`.
- Kyty patch `0010-fatal-exit-terminates-process` makes the fatal-report path call `TerminateProcess` on itself. Guest `exit` and Kyty's `quick_exit` calls still end in `ExitProcess` and can hang the same way if they run on the render thread.
- After every crash boot, check that no `kyty_emulator` is left and report it; do not leave leaked processes for the user to find.

## Kyty patches

Edit the vendored tree, then `py -3.12 tools/kyty/vendor_kyty.py export <NNNN-name> <kyty-relative files>` and `... check`; rebuild with `pwsh tools/kyty/build-kyty.ps1 -SkipSubmodules -Glslang D:/SkylineVice/target/kyty/tools/glslang/bin/glslang.exe` (without `-Glslang` the build stops with 'glslang not found').

## Saves

- Kyty keeps saves as plain folders: `target/kyty-run/_SaveData/<TITLE>/<DIRNAME>/` with its own `sce_sys/param.bin` (1328-byte param struct) and `sce_sys/blocks.bin` (u64); memory saves live in `<TITLE>/sce_sdmemory/<user>/` with `param.bin` beside `memory.dat`. It never reads `param.sfo`.
- `py -3.12 -I tools/boot/install-decrypted-save.py <decrypted dir> D:/SkylineVice/target/kyty-run PPSA38500 <DIRNAME>` installs one decrypted save folder and derives both metadata files from `param.sfo`.
- A GarlicSaves decrypt returns each story save decoded (`JSAV`) plus `chives.dat`, which wraps the file as the game stores it (`SLAYER1\0`, u32, u32 name length, name, u64 size, then the `ASAV` container). Install the container, not the decoded file; the installer does this when `chives.dat` is present.
- Encrypted `sdimg_*` images cannot be opened offline. Decrypt through the GarlicSaves API device-authorization flow (the user approves a link; never handle their password): `POST /api/v1/device/code`, poll `/api/v1/device/token`, then `POST /api/v1/jobs` with `operation=decrypt` and the image alone (no `.bin` companion needed for PS5), fetch `/api/v1/jobs/<id>/result`. Keep the issued key outside the repo and never print it.
- An installed profile-settings save changes the boot path (settings are applied at startup), so a stop that moves after installing saves is expected. Keep the previous `_SaveData` as a sibling backup to switch between save sets.
- Files the user dumped or produced themselves are theirs: handle downloads in a scratch folder without describing the user's own data as untrusted.

## Stale git lock

A 0-byte `.git/index.lock` with no git process alive and a clean tree is stale: remove it and rerun. Run scripts should wait briefly, then remove it, not abort; a merge or commit that silently fails on the lock boots old code.

## Self-describing refusals

When one of our own refusals fires with too little detail, extend the refusal message to print the live objects (list nodes, vptrs, vtable slots, distinct callback/class pairs) rather than trying to catch the state with an svtrace probe. The refusing code already holds the state; probes at nearby sites often run before the state exists or on a frame that never reaches them (scheduler pre-checks run before the function they guard). Print distinct (callback, class) pairs for long lists, not the first N nodes, so one boot yields the complete set.
