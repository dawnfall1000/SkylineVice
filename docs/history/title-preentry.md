# Title startup before the first frame

The Windows loader reported DLL resolution failures before any recorded title TLS, PE-entry or WinMain hit. If resolution succeeds, the earliest engine work identified here starts in the C++ initializer table. Its first non-null entry can initialize thread-local engine state. Its second obtains a 20 MiB region for an engine-owned memory object. WinMain and graphics startup occur later.

## What ran and what the image declares

The coordinator's [CDB capture](../../evidence/title-startup-cdb.txt) lists enabled breakpoints at the two title TLS callbacks, PE entry and WinMain on lines 3–6. Lines 9–18 record `0xc0000135` loader errors naming `xmem.dll`, `d3d12_xs.dll`, `GameInput.dll` and `chad.dll`. The breakpoint definitions contain the configured hit messages. None appears as a hit in those output lines. CDB also reports loading a desktop `GameInput.dll`; the later error with that name does not identify a missing symbol, dependency or version. This investigation performed static reads only.

**Target.** `G:/GTA6-Dump/game_scarlett_master.exe`, AMD64 PE32+, preferred base `0x140000000`, 120,181,760 bytes, SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. Addresses below are title RVAs. REA's complete `inspect_pe_imports` record is `ev_3fb473f814a0daa445cdaa85b2d510d3e0b47c6e48f94212ec2351c68e0d11aa`. REA's `inspect_pe_load_config` record for the same file is `ev_0c646bdb08144788d918f10a33aa82e309f29eb586e14a9f9717c36a3d14aa93`.

| Dependency class | Static observation | Startup consequence |
|---|---|---|
| Standard import directory | 68 DLL descriptors, 587 function imports, zero delay-import entries. The raw archived inventory also has 68 `MODULE` lines. The older startup summary gives 67. | The ordinary loader must resolve these declarations before title entry. This requirement applies even to APIs the title first calls much later. Counts exclude transitive imports of dependent DLLs. |
| Early execution through a standard import | `xmem.dll` declares 12 functions. The second C++ initializer reaches `XMemVirtualAlloc` through IAT `0x6793a58`. | This dependency has both load-time evidence and a specific pre-WinMain caller. The trace observed the loader error only. |
| Later execution through a standard import | `d3d12_xs.dll` declares three functions. The identified `D3D12XboxCreateDevice` call is at `0x24785b7` inside the graphics initializer. | A loader message for that DLL gives no evidence that a device or window was requested. See [archived call chain, lines 101–132](../../_decomp/pc-reach/PC-STARTUP-REACHABILITY.md). |
| Explicit runtime discovery | `xgameruntime.dll` is absent from the title's 68 descriptor names. WinMain's initialization path reads its UTF-16 name through `0x67e2008 → 0x678e9a0` and uses `LoadLibraryExW` and `GetProcAddress`. Those two loader APIs are standard imports. | This is a separate runtime dependency inside WinMain. It cannot explain the earlier trace as a direct title import. The SDK's `reference/system/xgameruntimeinit/functions/xgameruntimeinitialize.md`, lines 32–39, describes the corresponding Gaming Runtime lifecycle. |

## TLS and initializer ordering

PE data directory 9 points to a 40-byte TLS directory at `0x6771dd0`. It declares the template `[0xaf3d000, 0xaf3e480)` (5,248 bytes), zero additional zero-fill, alignment 16, and writable TLS index `0x6e08b2c`. The callback array at `0x6791a18` contains two preferred VAs followed by a null. These header entries describe what the loader can invoke. The instructions distinguish process attach, thread attach and detach.

| Table | Half-open RVA range | Slots / non-null / distinct non-null | How the title uses it |
|---|---|---:|---|
| PE TLS callbacks, including terminator | `0x6791a18..0x6791a30` | 3 / 2 / 2 | In order, `0x55dd4f4` and `0x55e2ebc`. Both return on process-attach reason 1 without initializing the 15 per-thread objects below. |
| Error-returning C initializers | `0x67919e8..0x6791a08` | 4 / 3 / 3 | PE entry `0x56a1ec8` reaches CRT startup `0x56a1d54`. On the initial startup arm it calls `_initterm_e` at `0x56a1daa`. Targets are `0x56a1c70`, `0x56a1d28` and `0x55dd354`. The last initializes CRT thread-safe-static synchronization. A nonzero initializer result returns 255 from this startup arm. |
| C++ initializers | `0x678f680..0x6791958` | 1,115 / 1,114 / 1,113 | `_initterm` call at `0x56a1dcb` follows a successful C table. First slot is null. `0x4d99310` occurs twice at `0x678f6e0` and `0x678f6e8`. Retain both occurrences when reasoning about order. |
| Dynamic per-thread initializers | `0x6791968..0x67919e0` | 15 / 15 / 15 | Callback `0x55dd4f4` admits thread-attach reason 2. At `0x55dd51c..0x55dd523` it tests/sets byte `+8` in the indexed TLS block. It visits pointers in ascending order via `0x55dd540`. The first target, `0x14713b0`, initializes per-thread storage beginning at `+0x130`. |

