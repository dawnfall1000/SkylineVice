# KytyPS5 base

SkylineVice executes the PS5 retail title under a vendored KytyPS5 instead of the AnyPS5
PE conversion. Kyty maps and relocates the original ELF, LLE-loads the title's own PRXs
(`/app0/sce_module/libc.prx`, `libSceNpCppWebApi.prx`, original SELF files) and serves the
system libraries from its HLE. Before title code runs, the bridge applies the SkylineVice
attach plan and loads `skylinevice_arena.dll`, which keeps its engine-level renderer and
input replacements and owns the window, swapchain and pad input through SDL3.

| Path | Role |
|---|---|
| `third_party/KytyPS5/` | upstream `d3e3251` (`PINNED`) + `tools/kyty/patches/*.patch` |
| `tools/kyty/patches/` | every Kyty change, Kyty-root relative, applied in name order |
| `tools/kyty/bridge/` | `sv_kyty_bridge.{h,cpp}`: plan loader/applier, dry-run, host exports for the DLL |
| `tools/kyty/export_kyty_plan.py` | attached PE -> `.svkp` plan (checked writes, relinker spans, TLS lowerings, arena imports) |
| `tools/kyty/verify_kyty_plan.py` | offline `simulate` and dry-run `dump` verification |
| `tools/kyty/build-kyty.ps1` | Windows build (clang-cl, Ninja) with the bridge |
| `tools/kyty/vendor_kyty.py` | `check` the vendored tree, `export` a patch, `apply` an external patch |
| `tools/boot/run-kyty.ps1` | launch (or `-DryRun`) the title under Kyty (`-Dump` folder or `-Pkg` package); optional cdb survey; `-Stock` and `-Trace*` (svtrace) |
| `tools/kyty/svtrace_agc_table.py`, `svtrace_regnames.py` | regenerate the svtrace AGC import table and register/opcode names |
| `crates/sv-pkgfs` | package reader (C ABI `sv_pkgfs.h`) linked by the Kyty build for `--pkg` |

Plans with `skylinevice_ampr_*` imports (r152 native libSceAmpr provider) get the main ELF's GOT slots of
those 23 NIDs rebound to the bridge trap `SvKytyAmprTrap`; the provider reaches Kyty only through the bridge
accessors `skylinevice_apr_file_size_nid_no_patch`, `skylinevice_open_registered_apr_backing_range_nid_no_patch`,
`skylinevice_read_apr_file_nid_no_patch` and `__error` (see [AMPR memory](../../docs/ps5-ampr-memory.md)).
Rebuild Kyty with the updated bridge before booting such a plan.

Plans with native Pad or UserService cuts require the arena's `sv_input_bind_kyty_users`
export. Rebuild Kyty and restage the arena together; see the [input ABI](../../docs/input-native-abi.md).

## Patch series

1. `0001-kyty-core-hle-gaps` — core HLE gaps (29 NIDs; worker wk-r72-kyty-core).
2. `0002-kyty-net-hle-gaps` — net/NP HLE gaps (12 modules; worker wk-r72-kyty-net).
3. `0003-skylinevice-bridge-hooks` — bridge call sites, all under `SKYLINEVICE_KYTY_BRIDGE`:
   `runtimeLinker.cpp` (map size, attach after `RelocateAll`), `emulator.cpp` (park the host
   main thread), `agc.cpp` (no window/VideoOut/GPU; GPU entry points trap), `videoOut.cpp`
   (trap), `libAmpr.cpp` (APR host-file accessor), `CMakeLists.txt` (`SKYLINEVICE_KYTY_BRIDGE_DIR`).
