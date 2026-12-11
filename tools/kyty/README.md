# KytyPS5 base

SkylineVice executes the PS5 retail title under a vendored KytyPS5 (the executing base since 2026-12-07;
AnyPS5 is only used to regenerate the stock PE the attach plan is exported from). Kyty maps and relocates the original ELF, LLE-loads the title's own PRXs
(`/app0/sce_module/libc.prx`, `libSceNpCppWebApi.prx`, original SELF files) and serves the
system libraries from its HLE. Before title code runs, the bridge applies the SkylineVice
attach plan and loads `skylinevice_arena.dll`, which keeps its engine-level renderer and
input replacements and owns the window, swapchain and pad input through SDL3. Native title audio (engine-native PCL / `sv-audio` over SDL3) also belongs to the arena; Kyty supplies guest TLS/threads and files, not the removed audio provider. See [architecture](../../docs/engine/audio-native/README.md) and [verified API/config migration](../../docs/engine/audio-native/api-migration.md).

| Path | Role |
|---|---|
| `third_party/KytyPS5/` | upstream `d3e3251` (`PINNED`) + `tools/kyty/patches/*.patch` (0001-0014) |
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
`skylinevice_read_apr_file_nid_no_patch` and `__error` (see [AMPR memory](../../docs/engine/ps5-ampr-memory.md)).
Rebuild Kyty with the updated bridge before booting such a plan.

Plans with native Pad or UserService cuts require the arena's `sv_input_bind_kyty_users`
export. Rebuild Kyty and restage the arena together; see the [input ABI](../../docs/howto/input-native-abi.md).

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

8. `0008-svtrace` — the svtrace ground-truth tracer ([design](../../docs/howto/kyty-trace.md)): `src/trace/*`
   (core, AGC import layer, GPU layer, guest probes), the call sites in `src/libs/agc.cpp`,
   `libAgcDriver.cpp`, `libVideoOut.cpp` (imports registered through `SVTRACE_LIB_FUNC`),
   `src/loader/runtimeLinker.cpp` (module table), `src/graphics/**` (GPU layer),
   `tests/SvTraceTests.cpp` and `CMakeLists.txt` (`trace/` sources, `svtrace_tests`). Inert unless
   `KYTY_SVTRACE` is set: the imports then register the plain HLE functions.

9. `0009-native-input-user-login` — `libs/libUserService.cpp`: `IsPlayerLoggedIn` asks
   `SkylineVice::Kyty::NativeInputLoginState(player, &logged_in)` (bridge export, under
   `SKYLINEVICE_KYTY_BRIDGE`) and uses native port occupancy when the attached plan has native Pad/UserService
   cuts; otherwise the stock controller path. Kyty keeps user identity (`Config::GetPlayerUserId`), see the
   [input ABI](../../docs/howto/input-native-abi.md).
