# Picker guard providers and allocator wait order

## Result and scope

**The guard provider is identified; global progress and selected-allocator closure are not certified.** The title's libc guard imports are implemented by its original LLE `libc.prx`, not by AnyPS5 GuardSupport and not by a missing Kyty HLE stub. That guest implementation uses Kyty libkernel POSIX mutex/condition-variable providers. The semaphore lane separately uses Kyty's real semaphore provider. Source-pinned selected method and lock edges are below. `deadlock_safe_capture_schedule_closed`, `all_lock_holders_progress_closed`, `selected_allocator_for_every_snapshot_closed`, and `production_borrow_issuer_exists` remain **false**. No production source token constructor is authorized.

This is the read-only provider/order prerequisite into `t_44a1cac6`, then `t_37f7eab5`. Parent research is exact `e8fa0c0cd8dbd0665f9eef481cc47e1de3f37062`; runtime source is `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. The private branch merges the parent; consumers should cherry-pick the final five-file evidence commit, not import its unrelated merged runtime ancestry. No runtime, installer, other contract, IDA database or main-tree file is edited. No tests/build/boot/GPU/window execution. The original ELF SHA256 is `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All title addresses below are original 1.0 ELF VAs; **libc addresses are explicitly a separate module**.

`evidence.json` retains original FDE starts/ends, full-decode checks, hashes, small-function bytes/disassembly, transfers for larger FDEs, selected guard/diagnostic windows, exact allocator relocation cells, provider census rows/hash, source-export hashes and missing-export names. Entry evidence is not an installer/trampoline window. Static results do not observe loaded modules, contention, dynamic TLS selection, or execution.

## 1. Actual guest libc, with artifact joins

Original 1.0 dump carrier `F:/GTAVIPS5/sce_module/libc.prx` has SHA256 `430e152a06d41aa60d87a24aca478e5194f508da6928cef3ffef4e2b71539a5d`; package-member carrier `target/pkgfs-cache/v1002-eboot/sce_module/libc.prx` has SHA256 `710d3be3f095a58a8edb84a45179b241a6d3a62b452fe60e4d4bcd695f967045`. Their carrier magic differs. The collector reconstructs the original SELF segment layout without executing it and compares every file-backed PT_LOAD byte with the already extracted ELF `target/ps5-boot-input/sce_module/libc.prx`, SHA256 `44794f95e141ecdec30eb228abe80f0d1352f6aa0b03cf8a6a51cd8f66f626b2`. Carrier/container identity, reconstructed identity and loadable-byte equality are recorded separately; this is not whole-file hash equality.

The runtime loader at `7cefa165:third_party/KytyPS5/src/loader/runtimeLinker.cpp:1376–1379` loads `/app0/sce_module/libc.prx` before `RelocateAll`. `tools/boot/run-kyty.ps1:5–21,163–169` selects the original dump/package PRX, rejects converted PE modules, and stages the supplied main ELF separately. That joins the actual configured LLE route, not a stand-in provider. The available Kyty executable is independently hashed; **there is no build/loaded-image receipt here proving that executable was compiled from these source blobs**. This remaining deployment identity obligation is not silently promoted to a runtime witness.

Original dynamic symbols:

| Title PLT / NID | Guest libc export | Size |
|---|---|---|
| `08F66530` / `3GPpjQdAMTw` | `libc:00081460`, `3GPpjQdAMTw#D#A` | 166 bytes |
| `08F66540` / `9rAeANT2tyE` | `libc:00081510`, `9rAeANT2tyE#D#A` | 105 bytes |

Thus the historical `boundary.tsv` status **missing** means missing from that HLE census, not absent from the executing guest module. The raw original census rows and hash remain in the receipt rather than being rewritten.

### Guard algorithm and provider lock ordering

Acquire locks global `libc:0019A7A0` through PLT `libc:00115810`. It checks the guard's low byte. If initialization is pending (`guard & FF00`), `libc:000814B0` waits on condition variable `libc:0019A7A8` with that mutex and loops. If not initialized/pending, it writes guard qword `100hex` at `libc:000814D2`, unlocks global mutex at `libc:000814E0`, and returns1. The initializer therefore **does not retain the global libc mutex** while executing title initialization.

Release re-locks the global mutex, writes guard qword1 at `libc:00081530`, unlocks at `libc:00081537`, then broadcasts at `libc:00081547`. Nonzero pthread errors reach libc's diagnostic function and UD2. This is not a successful synthetic guard result. Same-guard recursive initialization would wait on the still-pending guard; the provider does not invent a recursion escape.

The guest PLT/GOT/RELA join is exact:

