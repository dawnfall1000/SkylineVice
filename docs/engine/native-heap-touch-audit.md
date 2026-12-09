# Heap audit report (static, read-only)

Tags: **[R]** read from code (file:line or pseudo-C file), **[I]** inferred. Companion table: `sites.tsv`.
Scope read: sv-prim texfamily (backing/view arms, retire cuts, cpu-lock), grid roots / C08 / row181, legacy descriptor pools, deferred graph records, frame-end deferred, regular owner retire, heap slab provider + retire, AMPR provider, native-streaming IOCP, label pump, thread spawn census. Not read in depth: keyedtarget, keyedextra, txd_ingress, effects, rawview pool/misc (grep only; no title alloc/free call found there).

## Ranked risks

### 1. DOUBLE-FREE-RISK: native embedded aux record has +0x11 bit 1 set, so stock `002F2630` frees the interior pointer `backing+96` (high)

Native code [R] `crates/sv-prim/src/startup_prim_texfamily.rs:1842-1850` (`build_fresh_backing`, aux closure):

```
let rec = p + 96;                  // embedded aux view, backing block is 96+32 = 128 bytes (line 1808)
wr::<u16>(rec + 16, 532);          // 0x0214 -> byte +0x10 = 0x14, byte +0x11 = 0x02
wr::<u8>(rec + 16, tk);            // only byte +0x10 is rewritten; +0x11 stays 0x02
```
Nothing later clears `+0x11`: `view_record` writes only byte `+0x10` (lines 2116-2124) [R].

Stock constructor [R] `target/pseudoc/01/01BC7E10.c:237-244` builds the same embedded aux (flags&8, `[v13+40] = v13+96`) with
`*(_WORD *)(v13 + 112) = 20;` i.e. u16 `0x0014`: byte `+0x11` is **0**. The value 532 (0x0214) is what stock uses only for *separately allocated* 32 B view records (`002F4EF0.c:1064`, `1623`, `002E2040.c:3768`) [R], which is also what native uses correctly at texfamily.rs:2116.

Stock destructor [R] `target/pseudoc/00/002F2630.c` (`DestroyRetailResourceRegistrationAndAttachedView`), after `LABEL_11`:
```
v13 = *(_QWORD *)(a1 + 40);                    // the aux view
if ((*(_BYTE *)(v13 + 17) & 2) == 0)  { slot0 == ResetRetailTextureAuxiliaryVtableOnDestruction -> no free }
else { v15 = vtable[1];
       if (v15 != DeleteRetailAuxiliaryViewShell) call v15(aux);
       else { ... (*(*allocator + 16))(allocator, v13) ... }   // owner->free(p+96)
```
Slot 1 of the aux vtable (`0A398DE8` RetailAuxViewDeletingDestructor) resolves to `003A4C90` = `RetailTlsAllocatorFree(a1, 32)` [R] (`_decomp-text/ps5-retail/comments.tsv:191`: "0A295F58 and 0A398DE8 resolve here"; `003A4C90.c`). So for a native backing with flags&8, destroying the backing runs stock `002F2630`, which frees `backing+96` (an interior pointer of the 128-byte block) and the stock destructor then frees `backing` itself. Retire cuts only drop registry state and replay the stock window [R] (`texfamily.rs:4121-4140`, installer `attach_ps5_prim_texfamily.py:100-130`), so nothing prevents this.

Why it fits the observed symptom [I, consistent with `docs/engine/ps5-main-heap-slab.md`]:
- The block size 96+32 = 128 B is the same class as the failing 128-byte grow at `021A18DE`.
- `00121560` pushes the pointer onto the page's free chain and bumps the page free count without checking that it is a block start (doc, "Free"); `AllocateFromConfiguredMainHeap` maps 128 B to class 9 (`0078B340.c`). Each destroyed native backing adds two frees (one real, one interior) to its page, so the free count can reach blocks-per-page while blocks are live; the page then goes through `00121380` back to the parent and is reused (file data), later the chain/hazard slot hands out blocks from it twice, once at an odd offset (`backing+96`), and the later free asserts at `003A4E36`.
- The 0x40-byte root records of C08/grid roots do not have the problem: `root_record` writes u16 `0x14` at aux+0x10 (`startup_row180_c08_triple.rs:160`, `startup_prim_grid_roots.rs:330`), matching stock [R].

