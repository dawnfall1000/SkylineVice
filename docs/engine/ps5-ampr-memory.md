# PS5 retail AMPR memory producer

The renderer's AMPR stage at ELF VA `0x08544375` creates a process-wide streaming memory owner. It initializes a CPU buddy allocator over a **24.359375 GiB virtual span** and separately contributes **6.08984375 GiB of physical capacity** to the console AMM pool. The stage itself creates no backed resource mapping. Later title paths allocate virtual ranges, request backing for active ranges, fill them, and return them for reuse. The existing diagnostic Vulkan pool is a different owner. Since r152 the stage and the whole allocator run stock over our native AMPR provider; see [Native AMPR provider](#native-ampr-provider-r152). [Renderer continuation](../history/ps5-renderer-continuation.md)

## Position after the native device cut

The current attachment retargets the device call at ELF VA `0x0854399C` to the native device stage and keeps the title's `test al,al` / `int 0x41` after it; no diagnostic stop remains at `0x085439A7` (checked in r152). Native default publications and the CPU defaults island precede this stage in the retail order. The island checks the C++ guard at `0x0E0EF090`. Its cold path calls guard acquire and release and enters `0x08544375` through branches at `0x08544A79` and `0x08544A8B`. The hot path falls through. Two later streaming wrappers at `0x083FA64B` and `0x083FFAE0` read that same guard before entering memory helpers. Treat it as a title guard; AMPR readiness is the stock range byte `0x0E546060`. [Attachment](../../tools/title-startup/installers/abi/attach_ps5_arena.py)

The following sequence comes from the retail executable.

1. If `qword [0x0E546058] != 0`, branch to `0x085443CC` and execute `int 0x41`. This is a duplicate-initialization failure.
2. The call at `0x08544382` passes the existing scratch pointer in RBX to `0x04387960`, a wrapper around `sceAmprAmmGetVirtualAddressRanges` with four qword outputs at offsets 0, 8, 16 and 24. Retail ignores EAX, uses the first qword only, sets byte `0x0E546060` to 1 at `0x0854438A`, then stores the base to `0x0E546058` at `0x08544391`.
3. `0x08544398` calls the CPU table initializer `0x040D4CD0`. Then `0x0854439D` calls `sceKernelGetDirectMemorySize`. The call at `0x085443C3` passes `(0, direct_memory_size, 0x185C00000, 0x200000, 1, &local_offset)` to `sceAmprAmmGiveDirectMemory` through `0x04387980`. The offset at `[RBP-0x230]` is an output from the kernel call. The continuation consumes fresh globals and later rewrites the scratch record. It has no dependency on the returned offset or success-path EAX.
4. `test eax,eax` at `0x085443C8` tests the full 32-bit result. Zero goes to `0x085443CE`. Any nonzero value reaches the same trap as the duplicate-owner check. The trap instruction itself falls through if resumed, so make this failure terminal in the diagnostic. The enclosing initializer has no AMPR status return. [Retail import inventory](../../evidence/ps5-library-sites.tsv)

## Title-owned table and lifetime