| libc PLT | NID | Kyty libkernel owner |
|---|---|---|
| `00115810` | `7H0iTOciTLo` | `Posix::pthread_mutex_lock` |
| `00115820` | `2Z+PpY6CaJg` | `Posix::pthread_mutex_unlock` |
| `001159C0` | `Op8TBGY5KHg` | `Posix::pthread_cond_wait` |
| `001159D0` | `mkx2fVhNMsg` | `Posix::pthread_cond_broadcast` |

The dynamic module/library ID records are decoded as well as the NIDs: title `#A#B` guard imports mean `(libc,libc)` and guest export `#D#A` means that same pair; libc pthread imports `#A#B` mean `(libkernel,libkernel)`. Binding is `7cefa165:third_party/KytyPS5/src/libs/libKernel.cpp:3578–3583`, under the libkernel/library namespace. The duplicate registrations at2384–2396 are instead under `(Posix,libkernel)` and are not this import key. `runtimeLinker.cpp:1464–1511` resolves the complete `(NID,library,module,type)` key, HLE first and then LLE program exports. There is no guard-NID registration in the pinned libc/libkernel HLE source. The raw identity-tag records, complete keys and resolver excerpt are retained. `kernel/pthread.cpp:1237–1369,1729–1754,2972–3024` shows native ownership, FIFO mutex handoff, condition waiter insertion, actual mutex unlock before sleep, and reacquisition after wake. Condition-variable internal lock is released before reacquiring the logical mutex. Static object creation (`1391–1461`) uses host bookkeeping and module lookup, not title allocator callbacks or a renderer kick. POSIX wrappers retain original error conversion.

This identifies the **direct synchronous provider-call graph**, but does not close all provider-holder progress. Lazy pthread creation takes the static-object mutex and then `RuntimeLinker::FindProgramByAddr` takes the linker mutex (`pthread.cpp:1407–1420`, `runtimeLinker.cpp:1580–1603`). Conversely `StopAllModules` holds the linker mutex while calling guest fini through `StopModule`, which then invokes `PthreadDeleteStaticObjects` and takes the static-object mutex (`runtimeLinker.cpp:1623–1665`, `pthread.cpp:970–974,1463–1464`). This gives a concrete static-object→linker versus teardown linker→static-object inversion if those lifecycles overlap; no overlap or deadlock was observed. It must be excluded by an actual lifecycle/join proof, not by assuming guards were already warmed. Neither provider directly requests a renderer kick, but a guest fini under the linker lock is an actual foreign callback frontier. Arbitrary signal/APC handlers are also not certified. Provider polling comments deliberately allow guest signals to run when waits return; do not interpret an absence of an explicit callback in these bodies as a proof of all asynchronous reentrancy.

## 2. Shared title guards and pre-reset exhaustion

The collector scans every original executable segment for RIP-relative references to `ADB71E0`, `E639FF0`, and `E639FD0`, validates candidates by complete decoding from their original FDE entries, follows original register moves from the RIP address into RDI, and retains each recognized acquire→release or diagnostic lock→unlock window. The final extraction contains **310 fully decoded original FDEs**, **1,752 RIP-reference rows**, **513 initializer windows** (436 policy /77 diagnostic-init), and **77 diagnostic lock windows**. All explicit address-reference classifications are retained and checked; unrecognized address provenance fails this source-pinned collector. There are269 available pseudo-C source hashes and41 explicitly missing exports. This is not the solved 22-ingress or scheduler-builder census. Search scope is explicit RIP displacements (including imm8/imm16/imm32 suffixes), not arbitrary escaped aliases or computed pointer writes.

For **every recognized ADB71E0 successful initialization window**, the next call after acquire is release; intervening instructions publish the selected original static policy pointer. Most select both candidate addresses in the window; `061DE05A/061DE09B` inherit the default-object register from before acquire, so the narrow window is not its independent object-origin proof. The collector also asserts that the only jump within each initializer span is the acquire-result-zero skip, not an arbitrary out-of-window tail. The two windows in `01EB2ED0` are not the only title users. The selected virtuals execute after guard release, as established in the parent. Shared successful initializer progress therefore does not require closed source admission in these recognized windows. The provider may still wait while another initializer runs; it is not unconditionally nonblocking.

Pre-reset calls `0036E765/7B2 → 014A8520(size,0,1,0)` retain their original CAS-bump fast path. Exhaustion takes guard `E639FF0`, initializes the recursive lock, releases the guard, then locks `E639FD0`. Recognized other users of that lock are retained too. Their recognized critical sections reach **INT41 before unlock**, without an intervening title callback. The lock can block at `00001050 → 0847E1B0 → 00E8C1F0` before the current thread reaches its trap. A lock holder paused/fatal at INT41 is not a guaranteed progressing holder. No future renderer kick is accepted as capacity release, and no diagnostic failure is converted into successful allocation.