Callback `0x55e2ebc` handles reasons 3 and 0. It walks the current thread's destructor chain rooted at TLS `+0x10`, invoking non-null entries in reverse order within each block. After the C++ table, the CRT can separately invoke dynamic TLS initialization for the primary thread at `0x56a1e11` using reason 2. The helper at `0x56a1fcc` returns the address of slot `0x5f41000`, which contains the preferred VA of `0x55dd4f4`. The first C++ initializer also has an earlier *on-demand* route to that same callback. The per-thread guard accounts for these converging paths. The archive supplies the CRT control flow at [p3.txt, lines 397–461](../../_decomp/pc-reach/p3.txt) and import thunks at [p6.txt, lines 21–31](../../_decomp/pc-reach/p6.txt).

## Earliest engine-owned dependencies

1. **One-time registration and per-thread state.** Table slot `0x678f688` points to `0x5c1b680`. Its first call at `0x5c1b684` enters `0x1e0a320`. That function owns a once flag at `0x71273c0`. Before using the thread's nesting counter at `+0x470`, it tests TLS byte `+8`. On zero, `0x1e0a359 → 0x55db994 → 0x55dd4f4` enters the 15-element TLS initializer loop with reason 2. On this path it also asks for the main module at `0x1e0a377`, selects a read-only initialized-data section and publishes its start and end through `0x5ea69b0` to `0x99fed38/0x99fed40`. The caller pairs setup with an exit callback at `0x21b5d20`. The ultimate consumers of that section range remain untraced. See [p2.txt, lines 259–271](../../_decomp/pc-reach/p2.txt).
2. **20 MiB backing and its owner.** Slot `0x678f690` points to `0x5ba6bf0`. It calls engine initializer `0x5ba6c10`. At `0x5ba6c30` the SDK arguments are null preferred address, size `0x1400000`, allocation type `0x20403000`, XMem flags `0x181` and page protection 4. The thunk `0x5f3fcc0` resolves to `xmem!XMemVirtualAlloc`. The supplied 261000 SDK's `xbox/include/xmem.h`, lines 97–106, establishes the argument order. The returned base is stored at `0x78cb800`. On success, `0x1dadc90 → 0x28b7af0` passes the engine object at `0x78cb810`, the base and the same 20 MiB extent to `0x1d14170` at `0x28b7b09`. The constructor publishes the object pointer at `0x78cb808`. The paired exit callback `0x28b7a80 → 0x28b7a90` consumes that object, calls `VirtualFree(base,0,0x8000)` at `0x28b7ace`, and clears the base at `0x28b7ad9`. This is a concrete backing-store lifetime. GPU visibility and the identity of every later reader remain open.
3. **Application state and frame callback.** Slot `0x678f6f0` (index 14 from the start, including the null sentinel) points to `0x5c8de80`. This initializes the state object at `0x71273a0`, publishes its dispatch table at `0x5c8dec8`, sets the frame callback to `0x661e0` at `0x5c8decf` and installs other lifecycle callbacks. The pre-loop helper `0x58cfa80` reads one of these registrations at `0x7445db0`. The frame dispatcher at `0x4eacc80` reads the installed frame entry from `0x6845e20`. See [p5.txt, lines 39–46](../../_decomp/pc-reach/p5.txt), [p6.txt, lines 1–16](../../_decomp/pc-reach/p6.txt) and [p4.txt, lines 94–98](../../_decomp/pc-reach/p4.txt).

## WinMain and the loop owner

CRT call `0x56a1e55` enters WinMain at `0x5a91bd0`. Its first call at `0x5a91bd8` goes through `0x55dcf74` to Gaming Runtime setup at `0x55e2a70`. On the uncached route the module-load instruction is at `0x55e2a52` and dynamic export lookups include `QueryApiImpl` and `InitializeApiImpl` at `0x55e2ae1` and `0x55e2b06`. WinMain tests the returned status before continuing. On exit it calls the paired teardown helper at `0x5a91c14`. See [WinMain disassembly](../../_decomp/pc-reach/p4.txt) and the [dynamic-load audit, line 59](../../_decomp/pc-reach/PC-STARTUP-REACHABILITY.md).

