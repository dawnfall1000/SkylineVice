# Stock subsystems on the base, and stock reference runs

Use when a stop sits in streaming, memory, file I/O or any subsystem where native code replaced more than the console half, or when you need to know what the unmodified title does past a point.

## Decide the boundary before modelling anything natively

1. Read the stock functions under the stop (Zword first, then pooled IDA for gaps) and split them into CPU logic and console half. The console half is only the import calls and command-buffer records (sceAmpr*, AGC, driver).
2. Sort the console half by subsystem before choosing who serves it. **Memory and streaming I/O are never handed to the base**, even when Kyty implements the imports and even for bring-up: the port exists to escape unified-memory preparation, and moving streamed memory to Kyty's `libAmpr` was rejected by the user as the lazy way out and reverted. For those, the stock CPU logic (allocator, lane methods) runs as title code and a **native provider sits under it at the imports** (our reserved window returned by GetVirtualAddressRanges, commit/decommit for AllocatePaForPrt/UnmapToPrt, our overlapped I/O for ReadFile, completion written the way the title polls it). Kyty's implementation is the ABI reference only and keeps just path resolution and the package file system. For subsystems outside renderer/memory/input (audio, saves, kernel), an import the base implements runs on the base.
   Native GPU consumers stay keyed by the engine object or the title's own address and size.
3. Never re-model a stock CPU allocator or scheduler from live values. Relaxing one admission check per boot hides that the model itself is wrong (stock streaming memory is a buddy allocator with 64 KiB pages, splitting, partial page-range releases and 4 KiB sub-allocation; a one-row-one-block lease model cannot match it).
4. When a native stage replaces a stock initializer, list every CPU table that initializer creates and either create it identically or let the stock init run. Missing tables surface later as the title's own `int 0x41` on first pop (pool count 0, base 0). Allocate them through the title allocator when stock shutdown frees them through the title free.
5. Old traps labelled only by list state ("nonempty deferred work root", "legacy scope flush") mark paths whose console half was never identified. When one fires, read the function under it; do not treat the trap as the diagnosis.

Native consumers that read title memory copy what they need inside the title's own callback (relocation, codec completion, read return). Nothing native dereferences title memory after the title released it.

## Architecture decisions are the orchestrator's

The user does not take boundary or rework decisions ("There are no decisions from me. It's all you."). State the decision and the evidence in one short report, then dispatch; do not park work waiting for approval.

Before deciding, check the option against the project's purpose and AGENTS.md ('Rendering and memory management must stay at the engine boundary, including during bring-up'), not only against which option makes today's stops disappear. A wrong native model is fixed by correcting the model at the right primitive; it is never a reason to give the subsystem to the base. When an older scope note in memory seems to permit the easier path, AGENTS.md and the purpose win.

To find the right primitive for a class the title calls through a vtable: read the vtable slots from the ELF relocations (`DT_RELA`, `R_X86_64_RELATIVE` entries whose offset falls in the vtable; the IDA database shows zeros there), name the methods, and cut under them at the imports they call. A 'lane' or 'device' object that looked like something to replace is often a plain title struct whose methods are stock CPU code.

When a rework goes the wrong way, keep its correct parts: revert the merge on the integration branch with `git revert`, leave the worker branch intact, tell the worker not to merge the integration branch (it carries the revert), and brief the corrected provider on top. To integrate the corrected branch, `git revert` the revert commit first and then merge; merging directly conflicts against the reverted tree. When the branch touched `tools/kyty/bridge` or a Kyty patch, rebuild Kyty (`tools/kyty/build-kyty.ps1 -SkipSubmodules -Glslang ...`) before the boot: the stage gate and plan export pass without it, and the boot then fails inside the unbuilt bridge.

## Stock reference run with scripted input

Stock Kyty ignores `SV_INPUT_SCRIPT` (that is sv-input). Its keyboard map has `J` = Cross.

- Run `tools/boot/run-kyty.ps1 -Prefix <p> -Stock -TimeoutSeconds N -Trace <dir> -TraceChannels probe -TraceProbes <file>`.
- In parallel, a PowerShell loop: find the `kyty_emulator` process with a main window, `SetForegroundWindow`, then `keybd_event(0x4A, 0x24, 0)` / `keybd_event(0x4A, 0x24, 2)` every 3 s from 10 s.
- Screenshots: `tools/boot/capture-window.ps1 -ProcessName kyty_emulator -OutPath <png>` at fixed times; look at the PNG yourself.
- Probe the entries of the functions in question (first instruction of 5+ bytes after the prologue) with `chain`, and compare call chains and argument values with our build.
- Never run a stock boot and a bridge boot at the same time: both use `target/kyty-run`.

A stock crash at ELF `08BD3A40` (`mov dword [0], 0x4D8BD421`) is the title's own frame-watchdog abort, not a base fault. Stock Kyty reaches the loading-screen artwork and then dies there, so there is no stock reference for anything after loading.

## Probe loops

- Stop conditions must match a hit record (`"k":"probe","name":"x"`), not the name alone: the `probe.status ... installed` line carries the same name.
- A probe is refused when a known branch lands inside the bytes it would overwrite; move it to a neighbouring instruction instead of rerunning.
- For an intermittent stop, load the probe for it in every boot of the batch; a run without the probe yields a fault context and no call chain.
- An obfuscated stack string (bytes plus a descending counter, e.g. `+12, +11, ...`) is usually a resource path; decode it from the ELF to learn what the function loads.
