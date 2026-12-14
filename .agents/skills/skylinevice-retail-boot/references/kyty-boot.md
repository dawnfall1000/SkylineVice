# Booting on the KytyPS5 base

## Launch

- Boot with `tools/boot/run-kyty.ps1` (`-Dump <folder>` or `-Pkg <file>.pkg`, `-Elf`, `-Plan <name>.svkp`, `-Arena <dll>`; discovery adds `-Survey -Discovery -AgcSink ... -TimeoutSeconds 3600`). Run `-DryRun` first after any plan, DLL or Kyty change: it verifies every plan write and import binding without running title code.
- The arena DLL resolves every `sym!` from the plan's sidecar (`<plan>.svsym`), which the launcher exports as `SKYLINEVICE_RUNTIME_SYMBOLS`. Without it the DLL's first lookup fails and the process aborts right after attach.
- An abort right after attach with no message: rerun with `SKYLINEVICE_STDERR_RELAY=0`. The in-memory stderr relay loses the last lines when the process dies.
- Gate the boot on the rebuilt emulator: `find target/kyty/build/kyty_emulator.exe -newer <newest patch>` must print it, otherwise a failed rebuild silently boots the old exe.
- Rebuild with `tools/kyty/build-kyty.ps1 -SkipSubmodules -Glslang D:/SkylineVice/target/kyty/tools/glslang/bin` (the path the existing build dir was configured with; `CMakeCache.txt` `KYTY_GLSLANG_VALIDATOR` shows it).

## Kyty changes

- Every Kyty change is a numbered patch in `tools/kyty/patches/`: edit `third_party/KytyPS5`, then `py -3 tools/kyty/vendor_kyty.py export NNNN-topic <files>`, or `vendor_kyty.py apply <external.patch> --name NNNN-topic` for a worker's patch. A worker dropping a file into `patches/` is not applied. Finish with `vendor_kyty.py check`.
- Patch numbers are global: when a worker branch also adds a patch, steer it to the next free number and to regenerate against pristine + all lower patches before integrating.
- Kyty functions that assume Kyty's own renderer (`g_gpu_resources`) must no-op when it is absent, because SkylineVice owns rendering. The sibling functions in the same file usually already guard; copy their guard.

## Survey under Kyty

- The title is mapped at `0x900000000 + ELF`; the survey learns the title range from Kyty's exported `skylinevice_kyty_title_layout`, found through `kyty_emulator.exe`'s PE export table (the MinGW build has no PDB, so a `module!symbol` expression is unreliable). Check the log for one `SURVEY_KYTY_LAYOUT` line with an address; if every event has `"elf":null`, the survey is treating the emulator as the title, and null sinks and stub returns never fire.
- Never cache the emulator image as the title before attach: until the layout magic `SVKT` is published, report no title range and look again on the next event.
- `stack fail!!! in libKernel.cpp` after a run of survey skips is a discovery artifact (skipped code corrupted a frame and the title's canary check fired); Kyty's `stack_chk_fail` then faults while scanning the stack. Look at the first events, not the last.

## Finding Kyty-vs-AnyPS5 divergences

- Diff the owner log sequences: compare the `.log.err` lines of the last good AnyPS5 boot with the Kyty boot and find the first step that differs (e.g. a camera step missing between two others). The divergence is in the base or in what the title derives from it, not in the owner that later refuses.
- Make owner refusals name the failing condition: an `ensure!` over a conjunction should log each check's result and the compared values, so one boot identifies the cause.
- Host-file metadata is a common cause: the staged `app0` folder links to the dump, and a Windows metadata query on a link describes the link (0 bytes), so the title saw empty files and built null objects. Check file-size/stat results for staged files before suspecting missing HLE.
- Symbolize a fault inside `kyty_emulator.exe` with the lld map `target/kyty/build/kyty_emulator_clang_lld_link.map` (lines are `RVA size align ... symbol`, RVA relative to `0x140000000`); `llvm-symbolizer`/`addr2line` return the wrong nearest symbol for this build.
