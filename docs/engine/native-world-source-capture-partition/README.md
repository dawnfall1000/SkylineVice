# World source facts versus stage-local observations

## Result, revision and gate

**Bounded static partition with precise frontiers, not production capture closure.** This report classifies every prior slot6 candidate (26 targets/33 address points), all thirteen source fillers, both preludes, normal67/picker/69/70/71, and all twelve optional callbacks. `contracts.tsv` is authoritative: a row is a triaged operation, **not** a certificate that its transitive read/write set is closed. No complete `OwnedSourceFacts` constructor or `TitleProducerBorrow` issuer is supplied. The machine gates for source lifetime, pre-kick equivalence and deadlock-safe capture remain **false**.

Private worktree baseline is exactly `bb9d7abb3da0e0c36dca7379442c62ce38d06f5b`, containing research `0eacbddec779c5933e3b7c9185d2f4f566b892d7` and runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. All addresses below are original retail1.0 ELF VAs. Original `D:/SkylineVice/_decomp/ps5-retail/eboot.elf` SHA256 is `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. This is not a1.002 rebinding or execution observation. Only this directory is edited. No runtime, installers, sibling reports, main tree or canonical IDA database are changed. No builds, tests, title, GPU or window were run.

Four independent read-only family partitions were used as leads, then joined with original ELF extraction. Partial decompiler coverage is not promoted into full function closure. `evidence.json` distinguishes original FDE byte hashes/selected instruction spans, raw shared pseudo-C hashes, and **canonical Git blob bytes** of the pinned predecessor documentation. The extractor itself has a normalized-LF digest. Sixteen-byte entry fingerprints may end inside instructions: they are identity evidence, **never** authorization for an installer window, replay gateway or stock mixed-body invocation.

## 1. New exact discriminator: LOD really is render-time mutable

### The +0x18 writer, not a similarly named float field

`RefreshDrawableLodRenderState` at `00328B00` has the relevant machine ABI `EDI=u32 requested_lod`; its return is not used by the selected draw callers. The actual field is `u32[C032430 + 0x44*lane + 0x18]`, with `lane=u8[guestfs:-0x144]+u8[guestfs:-0x3F8]`. Original instructions are retained from the FDE start through its actual end `00329171`:

| Site | Operation |
|---|---|
|00328B5B /00328BA5|Compare the full current lane's stored dword with the requested LOD. Equality returns without dirty publication, **even on the broadcast route**: do not repair other rows when this comparison hits.|
|00328BC3|Test bit0 of the second lane byte; odd goes to selected-lane write; even goes to broadcast.|
|00328CD7|`mov dword[base+0x44*lane+0x18],edi` after dirty publication.|
|00328CF0|Broadcast initial offset is0x18.|
|00328EC7..ED6|Store requested dword; advance0x44; stop at0x16C: exactly five rows, indices0..4.|

The dirty operation sets bit1 in the applicable `C036A00` groups, and marks native primary/secondary constant-state dirtiness corresponding to the original optional contexts. Do not retain the old renderer contexts to implement it. A native numeric delta can reproduce the compare, selected/broadcast update and dirtiness using typed native state. Calling the original mixed helper is not authorized.

This is not only a theoretical shared helper. Source and original bytes also show:

* `003292E0` stores current model into guestfs:-A60, conditionally calls00328B00 with its actual LOD at00329552, then walks selected parts. Its part callback at source `003292E0.c:101–111` can change mode, and **mode is re-read after the callback**. The report retains original00329520..580 bytes.
* `00309B60` takes the relevant LOD as its sixth GP operand (`R9D`, saved into EBX in the body), calls00328B00 at0030AD02 on one path and has inlined selected-lane stores at0030AE74 and0030AFE5. Both are dword stores to `C032430+0x44*lane+0x18`, not +4/+C/+24hex. Its even-byte arms also broadcast: initial offset0x18 at0030B075/0030B4A5, store0030B26B/0030B6AA, stop0x16C at0030B273/0030B6B6. These additional stores are in the retained original spans. See its source:731,1480–1599.
* `00316860` has an inlined dword store at003178C6; `0031E420` at003219E4. These are additional state writers, not merely references to the global. No exhaustive alias-writer census is claimed from those examples.

The prior rejected leads remain rejected:011F1370/021E5670/0646D340 are float+4 writers;06550BE0 writes+C;06554D20 writes+24hex. `013518C0`, which **is** called by normal66/prelude0134EF90 at0134FE8D/013501FD, writes **+14hex**, not+18. Its five-row broadcast begins at20decimal. It cannot be cited as the missing LOD writer. None of these field distinctions proves the complete prelude transitively disjoint from LOD or source mutation.

### Exact mask-pointer publications, and the remaining content producer

`07D0EF30(EDI=i32 index)->AL` loads owner from guestfs:-A60. At07D0EFAC it loads the LOD dword above, uses its **low byte**, clamps to3 and decrements nonzero LOD until `qword[owner+50+8*lod]` exists. It reads a part-pointer array at header+0 with u16 count+8, matches the current part identity guestfs:-A58, and accepts when no match. A match reads `qword[qword[C62C150+8*lane]+8*part_ordinal]` at07D0F0A0/A7 and tests the requested bit with BT at07D0F0AB. Preserve original low-six-bit register-index behavior. This is a CPU predicate, not a reason to run stock renderer state.

The **pointer-binding producers** are now distinguished from producers of the pointed-to mask values:

1. `07D0F150` has `RDI=16-byte save area, RSI=pointer array, DL=u8 index, RCX=optional effect`. It zeroes the save area, reads `qword[a2+8*u8(a3)]` (source:40), publishes it to `C62C150[lane]` (source:47; original07D0F24F onward), and, if nonnull, saves incoming guestfs:-A50 then installs07D0EF30. A nonnull effect separately publishesC62C178 and installs07D0F0E0; **null effect clears guestfs:-AC8 without saving incoming predicate or clearingC62C178**. A restored callback is not proof that its mask pointer/content has been restored.
2. `07D14890` selects a source block at receiver+60hex, +A8hex or+F0hex according to the actual job kind andC62C498/07D11FD0 result. Original instructions copy **0x46 bytes** before the calls at07D14A5C/07D14C18/07D14DDF. The first call uses block qword0, the second the qword at block+10hex, and the last qword1. Second subpass requires block+38hex nonzero; third requires source-model+374hex bit0x20 and receiver+58hex dword zero. It installs the scopes, runs07D12840 and conditionally restores predicates based on the **binding after inner work** being nonnull, not merely whether the scope originally installed one. Saved values can be zero. **NeitherC62C150 norC62C178 is saved/restored; the last subpass binding persists.** This is job-time block selection, not a producer-time choice justified by readability. The copy/selection is retained as original bytes; overlapping pseudo-C locals are not a new mask struct ABI.
3. `0032AF00` first clears guestfs:-AC8, then assigns `qword[source+60hex]` toC62C150[lane] (source:545–565) and conditionally installs07D0EF30. Its nested alternate draw and cleanup can change current bindings; it does not retain the mask array for a later queue record.
4. `06390950` explicitly writes **zero** toC62C150[lane] at06390AA1 before pre/shared-core/post, then clears guestfs:-A50 **only if the binding after inner work is nonnull**, at06390B6A..7A. It never saves incoming-A50. On the null-effect arm it unconditionally clears-AC8 at06390A47 without saving. It is a real null-binding writer, not a producer of mask array contents and not a universal proof the predicate is absent: an incoming-A50 can remain installed with a null mask binding if inner work leaves the binding null.

**Exact remaining mask frontier:** join the selected source object's +60/+A8/+F0 mask-block qwords to their allocation, value writers, replacement and teardown, including the extent corresponding to each of the four possible LOD part-header counts. Then prove whether any S1 callback or preceding FIFO body mutates/rebinds those inputs before S2. A pointer setter, guessed maximum count, copied pointer vector, or null-binding write does not close this. No mask contents or source object graph are certified owned here.

## 2. Admitted producer and FIFO scope

### Fillers are separate contracts

The twelve nondefault dispatcher arms are raw12/13/15/16/23/29/2A/2B/2C/2D/2E/2F; raw3C is separate. Raw23 is decimal35. Every one has its own row in `contracts.tsv`, including positive source inputs, real output families and precise remaining virtual/side-array frontiers. `064C2BF0` reads the update bank and row before the selected filler: source protection must precede that lookup, not begin inside064C2D20.

In particular raw2A/064CF130 writes header0 **and** header1; raw2D/064CF3D0 directly writes header0. Header0 overlaps optional consumers when the actual phase, slot and bank handoff match. Direct absence of stores to another header is not a transitive exclusion of its callback/source inputs. Raw15 and raw23 can OR entity+AB0 flags; raw15 also changes phase state and a count. Raw12/raw2C have24-/16-byte side arrays in addition to32-byte lists. Raw13/raw2E/raw2F use the **producer's** actual TLS/bank/camera selection. These must remain selected at the original producer, not be recomputed from later render state.

Filler completion makes its stores ordered before its own return. It does not keep its list backing, proxies, children, metadata or resource keys alive until064FE6AF. Bank rotation and the two counted joins are not source ownership.

### The normal/optional prelude is not omitted

`019174A0` first accepts normal66/callback0134EF90. On B3F4EB0zero it calls06454820, then rejoins and **always** tails01917610. Optional66/callback06454CF0 is a second, distinct record. Both are listed separately in the contracts. Normal66 includes compute, frame-ticket waits, selected-state writes and record callback invocations; its01352640/0134ECF0/indirect-invoke paths remain explicit transitive alias frontiers. Optional66 first calls phase virtual+48, then can replace/release a texture slot and publish selected lane before011F9BC0/06339370. Neither is source-proved disjoint.

**Correction to the pinned predecessor prose:**06454820 has two sweeps: A then B. The table contains both exact callbacks; they are not a mutually exclusive A/B choice per header. Each sweep has its own gate and accepted ring insertion. Its header-count gate is **zero-only** (`cmp dword[header+1C],0;je` at06454980/06454B10), not a signed nonpositive test. Failed enqueue remains distinct from callback execution. The first popped A record is initialized with flags1, and the one-shot flag is cleared at06454A21 **before** its ring-full test; do not assume first accepted record necessarily has1. Subsequent A and B records use0. Preserve actual accepted flags in QueueIdentity. Original06454820 instructions are retained in the receipt; a table row alone does not establish a record was accepted.

|Header index hex|Type decimal|A callback|B callback|Execution input|
|---|---:|---|---|---|
|0|67|06454E00|06454F20|R+000, kind0|
|6|68|06455070|06455190|R+0F0, kind0|
|8|70|064552E0|06455400|R+140, kind0|
|B|73|06455550|06455680|R+1B8, kind3|
|9|71|064557D0|064558F0|R+168, kind0|
|15|75|06455A40|06455BE0|R+348 twice: kind0 then kind3|

A establishes phase-one state and later finishes through06339D90; ordinary B enters011FE0F0 and prepares phase two, then clears lane state/restores selector. The headerB B callback uses0633A020. Header15 changes run-record+40 from400hex to0 and reloads the list base between its two traversals; B has extra06339E90/0633A020 ordering. A guarded direct call0 site is not invented as a semantic callback.

The scope includes normal67/011F9F10, picker45/01317B80, normal69/011FD3C0, normal70/01200FF0, normal71/011FC350 and these optional callbacks. Type overlap is **not** identity. The normal publisher has other records outside this bounded requested set; this report does not certify their source-disjointness or the whole FIFO. Their transitive alias exclusions remain a whole-admitted-schedule prerequisite, not a guessed omission.

Concrete preceding-record obligations: normal66 may update selected bindings before normal67; optional66 calls a virtual before all optional A/B bodies; A records precede B records in their own sweeps;01917610's normal67 then normal69/70/71 each execute their own begin/preparation/selection. The +18 writer is demonstrably reachable from selected **draw primitives** (e.g.003292E0), while normal66's directly named013518C0 is+14. No claim is made that every preceding FIFO record writes+18 or that absence of a local literal proves it cannot. Required source-first closure is the exact normal66 transitive call/alias frontier above plus each selected optional scope, not the solved scheduler-builder census.

## 3. Typed data boundary: what a constructor would have to own

A complete selected `OwnedSourceFacts` schema cannot truthfully be defined from the remaining open read/write sets. The following is the **minimum typed schema requirement**, deliberately not a public Rust constructor or implemented API. `contracts.tsv:A_source_candidates` are candidate fields to include after a producer/lifetime proof, not already owned facts.

```text
PublicationIdentity:
  image_publication, native_source_epoch, completed_source_event
  exact phase/slot, captured update-bank -> matched render-bank handoff
