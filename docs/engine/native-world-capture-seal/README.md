# World capture ingress and pre-kick schedule

## Result and pins

**Static checkpoint; scheduling/source closure is NOT complete. No production borrow issuer is authorized.** The direct ingress sets and original queue/return identities below are verified. The completed-ingress linearization protocol is specified, but its callback/lock-order closure is not proved. Pre-kick **source-fact capture** remains a candidate; pre-kick evaluation of the renderer is not justified. `evidence.json` deliberately keeps `completed_ingress_reentrancy_closed`, `pre_kick_capture_equivalence_closed`, `full_admitted_ingress_closed`, `deadlock_safe_capture_schedule_closed`, and `production_borrow_issuer_exists` false. This must not release a production constructor in `world_job`/`native_world_state`.

Private worktree baseline `0eacbddec779c5933e3b7c9185d2f4f566b892d7`, runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`, prior research `1da32d59cb0568dfc97aeed306f6173daad4a7b8`. Source ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All numeric addresses are original ELF VAs. No runtime, installer, sibling contract, canonical database or main-tree file is changed. No title/test/build/GPU/window execution was used. This is a prerequisite INTO `t_37f7eab5`, not completion of that card.

`reproduce.py` scans all original executable segments for E8/E9 edges to the two shared ingresses, validates each candidate against a decode from its original containing FDE, extracts exact instruction spans/entry fingerprints, resolves dispatch-table rows, and hashes source exports. It distinguishes missing exports from original disassembly. Entry fingerprints are NOT replay gateways. `contracts.tsv` is the authoritative findings/limits table; `names.tsv` is a queue for the canonical single writer, not a database write.

## 1. Complete direct ingress sets (not arbitrary-indirect closure)

### Picker: 22 CALLs, 17 FDE owners, no direct tail

| Owner | Sites |
|---|---|
|0122CCE0|0122F21C,01230515|
|014CE840|014CEADA|
|01E85D10|01E8601D|
|01E9AFC0|01E9E255|
|01E9FCB0|01EA0F58|
|01EA8870|01EA94AD|
|01EB38F0|01EB3E2E,01EB50B2|
|020FBA10|020FC2CB|
|0246E290|0247932C|
|061D6E30|061D8A93|
|061DBF50|061DD2E0|
|061EBB50|061EE30B|
|081E7A00|081E8AE3,081E8EA0,081E959B|
|0821EA80|0822125D,08221CEA|
|0822A320|0822A432|
|08241470|08243EF7|
|08246260|08246354|

One shared entry operation serves these sites; they are evidence, not 22 requested adapters. Exact call bytes, FDE ends and original continuations are in `evidence.json:direct_census.picker.rows`. Four caller exports are missing (`081E7A00`, `0821EA80`, `0822A320`, `08246260`); selected original call/continuation spans are retained instead. A direct-edge census does not exclude arbitrary computed calls or interior entry.

### World dispatch: 12 CALLs plus one tail, 13 owners

| Caller owner | Site | Source of EDI work index |
|---|---|---|
|061C0900|061C090A|u32[C90674C]|
|061C14E0|061C14EA|u32[C90672C]|
|061C1870|061C187A|u32[C906730]|
|061C18F0|061C18FA|u32[C906750]|
|061C1920|061C192A|u32[C906754]|
|061C2190|061C219A|u32[C906728]|
|061C2210|061C221A|u32[C906734]|
|061C2290|061C229A|u32[C906738]|
|061C2310|061C231A|u32[C90673C]|
|061C2390|061C239A|u32[C906740]|
|061C2410|061C241A|u32[C906744]|
|061C2490|061C249A|u32[C906748]|
|06210FA0|06210FAC, tail|u32[qword[C906720]+4*u32[RDI]]|

The first twelve return AL=1 in their own continuations; preserve those stock wrappers. `06210FA0` is a real tail with the original caller's return address, not a thirteenth CALL. `064C2BF0` reads the update bank at064C2BFD, resolves C906408+1D0, and reads the phase record at064C2C38. Protect before this lookup, not just at064C2D20.

**Namespace correction:** the previous prose's “type35” means decimal35, **hex23**, selected by table cell09D2FB60 → arm064C2CA2 → call064C2CA7→064C2D20. It is not raw hex35. The raw type is read at phase+8; the range test uses raw-12hex through raw2Fhex. `evidence.json:world_filler_table` retains all30 raw selector entries, including default/no-fill entries. The twelve nondefault table fillers are:

```text
raw12->064CA0E0 raw13->064CF5D0 raw15->064C82E0 raw16->064C6AC0
raw23->064C2D20 raw29->064CB980 raw2A->064CF130 raw2B->064CAA10
raw2C->064CD4D0 raw2D->064CF3D0 raw2E->064D0490 raw2F->064D0AA0
```

The separate raw3C arm calls064CE340. The shared ingress covers the operation boundary for all arms, but that does **not** make a type35-specific capture recipe valid for other arms. Other fillers' source/write partitions and output consumers remain explicit prerequisites to full admitted ingress; do not silently certify their ownership from this table.

## 2. Completed-picker-ingress protocol and exact completion

Guest ABI `01EB3210(RDI=request)` returns the original **u32 EAX**, not a new bool or a narrowed AX. The first request read is `cmp byte[request+71],1` at01EB3235. Cached input branches to01EB3503 and returns through the common epilogue. On the fresh path the free-list CAS precedes conditional LOCK INC16 at01EB3355. Reservation CAS starts at01EB33F8 (+17A4,96-byte rows),01EB352A (+1D54,8-byte rows),01EB35ED (+ED4,112-byte rows). Row fill follows reservation. The raw referent store is01EB370C. Request completion stores are01EB34D8(+72 word),01EB34DD(+71 byte). `mov eax,r14d` at01EB34EE precedes RET01EB3502. Preserve full EAX even if a particular caller subsequently compares AX. FDE end01EB38EA includes cold paths after that RET; FDE end is not a completion instruction.

The **linearization specification**, within the selected ONE native source domain, is:

1. `enter_picker_ingress(request)` enters before01EB3235 and before any pool/reference acquisition. No renderer-record or GPU wait is part of this entry.
2. Execute the exact selected CPU request algorithm synchronously, including capacity failure/fallback, conditional increment, row reservation, fill, and cached request behavior. No delayed return, synthetic success, or copied-arguments deferral.
3. Mark this native ingress transaction complete only after the actual original completion path; preserve EAX and request stores. An active reservation is not completed publication.
4. Snapshot closes ingress admission in the same domain **before0036E422's first memcpy**; it must wait only for ingress transactions that have actually started, without holding locks they require. Every pre-close ingress must have completed its last row store, not merely its count CAS.
5. Copy source queues in the original order; preserve u8 truncation for112/96-byte rows and u16 for8-byte rows. Exchange all three counters to zero at0036E4AA/BA/CA only after the copies. Then reopen ingress for the next native epoch. Requests entering after reset belong to the next snapshot. An epoch is native protocol bookkeeping, not an invented guest allocation generation.
6. The post-reset world-bounds loop and later worker uses have a separate source-read lifetime requirement in the **same domain**. Ending the ingress-count seal at reset does not declare those raw referents owned.

This gives a complete ordering argument **if** entry/callback cooperation is established: no snapshot can see a reserved-but-unfilled row, and reset cannot erase a newly admitted post-reset request. It does not prove that the proposed blocking implementation is safe on the actual callback graph. A single mutex blindly wrapped around both whole functions is not an implemented seal.

### Concrete open callback frontier (not solved by recursive locking)

Ingress calls01EB2ED0 at01EB338C; it contains `__cxa_guard_acquire/release` and virtual methods via ADB71D8 (pseudo-C01EB2ED0:141–234). Ingress also invokes resolved object virtual+48 at01EB3589/35A4/3890/38A7/38BF/38DA and virtual+60 at01EB35C9. The latter precedes the112-byte reservation and receives entity, BED1A50, and a stack u16* initialized1 (01EB3210.c:202–251). Its selected receiver implementations, reentrant ingress/snapshot reachability, and cross-thread waits have not been closed. Same-thread ingress can inherit an existing ingress transaction; a recursive snapshot during unfinished ingress cannot simply inherit and copy incomplete rows. Waiting on the caller's own unfinished ingress is also a deadlock. A recursive mutex does not settle either behavior.

Snapshot allocators014A8520 and0385A1C0 and the callbacks0036E80B/84A need their own lock/source-use classification. The latter callbacks are in the post-reset culling loop, not a reason to hold the ingress seal unnecessarily through that loop. This is a precise new static prerequisite, separately routed, not a demand for a human synchronization preference.

## 3. Original scheduling facts and record identity

Prior source graph authority: `0eacbdde:docs/engine/native-world-list-contract/scheduler-closure.md:13–28,44–58` and lifetime README:59–67. The earlier kind2 counted join excludes its own previous issuers, but not A issuers06265E50→01EA8870 and06267E80→01EB38F0. A picker seal must therefore be at the common ingress/snapshot protocol, not inferred from that earlier join.

Within A, phase+90 executes at0645C6DC (`0036E3F0` for the picker). The configured phase-processing→publication edge precedes phase+70 at0627E283. A counted join064FE615..63D is followed by scheduler virtual+48 at064FE661/66A and a **second** counted wait on BF04558/BF04560 at064FE67E..6A0. That second count was incremented for phase compute work in0645C4D0.c:132–146. Both joins, not merely callback return, precede064FE7CD kick and064FE7E5 update-bank flip. Alternate kick08BD3B05 precedes08BD3B19 flip. These joins say nothing by themselves about unprotected source mutation before capture.

The candidate late synchronous capture point after both waits is064FE6AF, before batch terminator insertion/kick. It has completed the mapped counted work, but there is currently **no proved source-ownership interval from earlier fill/ingress through this point**, and selected renderer state still changes when earlier FIFO records execute. Consequently it is a candidate seam, not a production issuer.

`019174A0` first appends type66/hex42 callback0134EF90 (serial01917559, accepted ring store01917589). If B3F4EB0==0, call019175F2→06454820 adds a second type66 callback06454CF0 and conditional table-driven records. It then rejoins019175A3 and still tails01917610 at019175A7. The gate is set1 by064D2A90 at064D3CCE, but no all-lifecycle exclusion of zero is claimed.

|Header index hex|Type hex / decimal|Mode|Callback A|Callback B|
|---|---|---|---|---|
|0|43 / 67|0|06454E00|06454F20|
|6|44 / 68|1|06455070|06455190|
|8|46 / 70|4|064552E0|06455400|
|B|49 / 73|5|06455550|06455680|
|9|47 / 71|6|064557D0|064558F0|
|15|4B / 75|7|06455A40|06455BE0|

These six records of table09ED2950 are conditional A/B selections, not a claim all twelve callbacks enqueue every frame. Several **type IDs overlap** normal67/70/71, while callbacks and selected list headers differ. Dispatch/admission by type alone would be incorrect. The parent must include the prelude/optional consumer set or source-prove its exclusion; type35's filler does not exclude them.

For normal67/69/70/71 the serial/store pairs are01917705/733,01917C11/C3F,01917D13/D41,01917F17/F45; callbacks011F9F10,011FD3C0,01200FF0,011FC350. Picker serial/store01916959/987 carries01317B80, type45 decimal. Record layout: viewport+00, callback+08, phase+10, flags u32+18, type u32+1C, serial u32+20, extra+28. Pool allocation or callback initialization is not accepted enqueue.

Existing central dispatch seams08BD23B0 and08BBEF4B pass **RDI=phase, ESI=flags**, not a record pointer. Attach/take identity must be `(image publication, native batch lifetime, exact popped record address, serial, callback, phase, slot, captured bank, R)`. Guest fs:-418 contains the real record (stores08BD1BC0/08BBD149, clears08BD1CEB/08BD2510), and job67 reads its type at011FA271/433/576. Preserve this genuine job identity, including delegated native child context where needed; no renderer-context TLS mirror is authorized.

Update bankE6B6FE8 and render bankE6B6FEC are paired rotations; ordinary/discard drains flip render bank08BD278D/08BD175B before CPU receipt. Neither bank identity nor flip is an object lifetime or completed source seal. Counted scheduler children must acknowledge actual invoke OR cancellation/drop before parent retirement (`scheduler-closure.md:44–46`). A no-op drop, submission, parent-body return, GPU fence, or unrelated CPU semaphore is not that acknowledgement.

## 4. Capture versus evaluation: exact unresolved obligation

Two fresh traversals are required when the actual selector is2/3/6. S1 runs with required-pass mask OR8, then original preparation/barrier obligations occur, then S2 re-reads header/count/backing and re-evaluates filters/callbacks with original masks. Each traversal has its own previous-key state and closure. Deferred nodes/bucket callbacks generated during S1 are CPU work, not permission to reuse one Vec in S2. `world_list.rs` supplies stage-local live reads; it does not supply an owned source-fact service. `world_raster.rs::prepare` takes borrowed draw inputs, not ownership of a guest proxy graph.

The jobs themselves set render-time state after the kick: e.g.011FD3C0.c:79–83,115–120 begins visibility mode/lane and effect scope, prepares inputs, then selects `4-u8[fs:-4899]`. Begin011FE0F0.c:63–69 changes mode, ordinal, selector/saved selector. The source-fact capture must not freeze these values at producer time or evaluate slot6 as though the prelude already ran.

A concrete discriminator is predicate07D0EF30: original instructions07D0EF91..EFAC read low-byte LOD from `C032430+68decimal*lane+18hex`;07D0F08F..F0AB reads C62C150's lane/part mask. Owner/part are selected by actual job-time typed state corresponding to guest -A60/-A58; no invented renderer TLS object. A capture/evaluation partition must say which facts are immutable owned source and which remain native recording state, and enumerate S1 writes read by S2.

**Rejected research shortcut:** merely finding a writer to C032430 does NOT prove it changes the LOD at+18. The suggested011F1370/021E5670/0646D340 sources touch float+4 (including broadcast lane variants);06550BE0 writes+0C,06554D20 writes+24hex. Those are not by themselves a writer proof for+18. Similarly the absence of the literal D4B61A8 from0134EF90 is not a transitive non-alias proof. These suggested shortcuts are not used to claim early capture impossible or to claim the prelude source-disjoint. The remaining proof must join exact field widths/offsets and consumers.

### Required interface, with constructors deliberately unavailable

The shared domain/API requirements are fixed, not a second registry:

```text
SourceDomain::picker_ingress(request, inherited_transaction?) -> IngressTxn
IngressTxn::complete(original_eax, exact_completion) -> CompletedIngress
SourceDomain::close_ingress(phase, native_epoch) -> SnapshotSeal
SnapshotSeal::copy_then_reset(original_widths_and_order) -> SnapshotPublication
SourceDomain::capture_stage(publication, Stage, current_native_state) -> OwnedStageInput
QueuePublications::attach_accepted(ExactRecordIdentity, OwnedInputs)
QueuePublications::take_or_discard(ExactRecordIdentity)
SourceDomain::writer_enter(operation, inherited_transaction?) -> WriterTxn
WriterTxn::transfer_child(actual_callable, parent_counted_record) -> WriterChild
```

These are specified obligations, **not existing/implemented Rust methods**. `CompletedIngress` authorizes only completed request bytes in that ingress epoch. It cannot convert a shallow pointer into `TitleProducerBorrow`. `SnapshotSeal` cannot wait on render execution to finish; source capture must own every required CPU byte/selected resource generation and native range/view lease before yielding to a future record. The selected resource split belongs to sibling work, but the missing capture read/write partition is an independent scheduling prerequisite.

Before a production `capture_stage` constructor can be authorized, establish either (a) the exact typed source capture plus job-time evaluation partition, with S1→barrier→fresh S2 observation equivalence; or (b) a fully source-proved synchronous evaluation schedule with every prerequisite available. No such certificate is supplied here. Do not select (b) merely because the raw list is filled; do not select (a) by copying the raw child/proxy graph. The unresolved interval is **before** fill/request source reads through accepted publication and the last stage CPU read, not only the worker's local read duration.

Writer cooperation stays at the common earliest ingresses in the lifetime contract (including06047E50,0638C450,0310D940,0638CCD0,011BC160/7B0,032E6050 and outer drain scopes). Domain admission precedes bank/object locks; nested teardown inherits rather than reacquires/updates a read lock. A writer may wait only for a currently progressing capture or actual already-kicked CPU work whose completion does not depend on that writer. A pending pre-kick record is never an allowable wait target. Mixed source/resource and retire recipes remain sibling scope, not certified whole-body CPU gateways here.

Last CPU use includes bucket callback, outer/child invocation, post-call next read003E7D54, map clears, and actual delegated-child acknowledgement. On begin/barrier/end/abort failure preserve already-recorded resource leases and logical cleanup; do not rewind frame transients referenced by earlier work. Failed enqueue returns/discards only the corresponding owned publication. Shutdown/discard takes the exact record identity and retires its capture/children once, never releases source on pool reuse alone.

## 5. Remaining autonomous prerequisites and version gate

Two additional, bounded static outputs are required: (1) picker callback/allocator lock-order and reentrant snapshot closure for the exact sites listed in section2; (2) typed source-fact versus renderer-state read/write partition for the already-enumerated slot6 owners, both stages, prelude/optional callbacks and non-type35 admitted filler families. The second must prove input availability and S1/S2 equivalence, not repeat the solved large scheduler builder or first-caller census. These are being routed as dependencies of this task. Its production/source closure remains incomplete until they are joined here. The parent `t_37f7eab5` is not completed by this checkpoint.

Every entry/global must use the existing named eboot/version resolver. The evidence's original1.0 numbers are not a1.002 mapping. Entry windows are whole instructions from FDE starts; preserve SysV arguments/return, stack alignment/nonvolatiles, guest record TLS and original continuations. RIP-relative loads/calls in a fingerprint require relocation if an independently certified CPU gateway is later installed. Fingerprints do not authorize a mixed renderer body or new per-callsite cuts. Canonical names must preserve meaningful analyst names and be applied as role comments/aliases by the single writer with save/reopen; that application is not claimed.

Reproduce static extraction in this worktree:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-world-capture-seal/reproduce.py
```

The emitted receipt pins original binary bytes separately from raw source-export hashes and normalized-LF extractor bytes. The local extraction asserts direct picker22/17 and world owner13 counts, validates all selected instruction boundaries and table entries, and records missing exports honestly. No runtime race or nonempty renderer submission is claimed. Git whitespace/diff review and this extraction are the only execution verification, not tests/build/boot.
