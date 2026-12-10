# Executing base

SkylineVice replaces the following subsystems at the engine boundary: the **renderer** (resources, descriptors, views, command spans, shader/state, GPU memory) and **input** (native SDL3, `crates/sv-input`: Pad and UserService calls rewritten in the engine). Streamed memory and its I/O run as stock title code over a native libSceAmpr provider (`crates/sv-stream-bridge/src/ampr_provider.rs`). Title audio keeps the engine graph/mixer but redirects its output, AJM, ACM, AvPlayer and Voice imports to the native Rust `sv-audio` owner over SDL3. The retired Kyty audio layer is removed; see [native audio architecture](../engine/audio-native/README.md) and [downstream API migration](../engine/audio-native/api-migration.md). Everything else runs through the executing base, which provides the console OS surface (kernel, threads, files, libc, save data, system services).

## Base: KytyPS5

- KytyPS5 (github KytyPS5/KytyPS5) is vendored at `third_party/KytyPS5`, pinned `d3e3251`, plus the patch stack `tools/kyty/patches/0001..0013` (see [tools/kyty/README.md](../../tools/kyty/README.md)). The switch from AnyPS5 landed on 2026-12-07.
- Kyty maps and relocates the original retail ELF as guest x86-64 and LLE-loads the title's own PRXs; its HLE serves the system libraries. Before title code runs, the bridge (`tools/kyty/bridge`) applies the attach plan and loads `skylinevice_arena.dll`, which owns the window, swapchain, pad input and native title audio. The base still provides guest pthread/TLS and file/mount services to audio workers; these are not a second audio provider.
- Licensing is irrelevant for this private educational project; the pinned sources may be used and modified freely.
- Rule: generic HLE gaps are fixed as generic Kyty patches; SkylineVice hooks stay under `SKYLINEVICE_KYTY_BRIDGE` (see the Kyty README for the split).

## The attach plan and the stock PE

`tools/title-startup/installers/abi/attach_ps5_arena.py` patches engine ranges of a stock converted PE and adds the Rust DLL imports; `tools/kyty/export_kyty_plan.py` turns the attached PE into a load-base-independent `.svkp` plan that the bridge applies to the ELF mapped by Kyty. The stock PE (`target/ps5-boot-current/retail.exe`) is therefore still an input.

**The only remaining use of AnyPS5** is regenerating that stock PE: the pinned relinker (`external/AnyPS5`, submodule; recipe in the history doc [ps5-boot-architecture.md](../history/ps5-boot-architecture.md#reproduce-the-converted-image)) converts the ELF to a PE. AnyPS5 is not an execution base, provides no runtime service, and nothing of it is booted. A Kyty-native ELF-to-plan path would remove this dependency; it does not exist yet.

## Boundary

- The AGC, AgcDriver, VideoOut and Ampr imports the title uses are served by Kyty HLE or trapped by the bridge (`agc.cpp`/`videoOut.cpp` GPU entry points trap under the bridge) and replaced where the engine owns the operation. The historical import inventory of the switch audit was `target/wk-r71-kytybound/{boundary.tsv,kyty-execution.md}` (730 function imports, of which 475 real, 42 stub, 213 missing in Kyty at the pinned revision; later patches 0001, 0002, 0004 added HLE for many). Treat those counts as the audit baseline, not the present state.
- Compare names, NIDs and semantics against Kyty's `symbolDatabase.cpp` (`libSce` normalization); flag disagreements instead of choosing.
- Native replacements that exist today are listed in [AGENTS.md](../../AGENTS.md) and [PROGRESS.md](../../PROGRESS.md); the rules for renderer cuts are in [renderer-cut-rework.md](renderer-cut-rework.md).
