# Round 21 p11 handoff: native memory ownership (branch restructure/r21-p11, worktree D:/SkylineVice-wt/r21-p11)

## Result
The four briefed sites are all inside two engine allocators plus the row 252 planner; only one allocator was really uncovered. Base `restructure/r21` coverage:

| site | owner function | base state |
|---|---|---|
| `08AAF3DC` AllocateDirectMemory, `08AAF402` MapDirectMemory (+ Reserve `08AAF3B5`) | `08AAF360` InitializeRetailFixedCpuResourceArena (13 MiB @0xF000000000) | COVERED: `attach_ps5_arena.py` replaces the 3-call window at RVA `08ABF3B5` with `sv_core::startup_resource_arena::backing`. Census "uncovered" is stale. |
| `08530E40` Reserve, `0853111D` MapDirectMemory2 | `08530C20` PlanAndMapTransientRendererResources | COVERED when row 252 answers 1: `attach_ps5_row252_placement.py` cuts call `0852FEF2` and skips the slot body (no VA reserve, no page map). Stock sites stay only on the stock path. |
| `0847EC6C/EC91/ECC2` (not in the 4 briefs, same three imports, 4 callers in `041C5820`, 5 slabs = 4.7 GiB in M000..M003) | `0847EC30` engine heap-slab map | UNCOVERED on base. **New owner here.** |
| `0655B019/B042/B06A` | `0655AFE0` InitializeStartupDirectMemoryArena (20 MiB @0xFA00000000) | UNCOVERED: `skylinevice_startup_arena_backing` is exported but no installer cut calls it. Next cut. |
| `03E0FBA3` AllocateMainDirectMemory loop | `03E0FB40` AllocateRendererMainDirectPages (11648 pages, 13648 Trinity) into `0E3D1F50` | Offsets are only read by `0853111D`; no memory needed once row 252 owns placement. |
| `08517D09/D35`, `0851DA37/DA87` Mprotect/VirtualQuery/Mtypeprotect | `08517CA0` InitializeAgcDeviceState | Permission-only on console mappings; no native memory. |
| `062E604C`, `062E6132` AllocateMainDirectMemory | `062E5F50` CreatePsmlReconstructionContexts | Not observed in menu-x1/startup-a2; needs a census row (p15/p16). |

## Ownership map
`target/census/memory-ownership-map.tsv` (copy also in D:/SkylineVice/target/census/), generator `tools/census/memory_ownership_map.py` (`python -I tools/census/memory_ownership_map.py --data D:/SkylineVice`). Per engine producer: native class from menu-x1 + startup-a2 memory-consumers.tsv (62,384 + 110 rows), plus the allocator entry table and per-primitive owner pointers.

Menu-x1 consumer bytes by native class: device-local images 3735 MiB (17,246 images, GPU-written or unclassified), CPU-written GPU-read images 654 MiB (2,626: staging slice from `vk_upload_ring`, resource stays DEVICE_LOCAL), unclassified images 20 MiB (default device-local), buffers: 76 MiB undetermined (1,340 structured/typed: device-local storage buffer + upload slice), 8.4 MiB GPU-written, 1.8 MiB CPU-initialised (39: persistently mapped host-coherent). Readback class: none observed in either table. 16,553 images have no creation hook (transient/keyed/late placement; they follow row 252 / keyed-target owners).
Mappings (41,084): 607 pools that carry GPU-written consumers (M000/M001 hold 1,161 consumers, 538 MB) need no native memory themselves because each consumer owns its device-local resource; 3,629 host-visible CPU-only mappings and the 34,276 with no tied consumer (6.3 GB, incl. M002/M003 and the 26 GiB reservation M012 children) become host heap slabs or address reservations committed on first touch. The unified-memory pool is gone once heap slabs are plain host memory and GPU resources are keyed per producer.

