# AnyKyty reference runs

[AnyKyty](https://github.com/simnJS/AnyPS5/tree/AnyKyty) is AnyPS5's relinker and system libraries with the Kyty GPU core. It runs PPSA38500 1.002 in game on this machine (RTX 5080, 64 GB): the title draws its 3D world through its own console renderer, so it is the stock reference beyond the loading screen that plain Kyty never reached (it died on the title watchdog). SkylineVice uses it for evidence only: which renderer paths and console calls run in world, with counts, at the canonical ELF addresses. The product renderer stays at the engine boundary.

## Setup (outside the repository, on G:)

| Step | Location | Notes |
| --- | --- | --- |
| Source | `G:/ak`, branch `AnyKyty` plus local branch `gta6-local` | [base-commits.txt](base-commits.txt): tip `37c9239f` with #1029 and its two follow-ups reverted (simnJS/AnyPS5#1033: device lost at the first gameplay frame on NVIDIA) and [0001-calltrace-per-site-counts.patch](0001-calltrace-per-site-counts.patch) |
| Toolchain | `G:/tools` | WinLibs GCC 15.2.0 r7, LLVM 21.1.8 (clang only), Ninja 1.13.1, as the AnyKyty CI. [build-win.cmd](build-win.cmd) uses a clean `PATH`: the llvm-mingw `ld` on the user `PATH` breaks the Kyty sub-project link |
| Game files | `G:/gta6-app0` | [extract_pkg.py](extract_pkg.py) with `pkgfs`: 580 GB unpacked. `levels_concat.rpf` and `core_bvh8_concat.rpf` are symlinks to the byte-identical 1.0 copies on F: (24 sampled ranges each). Five encrypted `sce_sys` entries are not extracted; the title boots without them |
| Input ELF | `G:/gta6-in` | `tools/unwrap_self.py` of AnyPS5 on eboot.bin and the two `sce_module` prx. The eboot unwraps to SHA-256 `8864ed04...`, the canonical IDA ELF |
| Conversion | `G:/gta6-run/app.exe` | `relinker --windows --trace-imports --patches relinker-patches.toml`; [relinker-patches.toml](relinker-patches.toml) jumps over the title frame watchdog fatal at `0847C54C` |
| Run | [run2.sh](run2.sh), [press.sh](press.sh) | `APS5_PAD_INPUT_FILE` drives the pad. `APS5_TRACE_CALLS` + `APS5_TRACE_CALLS_FILE` write the import counts and, with the local patch, `<file>.sites`: calls per import and return address |

PE RVA = ELF VA + `0x10000` (the relinker manifest records `output_rva 0x848c54c` for `va 0x847c54c`).

## First results (2026-12-14)

- Cold first run: legal and privacy screens need menu navigation, then about 12 minutes of first-time shader compiles to the first world frame; 0.2-4 fps while compiling. The warm second run reaches the 3D scene about 2 minutes after launch. 30 fps in the front end.
- [tools/census/live_agc_sites.py](../census/live_agc_sites.py) joins a `.sites` file with `target/rdecomp/agc-callsites.tsv`, the function map and the r54 coverage table. Run r2 (world): 944 live import call sites in 241 functions. 612 of them are in the static AGC call-site map of 2,445; 332 are not, because they call import wrappers that tail-jump to the PLT (for example `RetailComputeContextDispatch 002272E0` into `sceAgcCbDispatch`, 209 such sites). The static census must follow those wrappers.
- Static reachability (10 call levels) from the 416 uncovered r54 entries reaches a live console call for 327 entries (1,720 of 2,320 uncovered sites). That bound is loose: shared leaf wrappers are reachable from nearly every entry. Site-exact liveness of the uncovered entries needs per-site counting, not reachability.

### Compare the city trace to a staged renderer

From the repository root in PowerShell 7.4 or newer, run the following against the default converted and staged images.

```powershell
py -3.12 -B tools/census/boundary_coverage.py > target/dispatch-uncovered.tsv 2> target/dispatch-census.log
if ($LASTEXITCODE) { throw "boundary census failed" }
py -3.12 -B tools/anykyty/join_boundary.py target/dispatch-uncovered.tsv > target/dispatch-join.tsv
```

Check both PE hashes in the log. The join keeps every run5final executing entry and compares exact caller, call site and callee triples. New sites are separate from surviving sites. A sampled instruction pointer establishes body execution. Stack samples can be stale. Producer links are backwalk leads and need review against current registrations.