Still missing (one fact each):
- That the stock path really reaches `002F2630` for a native flags&8 backing in a failing run (the cuts at `002F2630` entry and inlined copies 2EF1A0/C8C3A0/C94A80/626C080 replay stock afterwards [R]). Static reading says yes; a run would only confirm it.
- No `Site38` (`003A4C90` sized free) interplay: `which 0` retire runs before the stock free and only removes the registry record [R], so it does not stop it.
- Single-line check for the orchestrator: IDA bytes at the aux `+0x10` store in `01BC7E10` (pseudo-C shows `*(_WORD*)(v13+112) = 20`).
Candidate change (not applied, [I]): store `0x0014` (byte+0x11 = 0) for the embedded aux in `build_fresh_backing`, keep 532/788 only for separately allocated records. Also check `rebuild_backing` (texfamily.rs:1905-1990) does not rewrite `+0x11` of an existing inline view (it reads `inline == p+96` and calls `write_entry_fields`, no write at rec+17 seen) [R].

### 2. LATE-WRITE-RISK: AMPR WriteAddress / result writes with no validation at execution (medium, unknown destinations)

[R] `ampr_provider.rs:885-889` stores `value` (8 bytes, `AtomicU64`) to a title address on the "ampr-apr"/"ampr-amm" thread; the address is checked only for `!= 0` and 8-alignment when recorded (`1095-1100`). `838-843` writes `{code, offset}` to the `result` pointer given at `apr_submit`, which was checked `writable()` only at submit (`1248`). If the title releases the cell (a heap block that is later reused as a slab free-chain link or page header) before the engine thread runs the command, the first 8 bytes of that block are overwritten. This matches "free-block link / page header clobbered" but needs the producer census [missing: which title objects supply WriteAddress/WriteCounter/result addresses; not derivable from this crate]. [I] Real hardware writes quickly; our engine threads run later (queue, 100 µs poll `ampr_provider.rs:779`), so a title that releases the cell right after posting the submission would behave differently.

### 3. LATE-WRITE-RISK: sv-label-pump label writes (medium-low)

[R] `startup_sync_owner.rs:494-509, 526-545`: thread "sv-label-pump" stores retired label values to title addresses taken from the title's command streams, guarded only by `plausible(address, n)`. Same pattern as #2: safe only if the title keeps the label memory alive until the label retires. [missing: label provenance (pool vs heap).]

### 4. Unknown-equivalence frees on Vulkan-exhaustion arms (low; only on failure)

- `texfamily.rs:2087-2094` (view exhaustion, `existing != 0`) and `3524-3532` (`backing_failure_null`) call `003A4CA0` natively and return DONE so stock does not free again. They are equivalent to stock only if the stock free branch (`01BC9E64` / `01BCAAD2` / `01BCC11E`) is taken under the same condition as native's `existing != 0`; and in `backing_failure_null` the stock destructor would also have freed the aux (see #1). [missing: the stock branch conditions]
- `startup_row180_c08_triple.rs:300-335` rollback: `view_destroy(01BC9F00)` then `free(root)`; unknown whether `01BC9F00` releases the root. Only on failure.

### 5. Allocator choice of native allocations (informational)

[R] `texfamily.rs:1589-1602` `engine_alloc` calls vtable slot 0 of the object at `[RendererTailFallbackAllocator]`, not `005D0100` (thread allocator `fs:-0x140`, falling back to the same object, `005D0100.c`). Stock frees through `RetailTlsAllocatorFree` which asks the thread allocator, the AMPR range (silently ignored), then walks the allocator list (`003A4CA0.c`). [I] A block from the fallback allocator freed on a thread whose current allocator differs is found by the list walk; not a double free, but if the fallback object were not in that list the free would hit the INT 41 assertion. Allocator objects 0E0EFB40 and `RendererTailFallbackAllocator` identity not verified here.

### 6. Safe sites (no native free of stock-freed blocks) [R]

- Grid roots / C08 / row181 records (alloc 005D0100, stock destroys once; aux flag correct).
- Legacy descriptor pools (single stock shutdown free, writes bounded by n*(stride+4)).
- Deferred graph records: thunk resumes at `025D7738`, after stock memcpy/free/store, native frees old once (`025D7700.c`).
- Frame-end: bucket-allocator slot-2 free once, table zeroed; deferred ring consumer cursor advanced under the ring lock.
- Regular owner retire: stock `039CED00` skipped, stock `003A4CA0(owner,0x28)` kept.
- Texfamily retire cuts: registry only, then stock replay.

## Thread question (3): WRONG-THREAD-RISK

