# PS5 retail AMPR memory producer

The renderer's AMPR stage at ELF VA `0x08544375` creates a process-wide streaming memory owner. It initializes a CPU buddy allocator over a **24.359375 GiB virtual span** and separately contributes **6.08984375 GiB of physical capacity** to the console AMM pool. The stage itself creates no backed resource mapping. Later title paths allocate virtual ranges, request backing for active ranges, fill them, and return them for reuse. The existing diagnostic Vulkan pool is a different owner. Since r152 our build runs the stage and the whole allocator stock on the executing base's AMPR (KytyPS5 `libAmpr`); see [Stock allocator on the base's AMPR](#stock-allocator-on-the-bases-ampr). [Renderer continuation](ps5-renderer-continuation.md)

## Position after the native device cut

The current attachment retargets the device call at ELF VA `0x0854399C` to the native device stage and keeps the title's `test al,al` / `int 0x41` after it; no diagnostic stop remains at `0x085439A7` (checked in r152). Native default publications and the CPU defaults island precede this stage in the retail order. The island checks the C++ guard at `0x0E0EF090`. Its cold path calls guard acquire and release and enters `0x08544375` through branches at `0x08544A79` and `0x08544A8B`. The hot path falls through. Two later streaming wrappers at `0x083FA64B` and `0x083FFAE0` read that same guard before entering memory helpers. Treat it as a title guard; AMPR readiness is the stock range byte `0x0E546060`. [Attachment](../tools/title-startup/installers/abi/attach_ps5_arena.py)

The following sequence comes from the retail executable.

1. If `qword [0x0E546058] != 0`, branch to `0x085443CC` and execute `int 0x41`. This is a duplicate-initialization failure.
2. The call at `0x08544382` passes the existing scratch pointer in RBX to `0x04387960`, a wrapper around `sceAmprAmmGetVirtualAddressRanges` with four qword outputs at offsets 0, 8, 16 and 24. Retail ignores EAX, uses the first qword only, sets byte `0x0E546060` to 1 at `0x0854438A`, then stores the base to `0x0E546058` at `0x08544391`.
3. `0x08544398` calls the CPU table initializer `0x040D4CD0`. Then `0x0854439D` calls `sceKernelGetDirectMemorySize`. The call at `0x085443C3` passes `(0, direct_memory_size, 0x185C00000, 0x200000, 1, &local_offset)` to `sceAmprAmmGiveDirectMemory` through `0x04387980`. The offset at `[RBP-0x230]` is an output from the kernel call. The continuation consumes fresh globals and later rewrites the scratch record. It has no dependency on the returned offset or success-path EAX.
4. `test eax,eax` at `0x085443C8` tests the full 32-bit result. Zero goes to `0x085443CE`. Any nonzero value reaches the same trap as the duplicate-owner check. The trap instruction itself falls through if resumed, so make this failure terminal in the diagnostic. The enclosing initializer has no AMPR status return. [Retail import inventory](../evidence/ps5-library-sites.tsv)

## Title-owned table and lifetime

| ELF VA | Contract and evidence |
|---|---|
| `0x0E546058`, `0x0E546060` | AMM virtual base and range-enabled byte. Pointer tests at `0x00095AFD`, `0x000C73CE` and `0x002ED3CA` use the half-open interval `[base, base + 0x617000000)`. When the byte is clear the interval is empty. Span-validation paths such as `0x08480C80` also check the end of the requested slice. Neither the provider's end output nor its multimap range sets this size. Since r152 the stock stage writes both cells from the base's `sceAmprAmmGetVirtualAddressRanges` result (Kyty reference run: `0x806xxxxxxxx`). Census of the canonical database: the base is referenced at 604 sites in 211 functions; 204 functions only classify pointers; 7 also touch the legacy table at `0x0E0EF0D0` (`0x002ECBF0`, `0x002ED3C0`, `0x03004DA0`, `0x035C18D0`, `0x08480C50`, `0x08480D40`, `0x084DF9E0`) and 4 touch only the table (`0x002ED4E0`, `0x040D4CD0`, `0x04363C60`, `0x08480BF0`). |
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

The pinned AnyPS5 revision `184c5100c16702818cf09639a47ff1b17024943a` supplies kernel ABI corroboration only. Its `sceAmprAmmGiveDirectMemory` takes the six arguments above, accepts usage 0 or 1, returns an integer, and with usage 1 contributes the allocated physical offsets to the AMM pool. Its range API reports ordinary start/end and multimap start/end. Its ordinary and multimap reservations are 256 GiB and 32 GiB in that provider. Those are provider values. No runtime-observed retail base is established by this investigation. [AMPR exports](../external/AnyPS5/core/libs/prx/libSceAmpr/Export.cpp) · [Kernel ABI implementation](../external/AnyPS5/core/libs/prx/libkernel/Apr/src/Apr.cpp)

## Stock allocator on the base's AMPR

Since r152 the stage at `0x08544375..0x085443CE` runs stock on KytyPS5: `0x08544382` calls the `sceAmprAmmGetVirtualAddressRanges` wrapper `0x04387960`, `0x0854438A`/`0x08544391` publish the range byte and base, `0x08544398` initializes the buddy table through `0x040D4CD0`, then `sceKernelGetDirectMemorySize` and `sceAmprAmmGiveDirectMemory` (`0x085443C3` -> `0x04387980`). The installer only verifies these bytes (`attach_ps5_arena.py`, same digest the retired bridge checked). Every later allocation is the title's: TakeStreamingBuddyBlock `0x04363C60`, ReleaseStreamingRange `0x002ED3C0`, CoalesceReleasedStreamingBlock `0x002ED4E0`, the 4 KiB sub-allocation at `0x08480BF0`, PrepareStreamingRequestRanges `0x08480D40`. Its only console half is the residency recording at `0x08480C50` (MapAsPrt once, AllocatePaForPrt `(va, size, 12, 0xF2)`, UnmapToPrt) into an AMPR command buffer, which Kyty's `libAmpr.cpp` implements together with the APR read command buffers. The AppApr bank (`0x06F65748`, check at `0x06F656AD`), its lanes, the first streaming slab (`0x06542BCC` -> `0x08AE8BC0`) and its release, the startup header and mounted payload reads, the alternate worker's scratch scope and the TXD scatter reads all run stock as well.

Why: the native owner (`streaming_memory.rs`, `startup_stream_scratch.rs`, `startup_apr_bank.rs`) was written for AnyPS5. It replaced the allocator above its primitives and kept diverging from it. On the Kyty base the stock path is proven: the unmodified title passes the landing screen and intro and shows the loading-screen artwork (reference run `target/ps5-kyty-stock150.log`; probes saw PrepareStreamingRequestRanges, TakeStreamingBuddyBlock orders 0xd/0xe, ReleaseStreamingRange in the `0x806xxxxxxxx` range, CreateRetailStreamingTextureBacking `0x03004DA0` from ProcessRetailDeferredStreamingReleases `0x002EDA50`, and RecordStreamingRangeResidency mode 0 on 0x10000-byte pages). Our r1471..r1478 boots stopped because the native admission refused the stock partial releases (tail then head of block `0x1041abe0000`) and because the trap at `0x002EDA8A` stood in front of the deferred streamed-texture work that the stock table serves.

Native GPU consumers stay native and are keyed by the title's address and size, read only inside the title event that owns the bytes:

| Consumer | Key | Lifetime event |
|---|---|---|
| TXD/DWD views (`sv-prim` `startup_txd_ingress`, `startup_txd_pins`) | node rows `{region, base, bytes}`, dictionary root, texture record | Stock relocation callback at `0x08AE5506`: detile copies the texels out before it returns |
| Plain allocation module relocation | store identity, node row | Stock no-op callback; nothing is read |
| Bink decoded planes (`startup_bink_planes`) | cfg `+0x10/+0x18` staging address and size | Codec completion callback copies rows into upload staging |
| Mode-two class-zero span (`startup_class_zero`) | `[E639D00]` base, capacity, token | Between stock commit `064D31CF` and release `064E4FB4` |
| FXDB init catalog (`skylinevice_capture_effect_stream` / `decode_startup_effect_stream`) | mounted stream `{device, handle}`, path | Read return hook copies the title buffer before stock frees it |
| Full FXDB (`skylinevice_load_full_effect_member`) | stock device read into a native buffer | The read returns into native memory |

The legacy descriptor pools still check that they do not overlap `[base, base + 0x617000000)` read live from `[0E546058]`.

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

Canonical IDA was kept read-only for this assignment. The names and comments still need to be applied and reopen-verified by the coordinating writer. [Retail database](../_decomp/ps5-retail/retail.i64)
