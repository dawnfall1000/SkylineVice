# Title startup to renderer initialization

The Scarlett executable contains a continuous static path from its CRT entry to renderer initialization at RVA `0x19f4df0` (preferred VA `0x1419f4df0`). Both formerly inferred edges can be resolved from the image. State 0 requests state 1, and a suspended worker, once resumed and scheduled, calls the renderer work function through the exact record populated by state 1. No native PC execution at the milestone was observed in this investigation. The available inputs provide no supported title build or relink target.

The image is `G:/GTA6-Dump/game_scarlett_master.exe`, SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`, preferred base `0x140000000`. All addresses below are RVAs unless labeled VA. On another build, use its own symbols or independently identify the functions. The original positive-control trace is in section P5 of the [local reachability report](../../_decomp/pc-reach/PC-STARTUP-REACHABILITY.md).

## What brings state 1 into the loop

The CRT calls `_initterm` at `0x56a1dcb`. Slot `0x678f6f0` contains VA `0x145c8de80`. This initializer constructs the state object at `0x71273a0`, installs vtable `0x61862f0` at `0x5c8dec8` and installs frame callback `0x661e0` in slot `0x6845e20` at `0x5c8decf`. Vtable slot `0x61862f8` holds VA `0x1453ebfe0`, the state handler. [CRT table and installer disassembly](../../_decomp/pc-reach/p6.txt) · [CRT table bounds](../../_decomp/pc-reach/p7.txt)

WinMain at `0x5a91bd0` calls `0x1d109b0` at `0x5a91c08`. The latter tests the result of pre-loop initialization `0x221edc0` at `0x1d109c0`. Success reaches the repeated frame call at `0x1d109c4`. Its target `0x4eacc70` forwards through `0x4eacc80` to the installed callback. At `0x661eb` the callback passes the state object to runner `0x53ebea0`. Its result keeps the outer loop running unless it equals 2. [WinMain and pre-loop](../../_decomp/pc-reach/p4.txt) · [Frame loop](../../_decomp/pc-reach/p3.txt)

| Step | Evidence in the title | Effect on the normal boot path |
|---|---|---|
| Initial state | `0x5c8de92` calls `0x1479430`, which calls `0xf7b3d0` at `0x147947d`. The latter stores 16 bytes at object offset `+8`. Its upper eight bytes come from `0x6159eb8`. | Four little-endian 16-bit fields at `+0x10/+0x12/+0x14/+0x16` start as `0, 0, -1, 2` (current state, requested state, auxiliary state, flags). |
| First state-0 visit | Runner `0x53ebef8..0x53ebf0f` consumes flag bit 1. The set-bit branch supplies phase 0 at `0x53ebf71`. The handler calls `0x8163b0` at `0x53ec069`, which forwards to `0x2240d70`. | When that initialization returns, the handler returns 1 and the outer loop continues. |
| Request state 1 | With the flag cleared, `0x53ebf2f..0x53ebf35` calls the handler with phase 1. State 0 takes `0x53ec006 → 0x810f00`. The latter sets `DX=1` and tail-calls setter `0x813660`. | The setter writes 1 to `object+0x12`. This is the missing state-0-to-state-1 request. |
| Commit and enter | On the next pass `0x53ebee0` finds states 0 and 1 unequal. `0x53ebf76` commits the request to `+0x10`. The runner calls the handler with old state 0 and phase 2, then sets the phase flag again at `0x53ebf8f`. | State 1 phase 0 returns zero, causing the runner to retry internally. Jump table entry 0 at `0x674c108` resolves to `0x53ec042`. Phase 1 takes the call at `0x53ec04a → 0x81b200`. |
| Start initialization | `0x81b24e → 0x2240da0`, then `0x2241172 → 0x23ceed0`. | Once `0x2240da0` returns, `0x81b256..0x81b25a` requests state 2 through the same setter. |

This sequence follows the initializer's state through the normal frame loop, assuming preceding calls return and the object retains those values. It establishes how a boot visit to state 1 happens. A static trace cannot count visits in a particular run or rule out later re-entry.

## How the worker receives the renderer callback

| Site | Value or operation |
|---|---|
| `0x23ceeda..0x23cef1a` | Store work function `0x22406f0` at `0xa210d18`. Pass entry `0x23cefb0` and context `0xa210cb8` to scheduler `0x1ad0ef0`. The work slot is exactly `context+0x60`. |
| `0x1ad0f59 → 0x1ad0fd0` | The scheduler forwards the entry and context. `0x1ad1033` stores the entry in a thread record, and `0x1ad1045` stores the context at record offset 8. |
| `0x1ad1070`, `0x1ad10f8` | `CreateThread` (IAT `0x67934a0`) receives trampoline `0x2215ea0`, the thread record and flag 4, `CREATE_SUSPENDED`. The successful handle goes through priority and group-affinity setup and then `ResumeThread` (IAT `0x67934e0`). A null record returns -1, checked by the caller at `0x23cef26`. A null thread handle enters a retry loop. |
| `0x2215ec4..0x2215ec8` | The trampoline loads `RCX = record[+8]` and calls `record[+0]`. This resolves to `0x23cefb0(context)`. That entry preserves the context across its initialization calls and tail-jumps at `0x23cefda` to `0x23cefe0`. |
| `0x23cf007` | The worker calls `[context+0x60]`, resolving to the function stored above. The TLS initialization branch at `0x23cf001` rejoins this same call at `0x23cf205`. |
| `0x2240706 → 0x43a4900`, `0x43a490c → 0x5804360`, `0x5804379 → 0x19f4df0` | The worker loads the owner from `0x9ab39d8`. The second call passes `owner+0x30`. The third preserves that argument and enters the renderer. At `0x19f4e10` the title copies the 488-byte record to `0xa9437b8`. |

There is a synchronization check on the far side of the milestone. After the work function returns, `0x23cf0d0..0x23cf0e0` loads the handle at `context+0x30` and releases one semaphore count through `0x4daa220 → 0x7330`. The startup thread loads the same handle from `0xa210ce8` at `0x23cef37` and polls through `0x5441be0` (`WaitForSingleObject(handle,0)`), with a delay between failed polls. Thus returning from worker creation alone does not establish that the main thread reached its next state. The IAT names also appear in REA import evidence `ev_34b23bfc9e42f52eb77c7296460d3f3fe7c8c0e21f50f4e31dc07b226bc87f81`. [Title import inventory](../../_decomp/pc-reach/p1.txt)

## Native build inputs and remaining barriers

| Input examined | What it provides |
|---|---|
| `G:/GTA6-Dump` | The recursive loose-file inventory covered 109 files. The only executable or title build input found by the filename check below was the already linked Scarlett EXE. Its manifest selects `TargetDeviceFamily="Scarlett"`. Its CodeView record names `Gaming.Xbox.Scarlett.x64/Build/master/game_scarlett_master.pdb`. Shipped DLLs, content archives and the GameOS image are deployment artifacts. The inventory did not inspect the contents of the title content archives. |
| Repository root | The Rust entry in `src/main.rs` creates its own SDL/Vulkan program. The Cargo build script compiles four local shaders. The package defines no title-link target or startup-object list. [Cargo manifest](../../Cargo.toml) · [Build script](../../build.rs) · [Rust entry](../../src/main.rs) |
| `_decomp` and `_SDK` | `pc-reach/db.i64` and the exported reports locate code in the linked image. The loose objects, import libraries and PDBs found outside analysis-tool environments in `_decomp` belong to draw checks or fixtures. The supplied GDKX contains platform interfaces, tooling and samples. No matching title-owned project, linker response file or startup object set was identified in the supplied material. |

The missing build input is a supported native-PC title build or the title-owned source/relink set and build configuration that retain the real startup and its data dependencies. At execution time the Windows loader must first resolve the title's ordinary imports, including Scarlett graphics, memory and runtime dependencies. WinMain also checks GDK runtime initialization at `0x5a91bd8..0x5a91bdf`. Beyond that, the pre-loop must succeed, TLS and state must be initialized, the worker must actually run and the owner at `0x9ab39d8` must hold a valid record. Import inspection establishes dependencies but does not identify the first failing loader operation on a particular PC.

Entering `0x19f4df0` precedes device creation. Within that routine, `0x19f4f4f` calls Scarlett graphics startup; its `0x24785b7` call reaches `D3D12XboxCreateDevice`. A native title build needs a renderer implementation at the engine-owned initialization boundary. A run through the title's normal entry that observes the worker reaching the identified routine (or its symbol-mapped counterpart after relinking) would establish the requested milestone. The present evidence establishes static reachability only.

## Reproduce the checks

From the repository root in PowerShell, LLVM can read the original PE directly. The commands below print the defining state and worker instructions, inspect the linked image's debug record, and inventory loose build inputs without launching the title.

```powershell
$title = 'G:/GTA6-Dump/game_scarlett_master.exe'
Get-FileHash $title -Algorithm SHA256
llvm-readobj --coff-debug-directory $title
$ranges = @(
  @('145c8de80','145c8dee2'), @('141479430','141479493'), @('140f7b3d0','140f7b3e2'),
  @('1453ebea0','1453ec0b4'), @('140810f00','140810f09'), @('140813660','140813665'),
  @('14081b200','14081b266'), @('1423ceed0','1423cf00a'), @('1423cf1e6','1423cf20a'),
  @('141ad0ef0','141ad1135'), @('142215ea0','142215ee7'), @('1423cf0d0','1423cf0e5'),
  @('1422406f0','14224070b'), @('1443a4900','1443a4911'), @('145804360','14580437e'),
  @('1419f4df0','1419f4e15')
)
foreach ($r in $ranges) {
  llvm-objdump -d --x86-asm-syntax=intel --no-show-raw-insn "--start-address=0x$($r[0])" "--stop-address=0x$($r[1])" $title
}
rg --files --hidden --no-ignore G:/GTA6-Dump -g '*.exe' -g '*.cpp' -g '*.c' -g '*.h' -g '*.obj' -g '*.o' -g '*.lib' -g '*.a' -g '*.pdb' -g '*.exp' -g '*.sln' -g '*.vcxproj' -g '*.rsp' -g 'CMakeLists.txt' -g 'Cargo.toml'
```