| ELF VA | Contract and evidence |
|---|---|
| `0x0E546058`, `0x0E546060` | AMM virtual base and range-enabled byte. Pointer tests at `0x00095AFD`, `0x000C73CE` and `0x002ED3CA` use the half-open interval `[base, base + 0x617000000)`. When the byte is clear the interval is empty. Span-validation paths such as `0x08480C80` also check the end of the requested slice. Neither the provider's end output nor its multimap range sets this size. Since r152 the stock stage writes both cells from the native provider's `sceAmprAmmGetVirtualAddressRanges` (the reserved window). Census of the canonical database: the base is referenced at 604 sites in 211 functions; 204 functions only classify pointers; 7 also touch the legacy table at `0x0E0EF0D0` (`0x002ECBF0`, `0x002ED3C0`, `0x03004DA0`, `0x035C18D0`, `0x08480C50`, `0x08480D40`, `0x084DF9E0`) and 4 touch only the table (`0x002ED4E0`, `0x040D4CD0`, `0x04363C60`, `0x08480BF0`). |
| `0x0E0EF0D0`, `0x0E0EF0D8` | Pointer to 399,104 CPU qwords allocated at `0x040D4CDF` through `0x0006B700` and published at `0x040D4CE4`. That allocator uses the TLS allocator or falls back to the title allocator and requests 16-byte alignment. Payload is `0x30B800` bytes. `0x0E0EF0D8` stores the page count `0x61700`. `0x084812D6` converts page index to address with `base + (index << 16)`. The 64 KiB title page granularity is separate from the 2 MiB contribution alignment. The physical budget equals 99,776 title pages. |
| `0x0E0EF0DC`, `0x0E0EF0E0`, `0x0E0EF0E4` | Initial max-order/search ceiling 21, pages-in-use count 0, order heads at `0x0E0EF0E4 + 4*order`. The initializer writes orders 0–21 with `0x1FFFFF` as empty or the starting index of the free run. Initial roots are orders 18, 17, 12, 10, 9 and 8, laid down in that descending order. `0x04363C60` pops an order or recursively splits a larger run, finding the sibling with XOR of the order bit. `0x002ED4E0` updates pages in use and merges free buddies subject to the page-count bound. |
| Packed qword | Low 15 bits are manipulated as a use count at `0x08480C18..0x08480C40` and `0x002ED47F..0x002ED4A8`. A 1→0 transition releases the containing block. Bits 15–19 are extracted as an order or tag, with special suballocation paths at values ≥24. Bits 20–40 and 41–61 hold previous and next free-list indices, with `0x1FFFFF` sentinels. Bits 62–63 are cleared at initialization and on release. The initialization mask clears bits 0–18 and preserves bit 19 until an order is assigned. The allocator also has 4 KiB suballocation paths with per-page state, so the low bits and tags need to be interpreted together by operation. |
| `0x0E0EF13C`, `0x0E0EF180`, `0x0E0EF280` | The table constructor seeds sixteen `0x1FFFFF` dwords at `0x0E0EF13C` and writes 255 longest-zero-run lookup bytes at `0x0E0EF180`. The first-use byte at `0x0E0EF280` is set by later mapping paths, including `0x08480CD2`, after recording the initial PRT setup. It is not the stage's readiness flag or proof that the mapping command completed. |

The table and base are process globals and the producer rejects a second initialization. The sampled executable RIP-relative references contain no title reset or free for the entire table or base. Process lifetime is the working ownership model pending exit tracing. Individual ranges have a shorter lifetime. `0x08480D40` handles a request containing multiple ranges with distinct large and small paths; `0x084810F4` and `0x084812DA` form addresses and `0x084810FF` stores one in a request record. `0x08481565..0x084815C0` unwinds already-made reservations on partial failure. Mapping and release operations share the title lock at `0x0E0EF0A0`. At `0x002ECF22` the title records unmap-to-PRT for a retiring slice, then at `0x002ECF39` returns the logical span; `0x002ED318` and `0x002ED323` show the same ordering through a helper. This is command recording followed by logical reuse. It does not show when the device or APR stops using a physical page.

## Consumers and backing decisions

| Use | Retail evidence and implementation consequence |
|---|---|
| CPU allocation and membership | The table, free-list heads, counters and lookup bytes are CPU-owned. At `0x00094090` the title loads the old array pointer from object `+0x140`; if the current allocator does not recognize it, `0x00095AFD` classifies the old pointer by AMPR membership. The in-range branch skips generic free and reaches the replacement-array publication at `0x000940F5`. The old array is the CPU `memcpy` source at `0x0009407E..0x0009408B`. At `0x000C73CE` the same range classifier skips generic free for a pointer from record `+0x10`. Clearing the range byte to get through startup would change these ownership decisions. |
| CPU-addressable storage | `0x030056B9` allocates a table run; `0x030059CB` makes its AMPR address and `0x03006795` publishes that address plus the selected suboffset into a record list. One downstream branch stores the record pointer in a CPU lookup at `0x03006828`. The existing-record branch at `0x03006837..0x030068A8` reloads the record pointer and reads fields such as `+0x18`, `+0x0C` and `+0x54`. This path needs real readable CPU memory with stable alignment and lifetime. |
| Residency and asset-transfer commands | `0x08480C50` validates the range, records one-time MapAsPrt for the title span via `0x08480CC7`, and selects AllocatePaForPrt or UnmapToPrt at `0x08480CFD` and `0x08480D0D`. The backing request passes type `0xC`, protection `0xF2`; the pinned ABI interpretation includes CPU access as well as GPU access. The paired streaming object has range creation through `0x083FA7B4` and mapping through `0x083FA66F`. Its read helper at `0x083FA4F0` forms an address from a base and offset and records an APR read at `0x083FA519`. Its submission at `0x083FA550` uses counters, writes completion value 2 to an object field, submits AMM at `0x083FA5CE` and APR at `0x083FA5DF`. Preserve the dependencies from backing through data arrival and consumption. An APR destination address alone does not classify the range's access. |
| GPU-only side | Whole-span MapAsPrt and per-slice UnmapToPrt represent an unbacked GPU-readable state. The pinned ABI model uses GPU-read zero backing for that state. It provides no basis for a CPU dereference. A positively identified GPU-only payload can use device-local Vulkan storage and, if its actual resource semantics need sparse residency or defined reads from unbound regions, implement those exactly for that resource. The traced title pages with protection `0xF2` and the CPU object path above cannot be classified as exclusively GPU data. The first active GPU binding of an AMPR-backed payload after this startup cut is still unresolved. Recover the resource/pass consumer and CPU aliasing requirements before assigning device-local-only backing. |