## Owner API (new)
- `sv_core::startup_heap_slab` (new file): `claim(hint, bytes, kind) -> Result<base, SlabError>`, `claim_with(host, ..)` (tests), `release_with`, `live_slabs()`. Registry `static SLABS: Mutex<BTreeMap>`; honours the engine bump hint exactly; rejects empty, unaligned (64 KiB), overflow, overlap before calling the host mapper. Host mapper = the loader's checked fixed host mapper (`skylinevice_fixed_host_arena_nid_no_patch`, same one 08AAF360 uses); no AnyPS5 memory change.
- Export (documented addition): `skylinevice_engine_heap_slab(bytes: usize, kind: u32, bump: *const usize, out: *mut usize) -> u32` in `crates/skylinevice-arena-host/src/lib.rs` (1 = claimed and `*out` set, 0 = stock failure edge). Row added to `tools/restructure/arch-exports.tsv`.
- Installer `tools/title-startup/installers/abi/attach_ps5_heap_slab.py` (`install_heap_slab`, `EXPORTS`): one detour over `0847EC62..0847ECCB` (0x69 bytes, byte-checked with 5 anchors), success rejoins `0847ECCB` (stock bump + canary), failure takes the stock `INT 41; xor eax,eax; -> 0847ECD9` edge. Window contains no external jump target (the stock failure stubs at ECF4..ED03 become unreachable).

## Locks
`SLABS` is a leaf mutex; the host mapper is called under it (loader range-tracker lock is inside, never calls back). The title already serialises 0847EC30 callers on the init path. Poisoned lock returns `SlabError::Poisoned` (thunk -> failure edge). No other owner touched.

## Tests (all run, no boot)
- `cargo test -p sv-core --lib` (CARGO_BUILD_JOBS=2): 3 passed (bump order + overlap, bad requests never reach the mapper, mapper failure leaves no entry and release is exact).
- `cargo check -p skylinevice-arena-host`: ok (existing warnings only).
- `PYTHONPATH=tools/title-startup python tools/title-startup/tests/abi/test_ps5_heap_slab.py`: OK (stock bytes of window and anchors match `_decomp/ps5-retail/eboot.elf`, thunk rejoin targets, ABI regs, changed bytes rejected).
- Not run: `arch-check.py` (tree_sitter missing here), arena x64 fixture on a real mapping, any boot.

## Integration lines (not applied; shared files)
1. `tools/title-startup/installers/abi/attach_ps5_arena.py`: `from installers.abi.attach_ps5_heap_slab import EXPORTS as HEAP_SLAB, install_heap_slab`; add `*HEAP_SLAB` to the export-name list near line 440-460; call `install_heap_slab(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)` after the 08AAF3B5 block (same signature as `install_row252_placement`).
2. `tools/restructure/arch-exports.tsv`: row already added (line number of lib.rs export is 494 on this branch; refresh with `arch_exports_refresh.py` after merge).
3. `crates/sv-core/src/lib.rs`: `pub mod startup_heap_slab;`; `startup_resource_arena.rs`: `host_backend`/`FixedHostArena` made `pub(crate)` (both already in this branch).

## Risks / not verified by boot
- Assumes the loader's `GuestArenaContains` covers `0x1000000000..0x10FFFFFFFF` and the 26 GiB-class ranges as AnyPS5's reserve did. If it declines, the thunk takes the failure edge (stock aborts the same way): verify once on the first boot after wiring; if declined, fall back to replaying stock by not wiring.
- Slab protection flags (0xF3 vs 0xD3) are ignored: slabs are host RW.
- Memory is committed eagerly (stock Map also committed 4.7 GiB virtual); lazy commit by first touch is the next refinement once the mapper supports placeholders.

## What remains / next cut
1. Wire `0655AFE0` to the same owner (fixed hint 0xFA00000000, 20 MiB, same window shape) or to the already exported `skylinevice_startup_arena_backing`.
2. Memory classes for the 1,340 "undetermined" buffers (p2/p6 owners decide CPU writers).
3. Census rows for `062E5F50` AllocateMainDirectMemory sites.
4. Readback class has zero observed rows; no owner needed until a producer shows up.

IDA names queued: `target/ida-queue-r21-p11.json` (EngineHeapSlabMapReserveAllocateMap 0847EC30, bump cell 0AAF1C00, heap allocator table init 041C5820, window name). Private headless copy at scratch/ida-ro/p11 is deleted. Canonical DB not written.