[R] Host threads in non-test code: `ampr-amm`, `ampr-apr` (ampr_provider.rs:726), `archive-iocp` (iocp.rs:143), `sv-label-pump`, `sv-stderr-*`, `sv-pad-record`, and env-gated `sv-heartbeat`/`sv-null-sink`. None calls title allocator, free, or lock code: they write plain bytes (AMPR, labels), call provider exports (`libkernel.prx` bridge fns, `9BcDykPmo1I` errno), or only read. All title alloc/free/lock calls in `crates/` are inside hooks on the calling title thread (`frame_ring_lock` callers are title-thread hooks). No code writes the thread identity cache (`fs:-0x10/-0x08`), the current allocator (`fs:-0x140`) or the TLS init flag (`fs:-0xA90`): grep over crates found only `tls.sub(0x20)` and `tls.sub(0xa40)` writes (camera/axis, `startup_output.rs:6083-6097`). Verdict: no WRONG-THREAD site found. [I] A foreign-thread cause would have to come from the base (Kyty thread setup), not from a crates/ caller.

## AMPR provider, direct answers [R unless marked]

- Can a read complete into its destination after the title cancelled it or released/unmapped it? There is no cancel path for APR submissions (no export maps to `IocpReader::cancel`). Reads are issued and fully reaped inside `ReadState::execute` (`ampr_provider.rs:693-696`) before the engine thread runs the next command or marks the submission complete (`808-846`); `WriteAddress`/counters/result writes therefore follow the data. A late write exists only if the title releases the destination before its own completion signal (title protocol; the provider holds no lease or pin) [I]. Narrow gap: `reap_one` on `Err` clears `owners` (`626-631`) while the I/O thread may still hold an operation, and `writable(destination)` is checked once per read at the start of `execute` (`651`), not at completion (TOCTOU with AMM decommit on the other engine thread, `290`; that fails the read or faults, it does not hit the heap).
- Bytes written larger than requested? No. `readable = min(op.size, file_size - file_offset)` (`650`), chunks `<= readable - done` and `<= 16 MiB` (`659`), `IocpReader::admit` rejects `len > writable_len` (`iocp.rs:257`), `ReadFile` is called with exactly that length (`iocp.rs:466`). The raw handle is opened with `FILE_FLAG_OVERLAPPED` only, no `NO_BUFFERING`, so no sector rounding (`sv_kyty_bridge.cpp:436, 475`). No range coalescing exists in the provider (only disjoint-destination batching, `790-797`). Package members are limited to the member size (`AprFile.size`). The synchronous fallback also clamps (`sv_kyty_bridge.cpp:535`).
- Are destinations heap blocks rather than the streaming window? Nothing restricts them: `read_file` accepts any `destination <= 0xF000_0000_0000` (`1133-1134`) and `execute` accepts any committed RW range (`109-138`). Whether the title ever points an APR read at a heap block depends on the title-side callers of `MQ16-QdKv7k` (not enumerated here). [missing: static census of APR read producers; the corrupted page contained archive directory records, which may come from the base's sceKernelRead path instead]

## Slab memory provider (0847EC30 cut), direct answers

- Can two claims overlap? Not within this registry: `validate` checks overlap against the previous and next live slab under the registry mutex held across the host call (`startup_heap_slab.rs:63-110`), alignment 64 KiB, overflow. A second thread reading the same bump value gets `Overlap` and takes the stock failure edge [R]. Ranges mapped outside this registry (title's own `sceKernelMap*` via the base, AMPR window, startup arena at 0xFA0000000/0xF000000000) are not checked here; constants do not overlap (tests, `slab.rs` observed ranges) [R], but the host mapper source (`skylinevice_fixed_host_arena_nid_no_patch`) is not in this tree [missing].
- Can a retired slab be handed out while the title uses it? The only release path is the destructor cut at `08486110` (`startup_heap_slab_retire.rs`), which validates the exact (base,len) pairs and zeroes the object's fields after release [R]; it is a shutdown destructor [I], so no mid-run reuse comes from this provider. The slab provider does not touch the title heap's 16 KiB page bookkeeping: pages inside the slabs are managed entirely by title code (`0004FA10`, `00121380`), so a double handout of a page inside a live slab cannot originate here [I]. Unknown: whether the host mapper returns zeroed, fully committed memory for the whole slab (page headers/bitmap assume zero).

## Not proposed
No boots or probes. Highest-value static follow-up: confirm the byte at aux+0x10 in `01BC7E10` and trace stock callers into `002F2630` for backings created by `texfamily` with flags&8.