The pinned AnyPS5 revision `184c5100c16702818cf09639a47ff1b17024943a` supplies kernel ABI corroboration only. Its `sceAmprAmmGiveDirectMemory` takes the six arguments above, accepts usage 0 or 1, returns an integer, and with usage 1 contributes the allocated physical offsets to the AMM pool. Its range API reports ordinary start/end and multimap start/end. Its ordinary and multimap reservations are 256 GiB and 32 GiB in that provider. Those are provider values. No runtime-observed retail base is established by this investigation. [AMPR exports](../../external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp) · [Kernel ABI implementation](../../external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp)

## Native AMPR provider (r152)

The title's allocator above the console boundary is stock: the AMPR stage `0x08544375..0x085443CE` (GetVirtualAddressRanges wrapper `0x04387960`, range byte/base stores, buddy table init `0x040D4CD0`, GetDirectMemorySize, GiveDirectMemory wrapper `0x04387980`), TakeStreamingBuddyBlock `0x04363C60`, ReleaseStreamingRange `0x002ED3C0`, the 4 KiB sub-allocation (`0x08480D40`, `0x035C18D0`), the mip slab cache `0x084DF9E0`, the AppApr bank `0x06F65748` and its lanes, the startup slab, header/payload/TXD-scatter/FXDB reads. Under that code the provider is ours: [`ampr_provider.rs`](../../crates/sv-stream-bridge/src/ampr_provider.rs), exported by [`startup_ampr_exports.rs`](../../crates/skylinevice-arena-host/src/abi/startup_ampr_exports.rs). Kyty's `libAmpr.cpp` is the reference for ABI, argument meaning, return codes, counter semantics and AMM/APR ordering; it no longer executes for the title.

**Why native.** Streamed memory and its I/O are part of the port (AGENTS.md: rendering and memory management stay at the engine boundary). The previous native owner replaced the allocator above its primitives and diverged from it; this provider replaces only the console half the stock allocator calls.

**Interception.** The 23 PLT entries below are the only callers' route (a rel32 scan of the ELF text finds references only in the listed title stubs). The plan retargets each entry's `jmp [GOT]` to a `.svtext` `jmp [IAT]` of the arena export ([installer](../../tools/title-startup/installers/stream/attach_ps5_native_ampr.py)); arguments arrive unchanged (SysV). The Kyty bridge additionally rebinds the main ELF's GOT slots for these NIDs to `SvKytyAmprTrap` (log + exit 87), so a missed route cannot silently fall back to Kyty. Chosen over a bridge-only GOT rebind because the plan route is checked by the stage gate and the plan export (byte guards on every PLT entry) without rebuilding Kyty.

