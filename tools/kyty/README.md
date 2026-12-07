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
| `tools/boot/run-kyty.ps1` | launch (or `-DryRun`) the title under Kyty (`-Dump` folder or `-Pkg` package); optional cdb survey |
| `crates/sv-pkgfs` | package reader (C ABI `sv_pkgfs.h`) linked by the Kyty build for `--pkg` |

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

Accept a new Kyty-root-relative patch (HLE gap workers):

    py -3 tools/kyty/vendor_kyty.py apply path/to/kyty-xyz.patch      # applies + records
    # equivalent: git apply --directory=third_party/KytyPS5 path/to/kyty-xyz.patch
    py -3 tools/kyty/vendor_kyty.py check                              # tree == pristine + series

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