10. `0010-fatal-exit-terminates-process` — `common/assert.cpp`: a fatal `DbgReport` flushes svtrace
   (`SvTrace::Flush()`) and calls `TerminateProcess(GetCurrentProcess(), 321)` before the `std::_Exit(321)`
   fallback. `_Exit` ends in `ExitProcess`, which runs DLL detach and thread-local destructors; a destructor
   calling into the graphics driver then waits forever and the process can neither finish nor be killed.
   Includes `trace/svtrace.h` unconditionally, so it depends on 0008.
   The unhandled-host-exception report (`loader/runtimeLinker.cpp`, `KytyExceptionHandler`) also prints, after the
   existing register/code/stack lines, for use-after-free diagnosis: the `stack:` dump is 0x60 qwords;
   `ret-candidates: <ELF VAs>` lists every stack qword in `0x900000000..0x910200000` minus `0x900000000` as 8-digit hex;
   per register (rax rbx rcx rdx rsi rdi rbp r8..r15) holding a readable user address (`IsReadableRange`, VirtualQuery
   based, so the reporter cannot fault) a block `mem <reg>=<value>:` (0x40 bytes before to 0xC0 after, 8 qwords per line,
   address prefix, duplicates of an already printed 16-byte-aligned window skipped) and `page <reg> @<value & ~0x3FFF>:`
   (first 0x40 bytes of its 16 KiB page, where the title's slab allocator keeps its header).
11. `0011-native-audio-consumers` — redirects all 61 title audio imports to the native Rust owner, provides explicit lifecycle/guest-worker hooks, migrates launcher preview to FFmpeg and removes base audio registrations.
12. `0012-remove-retired-audio` — deletes the retired sources, internal tests/targets, audio-only dependencies, configuration and CI references. Keeps SDL3 and FFmpeg for live consumers; see [removal verification](../../docs/engine/audio-native/removal-status.md).
13. `0013-audio-qa-build-support` — standalone fixture/launcher no-session trace support and save-data fixture ABI repair, plus the fixed IR payload budget across Debug/Release builds; no production audio-algorithm replacement.
14. `0014-svtrace-hle` — svtrace channel `hle`, the HLE import-call tracer: `src/trace/svtraceHle.{h,cpp}`
   (per-import JIT thunks, entry/exit stubs, per-thread rings and shadow stacks, `hle-<seq>.json` dumps,
   `control-hle` thread), `loader/runtimeLinker.cpp` (`RelocateRecord` binds resolved HLE function imports
   through `SvTrace::Hle::Wrap` when the channel is on), `trace/svtrace.h` (`Channel::Hle`),
   `trace/svtraceControl.cpp`/`svtraceInternal.h` (`hle` channel name, `hle-dump` control verb),
   `trace/svtraceStack.cpp` (chains see through the exit stub), `common/assert.cpp` (fatal dump before the
   flush), `CMakeLists.txt` and `tests/SvTraceTests.cpp` (`SvTraceHle.*`). Depends on 0008 and 0010. Off
   unless `KYTY_SVTRACE_CHANNELS` names `hle`: nothing is wrapped. The bridge's dry-run import census
   unwraps the thunks (`SvTrace::Hle::Unwrap`).

Native audio uses the matching arena DLL and attach plan. A no-plan executable from this patched tree no longer provides title audio; preserve a separate pristine executable for historical comparison. Native AvPlayer requires staged FFmpeg 7.x shared DLLs; see [migration/deployment](../../docs/engine/audio-native/migration-status.md).

### Which patches are generic and which are SkylineVice

| Class | Patches | Rule |
|---|---|---|
| Generic HLE/platform fixes (candidates to upstream; carry no SkylineVice names) | 0001 core HLE gaps, 0002 net/NP HLE gaps, 0004 libc.prx kernel imports, 0005 win32 stat/size follow symlinks | A missing or wrong console service is fixed here, as a normal Kyty HLE change. |
| SkylineVice hooks and features (need the bridge, the plan, pkgfs or svtrace) | 0003 bridge hooks, 0006 `InvalidateMemory` no-op without a Kyty renderer, 0007 `/app0` from `.pkg`, 0008 svtrace, 0009 native input login, 0010 fatal exit (depends on 0008), 0011 native audio consumers, 0012 retired audio removal, 0013 standalone QA/launcher build support, 0014 svtrace hle channel (depends on 0008, 0010) | Guarded by `SKYLINEVICE_KYTY_BRIDGE` / `SKYLINEVICE_PKGFS` / `KYTY_SVTRACE` where possible. Audio removal is intentionally unconditional; no-plan title audio is no longer an upstream-compatible path. |

Patch rules: one concern per patch; a new patch gets the next number and a name that says what it does; never edit
`third_party/KytyPS5` without the matching patch (`vendor_kyty.py check` must stay green, it is the only guard);
a SkylineVice hook goes into the bridge (`tools/kyty/bridge`) when it can, into a patch only when Kyty source must
change; a hook never changes behaviour without the bridge define. Patches are CRLF (`patches/.gitattributes`).

Accept a new Kyty-root-relative patch (HLE gap workers):

    py -3 tools/kyty/vendor_kyty.py apply path/to/kyty-xyz.patch      # applies + records
    # equivalent: git apply --directory=third_party/KytyPS5 path/to/kyty-xyz.patch
    py -3 tools/kyty/vendor_kyty.py check                              # tree == pristine + series

Regenerate a patch from the vendored tree (all files it touches, Kyty-root relative):

    py -3 tools/kyty/vendor_kyty.py export 0008-svtrace <file>...

## svtrace (ground-truth tracer)

Design, event schema and file layout: [docs/howto/kyty-trace.md](../../docs/howto/kyty-trace.md).

    # stock Kyty (own renderer, no plan/arena), capture 2 frames at flip 600
    pwsh tools/boot/run-kyty.ps1 -Prefix stock -Stock -Trace target/svtrace/stock -TraceAt 600 -TimeoutSeconds 300
    # SkylineVice run (bridge + arena), same tracer, capture on demand
    pwsh tools/boot/run-kyty.ps1 -Prefix sv -Trace target/svtrace/sv
    Add-Content target/svtrace/sv/control 'capture 2'

| run-kyty | Variable | Meaning |
|---|---|---|
| `-Trace <dir>` | `KYTY_SVTRACE` | output directory; unset: tracer off (imports are not even wrapped) |
| `-TraceChannels` | `KYTY_SVTRACE_CHANNELS` | `agc,gpu,probe,res,shader,image` or `all` (default `agc,gpu,probe,res`); `hle` (HLE import-call tracer) only when named |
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

HLE import calls (channel `hle`, patch `0014-svtrace-hle`): every guest call into a Kyty HLE import is
recorded with entry and exit per thread; dumps `hle-<seq>.json` on `hle-dump` (control or `control-hle`),
every `KYTY_SVTRACE_HLE_EVERY_MS`, and on the fatal path. Read with `tools/kyty/trace/svtrace_hle.py`.
See [kyty-trace.md](../../docs/howto/kyty-trace.md#hle-import-calls-channel-hle).

Unit tests (standalone, no title): `pwsh tools/kyty/build-kyty.ps1 ... -Targets svtrace_tests`, then
`<build>/svtrace_tests.exe`.

## Runtime contract

Configure `SKYLINEVICE_DUMP` and export the plan for the matching unwrapped ELF;
see [title dump and hook symbols](../../docs/howto/title-symbols.md). The bridge loads
the `.svsym` sidecar beside the selected `.svkp` before it binds the DLL.

Environment read by the bridge (`sv_kyty_bridge.h`): `SKYLINEVICE_KYTY_PLAN` (enables it),
`SKYLINEVICE_KYTY_ARENA`, `SKYLINEVICE_KYTY_DRY_RUN=1`, `SKYLINEVICE_KYTY_DUMP`,
`SKYLINEVICE_KYTY_PRESENTER=kyty` (diagnostic). Without a plan the bridge is inactive, but this patched tree no longer contains the upstream title audio layer. See [native audio architecture and migration](../../docs/engine/audio-native/README.md).

`pe_base = kyty base_vaddr - 0x10000`; `.svboot`/`.svtext` are copied to `pe_base + RVA`
inside Kyty's program mapping, so every RIP-relative edge is the one the attachment verified.
The DLL reaches console services through `sv_core::startup_core_win32::provider_export`,
which falls back to `skylinevice_kyty_provider_export` (Kyty HLE NIDs and bridge
implementations of the AnyPS5 host bridges) and `title_image` for the image span.