| NID | Import | PLT (ELF VA) | Title stub(s) | Native export |
|---|---|---|---|---|
| `8aI7R7WaOlc` | sceAmprCommandBufferConstructor | `08F68B70` | `04387680`, `04387740` | `skylinevice_ampr_command_buffer_constructor` |
| `GuchCTefuZw` | sceAmprCommandBufferDestructor | `08F68B80` | `04387690`, `04387770` | `skylinevice_ampr_command_buffer_destructor` |
| `baQO9ez2gL4` | sceAmprCommandBufferReset | `08F68B90` | `043876A0` | `skylinevice_ampr_command_buffer_reset` |
| `N-FSPA4S3nI` | sceAmprCommandBufferSetBuffer | `08F68BA0` | `043876B0` | `skylinevice_ampr_command_buffer_set_buffer` |
| `RPCAhx-aabE` | sceAmprCommandBufferGetBufferBaseAddress | `08F68BB0` | `043876C0` | `skylinevice_ampr_command_buffer_get_buffer_base_address` |
| `GnxKOHEawhk` | sceAmprCommandBufferGetCurrentOffset | `08F68BC0` | `043876D0` | `skylinevice_ampr_command_buffer_get_current_offset` |
| `cQb8Zr8Q0Y0` | sceAmprCommandBufferWaitOnCounter_04_00 | `08F68BD0` | `043876E0` | `skylinevice_ampr_command_buffer_wait_on_counter` |
| `j0+3uJMxYJY` | sceAmprCommandBufferWriteAddress_04_00 | `08F68BE0` | `04387710` | `skylinevice_ampr_command_buffer_write_address` |
| `jK+yuYCI7MA` | sceAmprCommandBufferWriteCounter_04_00 | `08F68BF0` | `04387720` | `skylinevice_ampr_command_buffer_write_counter` |
| `a8uLzYY--tM` | sceAmprAprCommandBufferConstructor | `08F68C00` | `04387740` | `skylinevice_ampr_apr_command_buffer_constructor` |
| `Qs1xtplKo0U` | sceAmprAprCommandBufferDestructor | `08F68C10` | `04387770` | `skylinevice_ampr_apr_command_buffer_destructor` |
| `mQ16-QdKv7k` | sceAmprAprCommandBufferReadFile | `08F68C20` | `043877A0` | `skylinevice_ampr_apr_command_buffer_read_file` |
| `EDq5bqCqYpA` | sceAmprAmmCommandBufferConstructor | `08F68C30` | `04387910` | `skylinevice_ampr_amm_command_buffer_constructor` |
| `pvUFDOHilnE` | sceAmprAmmCommandBufferDestructor | `08F68C40` | `04387930` | `skylinevice_ampr_amm_command_buffer_destructor` |
| `ZJCgt+aPHAU` | sceAmprAmmCommandBufferMapAsPrt | `08F68C50` | `002ED3B0` | `skylinevice_ampr_amm_command_buffer_map_as_prt` |
| `d3lKWPM6odc` | sceAmprAmmCommandBufferAllocatePaForPrt | `08F68C60` | `04387950` | `skylinevice_ampr_amm_command_buffer_allocate_pa_for_prt` |
| `3A2X6OCHtnA` | sceAmprAmmCommandBufferUnmapToPrt | `08F68C70` | `002ED3A0` | `skylinevice_ampr_amm_command_buffer_unmap_to_prt` |
| `wkQR9+xTFKY` | sceAmprAmmGetVirtualAddressRanges | `08F68C80` | `04387960` | `skylinevice_ampr_amm_get_virtual_address_ranges` |
| `Q07J7XpvhrU` | sceAmprAmmGiveDirectMemory | `08F68C90` | `04387980` | `skylinevice_ampr_amm_give_direct_memory` |
| `lwS-7y3jcBI` | sceAmprAmmSubmitCommandBuffer | `08F68CA0` | `04387990` | `skylinevice_ampr_amm_submit_command_buffer` |
| `eE4Szl8sil8` | sceKernelAprSubmitCommandBuffer | `08F68AB0` | `04387880` | `skylinevice_ampr_kernel_apr_submit_command_buffer` |
| `ASoW5WE-UPo` | sceKernelAprSubmitCommandBufferAndGetResult | `08F68AC0` | `043878B0` | `skylinevice_ampr_kernel_apr_submit_command_buffer_and_get_result` |
| `rqwFKI4PAiM` | sceKernelAprWaitCommandBuffer | `08F68AD0` | `043878E0` | `skylinevice_ampr_kernel_apr_wait_command_buffer` |