The exact progress obligation is therefore split:

* Successful selected guard initialization: the recognized initializer windows and provider bodies have no synchronous source-admission dependency.
* Class0 snapshot allocation: a separately proved available-capacity/publication schedule would avoid this failure lane. **No such all-snapshot capacity certificate is supplied here.** If the original failure lane executes, preserve its lock/trap/retry semantics and do not claim a bounded successful seal.
* Guard/semaphore pool initialization `00E8C1F0` creates semaphore handles under guard `E0EF978`, then releases it before waiting. The calls at `00E8C2F8/39A` use a null timeout. `libkernel` NIDs `188x57JYp0g`, `Zxa0VhQVTsk`, `4czppHBiriw` join to `KernelCreateSema/KernelWaitSema/KernelSignalSema` at `kernel/semaphore.cpp:236–257,271–289,313–331`. `Wait:177–234` sleeps until signal/cancel/delete; polling does not create count or satisfy the wait. `Signal:128–175` supplies counts and wakes eligible waiters. The host mutex is released while sleeping; that is not proof of guest lock-holder progress.

## 3. Post-reset bounds allocation is a distinct source scope

The ingress copy/reset seal ends after `0036E4CA`. World/bounds reads begin at `0036E4D1`; their read admission still spans `0036E7E7 → 0385A1C0`, getter invocations and final output publication. Ending the queue seal is not permission to drop world referent protection.

`0385A1C0` allocates `32*n` aligned16 through `005D0100`, initializes/copies rows, frees old storage through `003A4CA0`, writes u16 capacity and pointer. The original null behavior is unchanged: individual row stores check their computed destination; it still publishes unchecked allocation result, and later nonzero offsets need not remain null-safe. No fake allocation or success path is authorized.

`005D0100` selects current allocator `[fs:0-140hex]`; only when null does it publish fallback `[E7911A8]` to TLS (`005D0180/190`). Configured initialization `041C5820` publishes table0 (`E7911B0`) to fallback and installs **E0EFB40 → A3D90C8** as the main-heap object. This proves default publication, **not that an inherited non-null TLS scope equals main heap at every picker snapshot**. Immediate wrappers `0627ABD0 → 0645C4D0 → phase+90` do not force that allocator. Shutdown `044960D0` clears fallback to null at `0449624F` (its temporary bootstrap heap does not become an all-snapshot fallback proof); the configured constructor alone does not close shutdown/lifecycle selection.

Verified original main-heap slots (RELA cells, not guessed adjacent tables):

| Offset | Cell | Method | Order consequence |
|---|---|---|---|
| +0 | A3D90C8 | `0078B340` | size/alignment selects slab `0004FA10` or large `000F1E00` |
| +10 | A3D90D8 | `00121560` | slab CAS/retire or large-block free |
| +30 | A3D90F8 | `044960C0` | INT41/RET leaf, not allocator recovery |
| +D0 | A3D9198 | `00892C00` | range/bitmap/header reads; no call or wait |
| +E8 | A3D91B0 | `03C54E50` | total-size key read; no call or wait |

Large allocation/free (`000F1E00` / `00B88A10`) take object+1260hex (decimal4704) through the shared recursive lock, mutate free lists and release. Slab allocation can first wait for one of eight hazard slots on its class semaphore, then acquire class+50hex and call its parent allocator+0 for a page. The allocation body itself also invokes parent+10 under the class lock (`0004FC49/0004FF37`); its parent+0 call is `0004FD1F`. Slab retirement `00121380` independently holds class+50 while invoking parent+10. Thus **class lock → parent allocator lock** is a real edge, not a guarantee of CPU wait-freedom. The generic parent slot must remain an ownership frontier until actual constructor publication and outer source admission order are joined. A future kick is not its release receipt.

Failure policy byte+18==1 takes `E0EDBF0` in `005D01A3`, invokes selected allocator+30 at `005D01B4`, hits INT41, unlocks and returns null if resumed. On the proved main-heap selection, +30 itself is already INT41/RET. Do not silently drop either failure site.

## 4. Free/list lock holders and concrete remaining order edges

`003A4CA0` first invokes current allocator+ D0. On a miss it checks the native AMPR range (a hit takes original diagnostic behavior), otherwise `00FE6760` takes list lock pointer `E0EEF60 → E0EEF38` and returns head/tail `E0EEF70/E0EEF78`. The walk invokes each registered allocator's **+D0 while holding this lock**. `00FE65A0` unlocks before the selected allocator's **+10 free**. This removes a supposed list-lock→free-method edge; it does not remove list-lock→owns-method.