4. `0004-libc-prx-kernel-imports` — the 7 libkernel/LibcInternal imports of the title's
   libc.prx: `sceKernelInternalMemoryGetModuleSegmentInfo`, `sceKernelMlock`, `sceKernelChmod`,
   `signal` (wired into Kyty's guest signal dispatch table), `getrusage`,
   `sceLibcInternalBacktraceForGame` (`sceKernelUtimes` came with 0001).
5. `0005-win32-follow-file-reparse-metadata` — Win32 stat/size follow staged symlinks.
6. `0006-invalidate-without-kyty-renderer` — `InvalidateMemory` is a no-op without a Kyty renderer.
7. `0007-pkg-app0-mount` — `/app0` from a game package in place, no extraction:
   `common/archive.cpp` gains a `.pkg` archive backend over the sv-pkgfs C ABI
   (`crates/sv-pkgfs/include/sv_pkgfs.h`, under `SKYLINEVICE_PKGFS`; CMake
   `SKYLINEVICE_PKGFS_INCLUDE`/`SKYLINEVICE_PKGFS_LIB`), so every `Common::File` user
   (FileSystem open/stat/getdents, APR, the ELF/PRX loaders, param.sfo) reads package members
   through `pkg.pkg!/member` paths. The optional `SKYLINEVICE_PKGFS_INDEX` names the `.svidx`
   sidecar (run-kyty defaults it to `target/pkgfs-cache/<pkg>.svidx`). Failed member reads
   (encrypted CNT entries, unsupported codec) are logged once and return a short read.
   `archive.h` adds `GetArchiveMemberHostRange` (a member stored raw and contiguous: the host
   archive and the absolute byte range), used by the bridge export
   `skylinevice_open_registered_apr_backing_range_nid_no_patch`. `main.cpp`: `--pkg <file>` (or
   `SKYLINEVICE_PKG`); a `--game` folder/ELF becomes the overlay. `kernel/fileSystem.cpp`: mounts
   take an overlay folder whose files shadow the package (directory listings are merged);
   `/hostapp` mounts the overlay.

8. `0008-svtrace` — the svtrace ground-truth tracer ([design](../../docs/kyty-trace.md)): `src/trace/*`
   (core, AGC import layer, GPU layer, guest probes), the call sites in `src/libs/agc.cpp`,
   `libAgcDriver.cpp`, `libVideoOut.cpp` (imports registered through `SVTRACE_LIB_FUNC`),
   `src/loader/runtimeLinker.cpp` (module table), `src/graphics/**` (GPU layer),
   `tests/SvTraceTests.cpp` and `CMakeLists.txt` (`trace/` sources, `svtrace_tests`). Inert unless
   `KYTY_SVTRACE` is set: the imports then register the plain HLE functions.

Accept a new Kyty-root-relative patch (HLE gap workers):

    py -3 tools/kyty/vendor_kyty.py apply path/to/kyty-xyz.patch      # applies + records
    # equivalent: git apply --directory=third_party/KytyPS5 path/to/kyty-xyz.patch
    py -3 tools/kyty/vendor_kyty.py check                              # tree == pristine + series

Regenerate a patch from the vendored tree (all files it touches, Kyty-root relative):

    py -3 tools/kyty/vendor_kyty.py export 0008-svtrace <file>...

## svtrace (ground-truth tracer)

Design, event schema and file layout: [docs/kyty-trace.md](../../docs/kyty-trace.md).

    # stock Kyty (own renderer, no plan/arena), capture 2 frames at flip 600
    pwsh tools/boot/run-kyty.ps1 -Prefix stock -Stock -Trace target/svtrace/stock -TraceAt 600 -TimeoutSeconds 300
    # SkylineVice run (bridge + arena), same tracer, capture on demand
    pwsh tools/boot/run-kyty.ps1 -Prefix sv -Trace target/svtrace/sv
    Add-Content target/svtrace/sv/control 'capture 2'

| run-kyty | Variable | Meaning |
|---|---|---|
| `-Trace <dir>` | `KYTY_SVTRACE` | output directory; unset: tracer off (imports are not even wrapped) |
| `-TraceChannels` | `KYTY_SVTRACE_CHANNELS` | `agc,gpu,probe,res,shader,image` or `all` (default `agc,gpu,probe,res`) |
| `-TraceFrames` | `KYTY_SVTRACE_FRAMES` | frames per capture (default 2) |
| `-TraceAt` | `KYTY_SVTRACE_AT` | flip indices that start a capture (the core counts flips from 0) |
| `-TraceProbes` | `KYTY_SVTRACE_PROBES` | probe spec file |
| (always) | `KYTY_SVTRACE_MODE`, `_ELF_SHA256`, `_SV_COMMIT`, `_KYTY_PINNED` | meta.json identity |

Control file `<dir>/control`, one command per line, taken at every flip and once per second:
`capture [frames]`, `stop`, `mark <text>`, `probes reload`, `probe on|off <name>`. A capture
requested while the title flips starts at the next flip; when no flip happened for 2 s it starts
immediately as `cap-NNN-noflipF` and counts one frame per second. Outputs: `cap-NNN-flipF/`
(`events.jsonl`, `meta.json`), `session.jsonl` (resource, shader and VideoOut registrations made
outside captures, channels `res`/`shader`), `probes.jsonl` (probes with `when=always`, marks
outside captures), `shaders/<fnv1a64>.bin` (channel `shader`). Events carry a global `seq`; an
`agc.call` reserves its seq when the call starts and is written when it returns, so sort by
`seq` (files are in commit order).

Unit tests (standalone, no title): `pwsh tools/kyty/build-kyty.ps1 ... -Targets svtrace_tests`, then
`<build>/svtrace_tests.exe`.

## Runtime contract

Configure `SKYLINEVICE_DUMP` and export the plan for the matching unwrapped ELF;
see [title dump and hook symbols](../../docs/title-symbols.md). The bridge loads
the `.svsym` sidecar beside the selected `.svkp` before it binds the DLL.

Environment read by the bridge (`sv_kyty_bridge.h`): `SKYLINEVICE_KYTY_PLAN` (enables it),
`SKYLINEVICE_KYTY_ARENA`, `SKYLINEVICE_KYTY_DRY_RUN=1`, `SKYLINEVICE_KYTY_DUMP`,
`SKYLINEVICE_KYTY_PRESENTER=kyty` (diagnostic). Without a plan Kyty is upstream behaviour.

`pe_base = kyty base_vaddr - 0x10000`; `.svboot`/`.svtext` are copied to `pe_base + RVA`
inside Kyty's program mapping, so every RIP-relative edge is the one the attachment verified.
The DLL reaches console services through `sv_core::startup_core_win32::provider_export`,
which falls back to `skylinevice_kyty_provider_export` (Kyty HLE NIDs and bridge
implementations of the AnyPS5 host bridges) and `title_image` for the image span.
