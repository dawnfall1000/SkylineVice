# Executing base

SkylineVice replaces only two subsystems at the engine boundary: the **renderer** (resources, descriptors, views, command spans, shader/state, GPU memory) and **input** (native SDL3, `crates/sv-input`: Pad and UserService calls rewritten in the engine, PE tail thunks to `sv_input_*`). Everything else runs through an executing base that provides the console OS surface (kernel, threads, files, libc, audio, system services).

## Current and target base

- **Today:** AnyPS5 (`external/AnyPS5`) relinks the ELF to a Windows PE. `tools/title-startup/installers/abi/attach_ps5_arena.py` patches engine ranges and adds the Rust DLL imports.
- **Target:** KytyPS5 (github KytyPS5/KytyPS5), vendored at `third_party/KytyPS5`, pinned `d3e3251`. The switch is in progress and has not landed in this tree; the vendored source is not present yet. Kyty runs the ELF as guest x86-64 inside the emulator process instead of a relinked PE.
- Licensing is irrelevant for this private educational project; the pinned sources may be used and modified freely.

## Boundary inventory

`target/wk-r71-kytybound/boundary.tsv` and `kyty-execution.md` (static audit, no build or boot):

- 730 distinct function imports across 51 ELF modules, plus 6 non-function imports.
- Kyty status: **475 real, 42 stub, 213 missing**. The largest gaps are stock `libc` and the C++ Web API. `missing` means no HLE registration, not that no guest PRX exports it.
- 24 rows have a verified native engine scope (11 Pad, 4 UserService, display probe/close, renderer device setup, startup AMPR owner). Other AGC/AgcDriver, VideoOut and AMPR imports are not established as replaced per import.
- Kyty's VideoOut census lacks `sceVideoOutClearFlipMaster` and `sceVideoOutSetGlobalBlendSpace`.

Compare NID and library using the `libSce` normalization in Kyty's `symbolDatabase.cpp`. Flag disagreements between the bases rather than choosing one.