The next WinMain call, `0x5a91be1 → 0x5a91c30 → 0x5a91c40`, creates **six initially empty counting semaphores** through `0x1662430`. That helper calls `CreateSemaphoreExW` at `0x1662454` with maximum count 32,767. The six returned handles are published at `0x71b9050/58/70/78/80/88` (same `0x71b90` prefix). The exact producer and consumer of each signal remain untraced. WinMain retrieves the narrow argv and argc at `0x5a91bed/0x5a91bf6` and passes argc, argv and callback `0x4810` to `0x1d109b0` at `0x5a91c08`. The engine stores the callback at `0x7445df8`. It calls pre-loop initialization at `0x1d109bb`, enters the frame loop only on success, calls teardown after the loop returns false and reads the exit code from `0x7445e00`. See [p3.txt, lines 379–391](../../_decomp/pc-reach/p3.txt) and [p4.txt, lines 22–47](../../_decomp/pc-reach/p4.txt).

## Native startup work supported by the evidence

| Engine operation | Concrete PC work and acceptance condition |
|---|---|
| Establish startup and per-thread state | Give the Rust startup owner explicit process registration and per-thread initialization with matching teardown. Check that the first registration can access initialized TLS and that a second access on the same thread does not repeat it. Trace consumers of the published static-data span before choosing its native representation. |
| Provide the 20 MiB region | Implement the memory owner's creation from the extent and its actual readers. Supply a stable CPU-addressable span to the recovered object initializer, preserve initialization failure handling and release it after the owner shuts down. Verify the owner's first and last accesses before assigning GPU storage or weakening the lifetime. |
| Install state, services and synchronization | Register the recovered application state and frame callback before pre-loop initialization. Identify which subsequent owners consume each Gaming Runtime service and which workers signal/wait on the six semaphores. Express those services and counts in native PC terms. |
| Drive actual startup | At the engine loop owner, preserve argument handling, init failure, frame continuation and teardown. An integration run must show the title-equivalent registrations and state transition reaching the engine frame consumer. A working SDL event loop, a standalone Vulkan frame or a loader success alone proves an earlier milestone only. |

## Reproducible checks and coverage

The following byte guards were read from file-backed PE sections. For a section containing an RVA, its file offset is `PointerToRawData + RVA - VirtualAddress`. Guard matches identify this build and support repeatable inspection.

| RVA | Bytes | Meaning |
|---|---|---|
| `0x55dd4f4` / `0x55e2ed5` | `83 fa 02 75 60` / `83 fa 03 74 04 85 d2` | TLS attach/detach selection |
| `0x56a1daa` / `0x56a1dcb` | `e8 21 e9 89 00` / `e8 f0 e8 89 00` | CRT C / C++ initializer calls |
| `0x5c1b684` / `0x1e0a359` | `e8 97 ec 1e fc` / `e8 36 16 7d 03` | First C++ initializer / on-demand TLS call |
| `0x5ba6c30` / `0x5f3fcc0` | `e8 8b 90 39 00` / `ff 25 92 3d 85 00` | 20 MiB owner calls allocation thunk / IAT |
| `0x28b7ace` / `0x5c8decf` | `ff 15 9c bf ed 03` / `48 89 15 4a 7f bb 00` | Free backing / publish frame callback |
| `0x56a1e55` / `0x5a91bd8` | `e8 76 fd 3e 00` / `e8 97 b3 b4 ff` | CRT calls WinMain / WinMain calls runtime setup |
| `0x1662454` / `0x5a91c08` | `ff 15 6e 16 13 05` / `e8 a3 ed 27 fc` | Create semaphore / enter engine startup |

Counts were computed by reading successive eight-byte, little-endian preferred VAs in the half-open ranges above. All non-null targets fall in the file-backed title `.text` section. The 8,920 C++ table bytes at file offset `0x678e480` hash to SHA-256 `992897d224eaf85de5fd85a56740321c44940476006c6c1219191de1f27ba3fc`. For an independent check of just the first two registrations, read title bytes at that offset beginning with the leading null and disassemble the first non-null addresses at the preferred base. The ordering is established statically. Side effects of the other constructors, transitive DLL dependencies, actual loaded addresses and successful title execution remain unverified.