Stays with the executing base: path resolution and file identity (`sceKernelAprResolveFilepathsWithPrefixToIdsAndFileSizes[ForEach]`, `sceKernelAprGetFileStat`), the package file system, `sceKernelGetDirectMemorySize`. Bridge accessors used by the provider: `skylinevice_apr_file_size_nid_no_patch` (size of an APR id), `skylinevice_open_registered_apr_backing_range_nid_no_patch` (raw overlapped handle and member offset), `skylinevice_read_apr_file_nid_no_patch` (synchronous read through Kyty's file layer for compressed package members), `9BcDykPmo1I` (`__error`, for kernel-style -1 returns).

### Design

| Part | Contract |
|---|---|
| Window | One `VirtualAlloc(MEM_RESERVE)` of `0x617000000` bytes at a 2^34-aligned base (over-reserved, slack never committed), reserved at the first GetVirtualAddressRanges. It returns `[base, base+0x617000000)` and an empty multimap range; the stock stage publishes `[0E546058]`/`[0E546060]` and initializes its own table. |
| GiveDirectMemory | Reference argument checks; records `size` (0x185C00000) as the backing budget, writes `*offset = search_start`, returns 0. The title enforces the budget; the provider logs once if committed bytes exceed it. |
| Command buffers | Native state keyed by the guest object address (lane+40 APR, lane+80 AMM), aliased by buffer base for AMM submits. The guest header (`+0` type, `+4` offset, `+8` count, `+0xC` size, `+0x10` buffer) and the record bytes are written exactly as the reference (sizes and encodings of WaitOnCounter/WriteCounter/WriteAddress/ReadFile/AllocatePaForPrt/UnmapToPrt/MapAsPrt), so GetCurrentOffset is nonzero exactly when commands were recorded since the last SetBuffer/Reset. |
| Residency | Executed in recorded order on the AMM engine: AllocatePaForPrt commits `[va, va+size)` read/write (fresh pages zero, backed pages keep content); UnmapToPrt and MapAsPrt return the range to the unbacked PRT state (decommit). Ranges must be 16 KiB AMM pages inside the window; anything else is EINVAL at record time. |
| Engines | One AMM (3 priorities) and one APR (7 priorities) worker, reference scheduling: the lowest-priority-value queue whose head is not blocked on an unsatisfied WaitOnCounter advances; 256 shared counters. Submission results `{i32, u32 error_offset}` and submission IDs (SubmitAndGetResult / Wait) as the reference. |
| Reads | AprCommandBufferReadFile executes on the APR engine after every earlier command of its submission (so after the residency it waited for). Consecutive reads with disjoint destinations are issued together on a bounded IOCP (`skylinevice-native-streaming`, 64 requests / 256 MiB, 16 MiB chunks, handles opened `FILE_FLAG_OVERLAPPED` once per file and kept) and all reaped before the next command; reads at/after EOF transfer nothing, short tails keep their prefix (reference: both OK), failures are EIO, unknown ids ENOENT, unwritable destinations EFAULT. The lane completion qword (`WriteAddress(lane+24, 2)`) is a later command, so it becomes 2 only after every read of that buffer was reaped. |

No unified-memory behaviour: no page-fault tracking or mirroring. Native GPU consumers copy or upload from committed pages at their title hooks.

**Open follow-up.** GPU-only payloads can later be directed to device-local storage per range (the residency commands name the ranges); not built.

Native GPU consumers keyed by the title's address and size, read only inside the title event that owns the bytes:

| Consumer | Key | Lifetime event |
|---|---|---|
| TXD/DWD views (`sv-prim` `startup_txd_ingress`, `startup_txd_pins`) | node rows `{region, base, bytes}`, dictionary root, texture record | Stock relocation callback at `0x08AE5506`: detile copies the texels out before it returns |
| Plain allocation module relocation | store identity, node row | Stock no-op callback; nothing is read |
| Bink decoded planes (`startup_bink_planes`) | cfg `+0x10/+0x18` staging address and size | Codec completion callback copies rows into upload staging |
| Mode-two class-zero span (`startup_class_zero`) | `[E639D00]` base, capacity, token | Between stock commit `064D31CF` and release `064E4FB4` |
| FXDB init catalog (`skylinevice_capture_effect_stream` / `decode_startup_effect_stream`) | mounted stream `{device, handle}`, path | Read return hook copies the title buffer before stock frees it |
| Full FXDB (`skylinevice_load_full_effect_member`) | stock device read into a native buffer | The read returns into native memory |

## Build identity and byte guards

The source is `_decomp/ps5-retail/eboot.elf`, SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. The executable segment has VA 0 and file offset `0x4000`, so add `0x4000` when reading these instruction bytes from the ELF file. In the current generated Windows relink the corresponding PE RVAs use ELF VA `+0x10000`. Resolve and independently guard the generated PE bytes and incoming edges at attachment time. The first four rows cover the entire 89-byte overwrite candidate.

| ELF VA | Original bytes |
|---|---|
| `0x08544375` | `48 83 3d db 1c 00 06 00 75 4d 48 89 df e8 d9 35 e4 fb` |
| `0x08544387` | `48 8b 03 c6 05 cf 1c 00 06 01 48 89 05 c0 1c 00 06 e8 33 09 b9 fb` |
| `0x0854439D` | `e8 5e 26 a2 00 48 ba 00 00 c0 85 01 00 00 00 4c 8d 8d d0 fd ff ff b9 00 00 20 00 48 89 c6` |
| `0x085443BB` | `41 b8 01 00 00 00 31 ff e8 b8 35 e4 fb 85 c0 74 02 cd 41` |
| `0x085443CE` | `8a 05 0e 50 22 06 48 8b 3d 1d 0e e7 05` |
| `0x08544367` | `8a 05 23 ad ba 05 84 c0 0f 84 f6 06 00 00` |
| `0x08544A6B` | `48 8d 3d 1e a6 ba 05 e8 b9 1a a2 00 85 c0 0f 84 f6 f8 ff ff 48 8d 3d 0a a6 ba 05 e8 b5 1a a2 00 e9 e5 f8 ff ff` |

The sampled PE `target/ps5-boot-device-stage/retail.exe` has SHA-256 `3a65dc70d06d65759b8dfb3888598b7a4babec989679e052aef5ba2cdb394e1d`. Each row above matched at PE RVA `ELF VA + 0x10000`, using the PE section table to resolve file offsets. The actual preceding patched cut at PE RVA `0x0855399C` is `e8 66 87 c3 fb 84 c0 75 02 cd 41 0f 0b 90 90 90 90 90`. Recheck each image at attachment time.

A direct-branch scan and instruction decoding found the two cold branches into the stage start and the two internal short branches. Keep both incoming edges and preserve the original trap destination at `0x085443CC` if branching to it from the bridge. The `0x085443CE` continuation begins with fresh global loads and uses the existing RBX scratch pointer. The scan covers relative direct branches and leaves indirect control flow unproven.

## Handoff and validation

This is static retail evidence. The first live post-device AMPR invocation, exact active resource binding, GPU retirement signal and full-owner exit remain to be verified. First trace the normal title path at `0x08544375` and observe the next engine range allocation, map and first CPU or GPU use. Record resource identity, size and last use or completion alongside the site. For the bridge, inject a native initialization failure and a duplicate-init attempt and verify that both hit the failure destination before the next default-resource operation. A success trace should reach the next guarded engine producer with CPU-visible publications in place.

Canonical IDA handoff for the single writer follows. Proposed names are descriptive aliases. Keep existing meaningful names and annotate evidence at verified addresses.

| ELF VA | Suggested name |
|---|---|
| `0x08544375`, `0x085443CC` | `InitializeStreamingMemoryStage`, `StreamingMemoryInitTrap` |
| `0x0E546058`, `0x0E546060` | `StreamingVirtualBase`, `StreamingVirtualRangeEnabled` |
| `0x040D4CD0`, `0x0E0EF0D0` | `InitializeStreamingPageAllocator`, `StreamingPageEntries` |
| `0x0E0EF0D8`, `0x0E0EF0DC`, `0x0E0EF0E0`, `0x0E0EF0E4` | `StreamingPageCount`, `StreamingOrderSearchCeiling`, `StreamingPagesInUse`, `StreamingFreeOrderHeads` |
| `0x0E0EF13C`, `0x0E0EF180`, `0x0E0EF280` | `StreamingSuballocationHeadsCandidate`, `StreamingLongestZeroRunLookup`, `StreamingPrtSetupRecorded` |
| `0x04363C60`, `0x002ED3C0`, `0x002ED4E0` | `TakeStreamingBuddyBlock`, `ReleaseStreamingRange`, `CoalesceReleasedStreamingBlock` |
| `0x08480C50`, `0x08480D40`, `0x083FA550` | `RecordStreamingRangeResidency`, `PrepareStreamingRequestRanges`, `SubmitStreamingResidencyAndReads` |

Canonical IDA was kept read-only for this assignment. The names and comments still need to be applied and reopen-verified by the coordinating writer. [Retail database](../../_decomp/ps5-retail/retail.i64)