QueueIdentity:
  actual record address, serial:u32, callback, phase, flags:u32, type:u32
  actual native batch lifetime; real guestfs:-418 only when invoked
ListFacts:
  signed_count:i32, source capacity:u32, source backing identity
  ordered EntryFacts[] (no dedup):
    object_identity:u64 [identity only], proxy_identity [identity only]
    keys:u16, pass_mask:u16, class_mask:u32, depth:f32bits
    batch_key:u16, lanes:u16, conditional proxy_lod:u8
    constructor-proved ProxyFacts discriminant, not a copied vptr graph
ProxyFacts (variant-specific, incomplete until each frontier is closed):
  exact scalar/flag widths and transform values; ordered candidate metadata
  typed model/part numeric records and source-selected material identifiers
  per-LOD ordered part identity sets and owned mask values, with real extent
  owned child/subitem records and copied exact48-byte deferred params where used
  explicit source-defined no-effect operands versus missing-owner/trap diagnostic
ResourceFacts:
  existing owner identity + coherent generation/range/view leases
  no bare descriptor, future map lookup, address-readable proof or new catalogue
```

This schema must not contain future current/fallback profile IDs, evaluated visibility results, LOD predicate results, previous batch keys, live stencil/scissor, inherited binding state, or an entire raw proxy/child graph. Immutable source identities can be diagnostics or keys but cannot be dereferenced once capture ends. EDI LOD at00328B00 is an evaluated native-state delta at invocation, not a source scalar to freeze globally. Source-selected transform operands may be copied, while the actual job-time branch choosing them remains live unless its equivalence is proved.

B, the live native state, is one explicit logical state service: actual selector, job visibility mode/lane/ordinal, profile state and readiness, camera and numeric constants, current mask/effect binding, selected owner/part/index callbacks, fixed/scissor/slot state and stage-local accounting. **Decimal-4816 and hex-0x12D0 are the same guest cell:** the list selector and drawable mode uses must share one corresponding native logical value, not be split into independently initialized cells. This differs from the visibility owner's mode. This does not authorize a guestfs:-28 renderer TLS mirror. C is a typed sequence of writes at the original operation points, including conditional persistence/restoration; D is existing resource ownership retained independently through GPU use. CPU source retirement and resource completion are distinct events.

## 4. Two-stage equivalence: exact recipe and unclosed premises

For actual selector2/3/6 all three values take **both** traversals:

1. Read the actual S1 header/count/backing and original masks. Set required-pass `required|8`; establish S1 preparation state. Apply original filters and conditional proxy+121 LOD check; forward the **same byte** into params+8 only when that gate is active. Preserve initialized params bytes otherwise.
2. Per admitted entry: cb0 before key transition; cb1 only for a changed masked key; typed proxy operation; only then update previous key. A rejecting predicate does not change previous key. Emit final previous→0 independently for each traversal when required.
3. S1 does real CPU/deferred preparation and native resource work. Restore the required mask. Execute the actual preparation/barrier obligations from pending/drain state; don't replace them with a CPU no-op or wait for an unsubmitted GPU batch. Deferred nodes are CPU work, not permission to reuse one entry Vec.
4. Re-read the actual S2 header/count/backing and repeat filtering with original masks and fresh previous key. Apply the **current** live state after all S1 callbacks and preparation. Preserve the accounting and scope cleanup after S2. N uses its original single traversal, not these two fused.

Observed write/read dependencies that forbid freezing an evaluated S1 result:

|Write in an invocation or stage|Later read / obligation|
|---|---|
|00328B00/+18 and inlined LOD stores|07D0EF30 low-byte LOD; repeat at actual current lane, not early capture.|
|07D0F150/0032AF00 mask pointer scope|07D0EF30 part mask loads;07D14890 conditionally restores predicates based on the post-inner binding, **but leaves mask/effect bindings resident**. Null-effect arms clear-AC8 without saving. Preserve these deltas between S1/S2.|
|01F1E950 branches on stage flag guestfs:-4307, may copy scratch indices, publishes drawable mode/selector-0x12D0|003292E0 reads the same cell per part **and after its callback**; callback/source scratch readers06347DB0/06348110 remain open. The outer runner chose its two-stage route at entry; do not re-decide that route after an inner delta.|
|003E85D0 raw-self deferred node appends; bounded64-entry drains|003E81B0 and003E77F0 replay in original order;003E7D54 post-call next read and map clear are still CPU use.|
|0637C7F0 semantic initialization, primary/secondary structured binds, camera one-shot|Later invocation can see the semantic words/one-shot and inherited bindings; partial fixed restore is not a full rollback.|
|Technique registry find-or-append and scoped current/fallback|Scope restores current/disables fallback, but append can affect later lookup; no effect selector backfill.|
|cb1 scissor transitions|Next eligible item inherits pending scissor; final previous→0 resets only on the real bit transition.|

These are **potential cross-stage read-after-write dependencies**, not proof every S1 route leaves each value live through the barrier. A last-writer/no-intervening-write proof is required for each selected route. Some scopes restore predicates/fixed state; others intentionally leave constants/bindings resident. A generic full-state save/restore would invent semantics.

Formally a valid transformation needs `Obs(original S1;prep;fresh S2) == Obs(eval(Facts1,State0);prep_native;eval(Facts2,State1))`. A constructive proof would induct over exact filtered entry order, cb0/cb1 invocations and stage-local key state, matching each source read to an owned typed value and each live-state read to the corresponding delta history. It also must account for source writes from S1/preparation in Facts2 rather than assuming Facts2==Facts1. Here the missing typed child/callback read sets and alias/writer lifetime prevent that induction. **This report does not claim two-stage equivalence.**

## 5. Capture seam, lifetime interval and nonblocking obligations

`064FE6AF` is after the A count join, scheduler virtual+48, and second BF04558/BF04560 join (original064FE615..6A0), before terminator/kick. It is the earliest late seam considered here after both mapped joins, **not** an established earliest universally valid capture point. The source must have survived from its first read/publication until capture. No admitted-source interval establishing that survival is recovered by the joins alone.

The safe *shape* of an owned protocol is constrained:

* Enter the one source domain before064C2BF0's first row lookup or01EB3210's first request/reservation read. Preserve original request return/count/failure/completion semantics. A reserved row is not a completed source fact. Picker virtual callbacks and allocator reentrancy remain the sibling prerequisite; don't solve them by a recursive mutex around both functions.
* While the source protection is active, capture every required typed CPU fact and acquire the existing native resource leases using its coherent short acquire, without GPU waits, future-kick waits or callbacks under owner locks. Source-domain admission precedes object/resource locks. A pending queue record must contain no borrow that can prevent an earlier same-thread writer from reaching the kick.
* Release CPU-source protection before returning a future queued publication. Later B/C evaluation may use only owned bytes, pure numeric state and leased resources. If it needs another guest pointee read, the capture was incomplete; retaining the raw pointer until execution is not a fallback.
* A source writer may synchronize with **currently progressing capture** only when the callback/lock graph proves it does not need that writer to finish. It may not wait on a pending pre-kick record, GPU fence, arbitrary count or object lock held by the waiting capture. Do not defer an original synchronous return/count mutation as a workaround.

**Why no nonblocking certificate is issued:** a complete implementation cannot show the third bullet while063424C0, selected composite/deferred/alternate children, mask value sources and callback writes remain unpartitioned. Calling these while holding the domain to discover their reads could acquire an object lock, invoke another writer, or wait on frame work. Running only a shallow memcpy avoids those waits but does not own facts. Holding a raw borrow until the future worker is explicitly the known bad schedule. The concrete frontier is *capture before the first raw publication through the final required child/source read*, not merely the duration of a worker's local memcpy.

Normal/discard/abort paths must take the exact accepted record identity once, retain genuine guestfs:-418 semantics for callbacks that read it, and wait for actual invoked or cancelled/dropped counted children before CPU-source retirement. A no-op child drop, parent callback return, pool reuse, bank flip, queue signal or GPU receipt is not that acknowledgement. Preserve already-recorded resource leases and transient slices on partial begin/barrier/end failure; no ring rewind over committed work.

## 6. Handoff and reproducibility

This result is INTO `t_44a1cac6 -> t_37f7eab5`. It does not close those tasks. The parent can consume the +18 writer/mask pointer findings and the corrected optional two-sweep scope immediately. Remaining frontiers are in each TSV row, not hidden behind an aggregate success. No production constructor can be released from `all_proxy_candidates_triaged=true`.

Run only the static extractor:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-world-source-capture-partition/reproduce.py
```

It checks the original ELF hash, resolves all33 address-point slot6 relocations against the26 prior targets, obtains actual FDE ends, hashes available shared exports, records missing exports, extracts original whole-instruction selected spans and validates the optional table bytes. It checks exact proxy/filler/optional sets in the65-row partition. Missing source exports are documented and never implied read. A function hash is not a full transitive CFG proof. `names.tsv` is a canonical-writer queue preserving existing names through comments/aliases; save/reopen/application is not claimed. A new eboot must use the existing named version resolver and independently byte-checked whole-instruction windows. No numeric1.0 address is carried into1.002 by assertion.
