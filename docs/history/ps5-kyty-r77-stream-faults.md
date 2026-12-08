# R77 streaming stop: shared bad RPF9 mount vptr

**Status: faulting object and stock producer identified; first corrupting write not witnessed. No product fix or Kyty patch.** Do not substitute a vptr or skip a worker: the object may already have been freed or reused. The two threads had not been survey-skipped individually, but their first faults were after render-thread skips; the trace does not establish process-wide independence.

## Observed and static chain

- r76e survey seq 51 (TID `4d54`) and seq 69 (TID `28d8`) both consume **the same mount receiver** `0x101d944200`, with member token `0x01050008` and vptr `0x910000002`. Seq 67 sees the next mount at `0x101d944280`, member token `0x01060000`, vptr `0x910000003`. These are neither null nor pointers to an APR command packet.
- `08AE5EFE` loads the engine mount table (`[0E758088]`), decodes the token's high 16 bits and looks up a wrapper. `08AE5F38` compares wrapper slot `+0x78` to `0055CAB0`, which is `mov rax,[rdi+0x58]; ret`. The inlined path loads the child from wrapper `+0x58` and dispatches child `+0x310` at `08AE5F51` (`ff9010030000`). `08AE6222` and `08AE6277` dispatch the same slot. The `08AE6073..608A` path resolves the child again; `08AE61B3` stores it at raw ring-entry `+0x60`, i.e. published job `+0x58` after the `+8` bias at `08AE61EA`. Job stride is `0x238`.
- `084161A3..1C7` consumes that job. If cached physical handle `job+0x28` equals `-1`, it calls child `+0x320` (`ff9020030000`) with the token and `&job->baseOffset` (`job+0x20`); stores the result into `job+0x28`; retains the original `-1` trap. The offset (`0841660B`, slot `+0x200`) and raw scatter (`08416B12`) are later steps. The existing native scatter installer is downstream, so changing/admitting it cannot fix these first faults.
- The title constructs a `0x80`-byte RPF9 child in `008E0410` and `008E0990`: constructors store ELF vtable `0A3DCA50` at `008E0488` / `008E0A30`; publish the child into wrapper `+0x58` via `xchg` at `008E0675` / `008E0E69` (latter conditional after vcall `+0x398`). This is the known mounted RPF9 class matching the worker slots, the wrapper field, and the measured allocation stride. Constructor-to-fault object identity still needs a live trace. The r76e plan leaves both vptr stores and both `xchg` instructions stock. `008E066A` is hooked before the first publication to queue the real startup payload destination.
- Stock `R_X86_64_RELATIVE` slot addends at `0A3DCA50 + {0x188,0x200,0x2d8,0x2f0,0x300,0x310,0x320}` are `{08403060,08403820,02C21BF0,084038B0,011D7AF0,02C21BC0,08403960}`. `02C21BC0` returns the first qword of the matching mounted member metadata, or zero. `08403960` takes member metadata and writes the base offset to the caller's out pointer; it returns a backing file object (ordinary path through `[[mount+8]+0x18]`), not a newly created kernel handle. The apparent `TxdScatterMountVtable` ELF label `0A3ECA50` in the installer symbol table already includes PE bias; its `sym()` use as a PE RVA yields the correct actual target. Do not treat the neighboring ELF address as a class.
- Offline reproduction of the fault **value**, not a boot: the `r76e.svkp` `.svtext` payload at ELF-relative `0x10000312` has LE qword `0x4024946ffec5`; one byte later it has `0x4024946ffe`. These are both observed execute targets, exactly `load_u64(bad_vptr+0x310)`. Slot `+0x320` for vptr `0x910000002` reads noncanonical data. The bad vptr points into the attached instruction stream, not a malformed vtable relocation or failed APR result at these sites.

## Provider comparison and fix boundary

- Kyty `src/libs/libAmpr.cpp` vs AnyPS5 `core/libs/prx/libkernel/Apr/src/Apr.cpp`: the prefix resolvers (`w5fcCG+t31g`, `C+Khtbbx2g8`) write u32 file IDs and u64 sizes (plus error index or per-file results). The stat entry (`ApkYaHb8Sek`) fills the supplied stat buffer. The plain submit (`eE4Szl8sil8`) queues an existing command buffer; Kyty passes null result and ID outputs, AnyPS5 does the same via `_submitGuest`. Neither provider creates this C++ mount or publishes its vptr. APR/file/AIO could still be involved via a stale or wrongly targeted buffer; the observed receiver values alone do not identify a provider write. r76e records completed header and payload batches before this stop, including both provider and IOCP routes. No `0008` was justified.
- In the next integrator boot, capture receiver, wrapper and vptr at `008E0675` (`r15`,`rbx`) and `008E0E69` (`rax`,`r14`) for mount indices `0x105/0x106` if identifiable there. Set `ba w8` on suspect child `+0` **after** confirming the constructor's store (do not hard-code heap addresses across processes). Trace its first post-constructor change with writer RIP, old/new qword, owner/thread and stack. Also log wrapper `+0x58` changes, `+0x398` failure/cleanup and `008E066A` payload destination range (`RDX + RCX`, size `R8`) to distinguish pointer replacement, reuse and cross-owner writes. Validate pre-dispatch vptr before any survey skips. If a provider writes the field, fix its demonstrated ABI or lifetime defect; if a native read writes after retirement or targets the wrong span, fix that owner. Do not lower the two consumers merely to avoid the crash.

## IDA queue (ELF VA; preserve existing names)

| ELF VA | Proposed name or alias | Repeatable comment |
|---|---|---|
| `0055CAB0` | `GetMountedArchiveChild` | `48 8b 47 58 c3`; wrapper slot +0x78; inlined by alternate streaming path. |
| `008E0488` | `InitBatchedRpf9ChildVptr` | `49 89 07`; 0x80-byte mount, vtable 0A3DCA50. |
| `008E0675` | `PublishBatchedRpf9Child` | `4c 87 7b 58`; publishes child into wrapper +0x58 after queuing payload. |
| `008E0A30` | `InitRpf9ChildVptr` | `49 89 04 24`; same class, other constructor. |
| `008E0E69` | `PublishRpf9Child` | `49 87 46 58`; gated publication after mount initialization. |
| `0A3DCA50` | `MountedRpf9ChildVtable` | Both constructors and seven relevant RELA slots verified in stock ELF. |
| `02C21BC0` | `GetRpf9MemberPackedMetadata` | Vslot +0x310; member lookup by token and metadata selector. |
| `08403960` | `ResolveRpf9MemberBackingAndBaseOffset` | Vslot +0x320; outputs base offset; returns file object. |
| `08AE5F51` | `QueryMountedMemberPackedMetadata` | `ff9010030000`; r76e seq 51 loaded instructions as function pointer due to bad child vptr. |
| `08AE61B3` | `PublishTxdScatterMountReceiver` | `4d897c1560`; job starts at entry+8, mount at job+0x58. |
| `084161C7` | `ResolveTxdScatterBackingHandle` | `ff9020030000`; same receiver/vptr as alternate worker in r76e. |