Registration `03C54F80` takes the same lock through `01138580` and calls new/existing allocators' **+E8 sort keys under the lock**. Removal `0847E690 → 0847E8F0` unlinks under it. A known main-heap +D0/+E8 leaf proves those particular calls do not acquire source admission, not that every heterogeneous list entry does. Existing allocator research `target/wk-allocmap/report.md` is a lead only; the new receipt pins original bodies and slots used here and does not adopt its historical fault hypotheses.

Required partial order remains **source-domain admission → title allocator/list/bank locks**. No protocol-bookkeeping mutex may cover a foreign call or wait. An active transaction ticket is not a mutex, but it can still be in the cycle `snapshot closes admission → waits active ingress → ingress waits allocator owner → owner waits closed world/source admission`. Inherited writer admission must precede outer drains/allocator-held callbacks, not be acquired late inside a +D0/+E8/body/delete slot. Releasing queue seal at4CA does not break an independently held world-read version of this cycle.

Concrete unclosed edges, routed autonomously rather than certified:

1. Actual snapshot-thread non-null TLS allocator publication/restoration through the admitted scheduler callback, including constructor-selected parent methods and fallback lifecycle. Preserve actual allocation/free/owns/diagnostic ABI and synchronous returns; do not install a guessed main heap.
2. Heterogeneous registered list +D0/+E8 holder callbacks and their source-domain acquisition placement. Prove outer admission/inheritance or a selected-table exclusion; a leaf on one candidate table is insufficient.
3. Class0 capacity before close/copy, diagnostic INT41-holder progress/failure semantics, and asynchronous signal/APC exclusion relevant to selected provider waits. In particular exclude lazy-pthread creation overlapping StopAllModules/StopModule teardown, or recover its real outer completion order; the concrete static-object/linker inversion is not a closed provider certificate. Do not presume a suspended diagnostic owner resumes or let pending renderer work supply the proof.
4. Deployment source→built provider identity must be joined to the selected base executable **and the actual dump/package libc member** before an integration/runtime certificate. The launch preflight only checks existence/non-PE magic, not the carrier hash. Hashing available files is not a loaded-route receipt.

The allocator/source-order and diagnostic-capacity continuation is autonomous card **t_8977cc6f**, linked as an additional prerequisite of t_44a1cac6. The actual base executable/build plus selected libc member identity remains a separate integration obligation in that parent; it is not assigned to a static worker as a reason to run the title. These are prerequisites of the parent gate, not permission to add a state-shape guard, deferred writer return, dummy allocator/TLS mirror, or per-callsite adapters. The entity/phase sibling is independent and is neither awaited nor treated as evidence here.

## Independent review and joined corrections

Reviewer-Claude checked original bytes and pinned provider sources. Its concrete missing long register-publication windows were added: policy01BB21EE/2293 and diagnostic0649889A/08214474. The collector now follows register moves up to64 instructions, checks the successful initializer CFG (only acquire-zero skip), checks diagnostic windows have no jump, decodes all candidate FDEs fully, and asserts exact unique window counts. Full library/module keys and HLE-first/LLE resolver order are now retained, slab allocation-side parent-free edges are explicit, shutdown clears fallback, and external libc names were removed from the title queue.

One reviewer suggestion was rejected after direct pinned-source readback: `7cefa165:kernel/semaphore.cpp:259–269` **does call delete sem**, and its destructor72–96 wakes pending waiters as deleted. It is not a no-op on this pinned source. Those bodies are now included in the retained excerpts. No second whole-report independent review is claimed; the corrected collector was locally re-extracted.

## Reproduction and verification

From this private worktree:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-provider-order/reproduce.py
```

This is static extraction, not a test suite. It asserts the original title SHA, selected original FDE decode ends, selected shared guard/no-intervening-call windows, diagnostic INT41 windows, guest export extents, exact PLT/RELA imports, original dump/package PT_LOAD equality, newline-normalized checkout equality to pinned runtime-source blobs, and TSV widths. Evidence manifests use canonical Git LF bytes (not checkout CRLF); binaries and raw pseudo-C exports have separate raw hashes. No selected 1.0 address is a 1.002 installer mapping. `names.tsv` contains only title-address aliases, never libc module addresses; external libc roles are kept in this report/receipt. It is an unapplied queue for the canonical single writer, preserving meaningful existing names; no database write/save/reopen is claimed.
