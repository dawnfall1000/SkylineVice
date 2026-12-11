# Picker receiver selection and phase publication

## Result and scope

**Source-pinned receiver/publication checkpoint, not a no-reentry or production-lifetime certificate.** This report narrows the actual selection paths, separates live construction from destructor vptr rewrites, resolves the picker teardown store, and identifies the additional camera epoch's exact configured node. The unresolved edges are explicit in `contracts.tsv` and `evidence.json:frontiers`, and must remain dependency-gated in the board. No production token or complete world-source lease is authorized.

Required base `e8fa0c0cd8dbd0665f9eef481cc47e1de3f37062` was merged into this private worktree; the later camera evidence `3a92b7cb6cf03e2f071c20efc2f3d63e2075ff68` was merged separately after its queued steering was read. Runtime ancestry is `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; neither report substitutes for the executing integration revision. Original ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Addresses and offsets below are hexadecimal unless called decimal. No 1.002 address mapping or runtime observation is claimed.

Only this directory's five deliverable files are authored. Ancestor merges bring their pre-existing files; they are not new changes by this task. No runtime, installer, main-tree or canonical IDA edits, tests, builds, boots, GPU or window operations. `names.tsv` queues aliases for the canonical single writer; nothing was applied to IDA. Original evidence spans are not trampoline/replay authorization.

## 1. Ingress selection is a pool-to-canonical-entity conversion

`01EB3210` does not accept a receiver vptr whitelist. On its fresh request path it validates a handle using `E799500[(handle>>17)&1F]`, index `handle&1FFFF`, pool entry generation bits17..26 versus handle bits22..31, and the pool's live mask at header+28. For an admitted slot it computes `pool.base + pool.stride * index`, reads **byte[object+30]**, chooses a second pool by that byte, and rematerializes the canonical handle from that pool's base/stride/generation record. It validates that canonical handle again before producing R15=entity. The byte+30 load and second resolution are real type-selection edges, not permission to assume the original handle's pool is already the entity's pool. See original full FDE and the ingress-resolution spans.

`03E9F500` publishes these named pool-header aliases (the function is conditional on E76F6E8 and per-alias once bytes):

| E799500 index | Header source | Publication |
|---|---|---|
|1|C31D4D0|03E9F52A|
|2|D827180|03E9F54D|
|3|DCECE80|03E9F570|
|4|DCEBCB0|03E9F593|
|5|C57ECE0|03E9F5B6|
|6|C3B0B90|03E9F5D9|
|8|D4B6160|03E9F5FC|
|9|CD74858|03E9F61F|
|A|C31D4E0|03E9F642|
|C|D6663D8|03E9F665|
|D|C31D4D8|03E9F688|
|E|D51BF08|03E9F6AB|

These are **twelve observed static publication arms**, not an exhaustive pointer-write or live-class certificate. Header allocation/initialization and pool pop prove storage ownership, not final object vptr or completed construction. In particular index7/other entries are not declared permanently null merely because this initializer omits them. Closing actual selected receiver membership requires following all admitted pool population/placement paths, canonicalizing byte+30 and final-vptr publication; this remaining edge is R1.

The established callback exclusion stays intact: `01180DBA` and `02C27F72` pass null drawable RSI into `01180F50`, and the composite factory stores that value in proxy+8. Neither publication `01180DC4` nor `02C27F93` is an active ingress +48/+60 witness without a later real drawable writer. `0117BDDE` is the distinct drawable-bearing construction. The aggregate bounds getter may still run in other source consumers; the null-drawable exclusion is specific to the ingress tests.

## 2. Snapshot's actual list producer is the picker filler

For the installed phase object's **raw phase ID2D (decimal45)**, `064C2BF0` uses jump-table cell `09D2FB88` to select arm `064C2CF6`, whose call `064C2CFB` executes `064CF3D0`. It is not the raw23/decimal35 filler `064C2D20`.

The dispatcher forms slot `D4B61A8 + 548*signed(updateBank) + 208 + 18*phaseSlot`; slot+8 is the world header and slot+10 is the phase. The filler and snapshot have the same **header formula**, but their actual identity join is still conditional: dispatcher064C2C22 uses the index table `u32[C906408+1D0+4*workIndex]`, whereas snapshot0036E4E6 uses `u32[phase+C]`; each samples E6B6FE8 independently. The snapshot's `R=qword[D4B61A8+548*bank+210+18*phaseSlot]` has backingR+20 and u32 countR+1C. `0036E3F0` walks row stride20 and reads entity at row+0. Constructor0198FEE1 initially writes phase+C=-1;061C072D publishes the work-index table slot. Equality of those selected slots and bank stability across fill/snapshot are **not proved here** and remain R1. Other phase headers atR+118/+140/+168 do not establish picker membership.

`064CF3D0` traverses 20-byte-hex visibility rows `[C186CE0, qword[C2F9E60])`. It tests `(qword[row+10]>>8)&selectionMask`, sets entity=qword[row] when dword[row+C] bit0 is set, **otherwise sets entity=0 and still dereferences entity+28** (064CF42D→435→438), and invokes **proxy+60 at064CF45B** with `(RDI=qword[entity+28], RSI=entity, RDX=slot.phase, RCX=&u16 initially1)` **before** its entity-category filters. A successful row then writes entity at064CF4F5 and proxy at064CF500. The category tests are not a vptr proof and cannot exclude an earlier callback.

One concrete ingress to that visibility table is `064AA440`: LOCK XADD cursor at064AA47A reserves20 bytes, followed by the raw entity pointer store at064AA488. `06239980` resolves BF0BF58's requested handles through the same pool table and calls this publisher at06239A8B. `064AA440` additionally follows `00396F20`'s +18 related pointer, conditionally recursing with ESI0 at064AA62B. Its +20 tail-loop arm runs only with ESI0; the external caller06239A8B passes ESI1 and suppresses that arm at the top level. Both arms exclude related handles already in BF0BF60's selected list. These conditional related-object edges remain part of source membership; the original requested handle list alone is insufficient. `061AAF10` filters/compacts/sorts visibility rows. `061A5140` also removes invalid/bit0-clear rows and truncates the cursor by a negative-or-zero delta at061A5318. No retain or vptr-type proof follows from that compaction. Row bit0 clear is **not a no-work arm in the filler**: the producers must establish its nonnull active-entity invariant before consumption. `064AA48B` writes the initial bit0=1 via constant13DCCCCCD.

There is a concrete pointer-indirect publisher frontier, not merely a hypothetical missing RIP store:0623B888 publishes C186CE0→E6EF770,0623B88F publishes **&C2F9E60**→E6EF778, and0623B8A4 publishes capacityB98C→E6EF780. Its numerical extent ends exactly atC2F9E60. A second table/C186CD0 cursor descriptor is published atE6EF788/790/798. Consumers of these E6EEB90/E6EF7xx descriptors can write through the escaped cursor/table addresses; a direct RIP-reference census cannot bound them. Their actual consumers, row population and phase slot/bank join are R1.

Lifecycle writers also matter:064C0B43 resets C2F9E60 to C186CE0; its callback064C0B00 is installed by address references037D4477/037D59FE. Initialization069A4589 repeats the reset. `04FC2740` conditionally clears the twelve pool aliases at04FCA606..A79D and their once bytes (each arm requires its once byte and nonnull source header). The second pool resolution at01EB37C6 and related-object publisher divisions at064AA5B7/064AA64F do not add a null-header fallback. Reset/reconstruction must therefore be quiescent against those reads, not turned into synthetic null-success. These lifecycle scheduling edges join R2; the pool population/membership portion remains R1.

## 3. Vptr references are not final construction proofs

The collector scans executable bytes for exact RIP targets of the nineteen inherited entity address points, then accepts only instructions on a decode from the original FDE entry. It retains all42 such instructions and separate following-store spans. This is a **reference census to an input set**, not discovery of every entity class. It does not derive arbitrary vtables by subtracting238/240 from every relocation.

New final construction evidence:

| Address point | Original construction evidence | Limit |
|---|---|---|
|A1C3030|00CFA460 writes pool-kind1 at+30, final store00CFA67F;03404E20 also constructs it using incoming kind|Common calls/other derived rewrites still require placement-path join|
|A147580|00CFA830 writes kind4, final store00CFAAAF;027BADC0 final store027BB03D after027BA140|Not every reference is a fresh publication|
|A15C0B0|027BC2E0 calls027BA140 then stores027BC606|Pool/storage-to-factory coverage not exhaustive|
|A1C3AC0|05708C30 writes kindC at05708D83, final store05708EF6;0570EEA0 writes kindC at0570EFF7, final store0570F155|Previously inherited-only; the first function lacks pseudo-C and is retained as full original FDE|
|A1C41E0|01A33610 writes kindD at01A336F4 and final vptr01A3385D|Original construction, not inference from a destructor|
|A38D858/A38DCF8/A38E198/A38E638/A38EAF8/A38EF98/A38F458/A38F918|027B7710 arms select R15 from the D827180 pool, call027BA140 with ESI2, then common final store027B7946|Eight arms converge on one engine constructor; no per-callsite native arm requested|
|A284FB0|D4B6160 pool pop; ESI8→02ADD0E0 then final store02ADC7A1|Bounds0820A170 is numerical; does not by itself prove drawable-bearing ingress|
|A2852C0|ESI E→02ADD0E0 then final store02C27F74|Null drawable publication02C27F93 remains excluded at ingress|

Critical negative correction: `00CD7EC0`, `00CDA560`, `00CDB5F0`, `00CDAFD0`, `00CD9B60` and their analogous wrappers contain **destruction/base-reset** vptr stores. Their pool-record recycle/derived cleanup makes them unsuitable as fresh-object publication witnesses. In particular all captured A1C3DD0 references are on cleanup/reset routes (00CDAFD0,00CDB2A0,066FBAA0,066FBB00,066FEB00,0671DD60); A38FDD8 has destruction entries00CD9B60/080F9DF0. A1C3370 is a base-construction state installed by027BA140 before its three direct callers' derived rewrites; A1C37B0 is a base state in the listed constructors and destructors. They remain valid table-layout evidence but are not promoted to extra live selected types.

All nineteen inherited tables' +238/+240 targets remain the five known bodies `003651F0`, `0154EE00`, `00365050`, `0820A170`, `08217AE0`. Their original decodes are retained. The non-diagnostic selected paths contain only bounded table/bounds reads and numerical transforms; `00365050` itself dispatches +238 on non-default selected local getter. That indirect edge still requires actual membership. The original diagnostic marker A3E9C98 is zero without a RELA record; direct CALL0 branches are not semantic callbacks. No newly established getter body adds ingress/snapshot recursion or a wait. **This is a conditional graph certificate for the recovered targets, not all actual pool receivers.** R1 therefore keeps global no-reentry false, including all listed proxy+60→entity+240 calls and snapshot0036E80B(+240)/0036E84A(+238).

## 4. Phase publication and destruction are asymmetric

The direct RIP-reference census of BED1A50 and D03D868 finds three destination writes and no LEA of either cell: constructor03FB9A4E→BED1A50, builder036E072B→D03D868, teardown0472C85A→D03D868. This scope is executable RIP-relative instructions validated from original FDEs; it does not prove absence of arbitrary computed-address mutation or data races.

The original construction order is:

1. Builder036E01B0 tests D65C1D0 at036E01D2 and returns without rebuilding when nonzero. Its fresh path allocates8FC0 bytes at036E0711.
2. Constructor03FB9710 sets ID2D through0198FEC0, writes root vptrA1BAE00 at03FB9732, publishes BED1A50 at03FB9A4E, **then continues initializing the phase** through its return.
3. Builder returns from the constructor and writes that same saved R12 to D03D868 at036E072B, appends the phase list pointer at036E0740, and later publishes D65C1D0 in the larger builder. BED publication is earlier than constructor completion; no acquire/release protocol may be invented from these plain stores.

The previously ambiguous0472C85A store is **definitely null**, not another phase constructor: EAX is cleared at0472C82E, D65C1D0 is cleared at0472C830, then D03D868 at0472C85A, before the phase-list deleting virtual+8 loop at0472C88C. The entry is reached by the real tail044A1041 only when callback044A1010 receives event1; event8 takes a different update/wait path.

A1BAE00+8 relocates to06457710. That wrapper calls body06457520 then tails003A4CA0 with ESI8FC0. The body frees phase+3490 when capacity is nonzero, resets the three queue counts, rewrites root vptr toA1BA650 at064576B2, then toA2B8710 at064576E8. Both transitional tables also have zero-return +28/+30 leaves, but that is not protection against the later freed/reused object.

**BED1A50 is not cleared by this teardown or the selected destructor.** It still names the former object after D03D868 has become zero and the destructor/free runs. This is a concrete stale-alias interval, not an observed runtime use-after-free. Subsequent reconstruction overwrites BED before publishing a new D03D868. Therefore the truthful invariant is *same object after successful construction and before quiescent teardown*, not *the two globals are equal throughout every lifecycle*. The required quiescence against admitted ingress, phase-list readers, snapshot and camera activation is R2. A new lock only around the two cell writes, pointer equality guard, or dummy phase would not prove it.

## 5. Camera consumption is not the queue snapshot

Supplemental3a92b7cb is source-pinned, not treated as a completed scheduling proof. Ingress's A91990C CAS at01EB384D is separate from row queues. The picker phase+B8 method06457910 reads A91990C at06457944, mutates the selected viewport, then plain-stores float bits41F00000 (30.0f) at064579BF. Snapshot+90 never consumes/resets it. The caller01963020 invokes+B8 at0196336C with phaseRDI/viewportRSI. The06221690 path excludes picker by zero+B0; enabled picker can enter06239980→01963020 at0623AAA4. The phase list count is sampled at0623AA24; phase+752 and+58/+B0 are tested at0623AA53..A7C. This is not a permanent phase-disabled exclusion.

Targeted configured-node recovery (not a repeat of the large scheduler census):

-042C2E69 selects callback06239980;042C2E70 sets registration key0692AC8F;042C2EBB calls0283DB90. The exact returned row is saved at **[rbp-130] by042C2EC9** until its later reuse at042CD6E9.
- Four later uses of that same saved row append it as a predecessor: stores042C58C5,042C5E21,042C6533,042CD69F. On the first three paths, last-row selection resolves callbacks06246C10(key01EF6B78),06246C50(key82E6B608),06246CA0(key54B97D74), respectively. The fourth resolves062491E0(keyA3DBF8C7). Camera being registered earlier is not the proof; the retained saved-row loads and config+F00/+F08 stores are.
- The camera row's own preceding config appends remain a specific incoming-order frontier. For example042C33BA loads [rbp-188] before append042C33D1; later appends load independently saved row handles. A spilled pointer's current meaning must be recovered at its exact definition; the same stack slot is later reused for growth temporaries. No camera→snapshot or every-ingress→camera edge is inferred from append order, labels, or the downstream four nodes.

R2 now includes the exact configured predecessor/phase-enabled schedule of0692AC8F against admitted ingress contributors and phase+90, plus lifecycle event1 teardown/event20 reconstruction. The domain must preserve **two distinct observations** (row snapshot/reset and camera max/read/reset), not silently make+90 consume the scalar or fold both into one invented epoch. A source-order exclusion or explicit exact protocol is still required; camera/full-ingress gates remain false.

## 6. Required handoff, not invented completion

- **R1 — pool/visibility selected receivers:** close canonical entity membership from the twelve header sources and all other admitted pool publishers, final construction/placement and related-record00396F20+18/+20, including pointer-indirect E6EF770/778 descriptor consumers, and prove phase+C versus C906408 indexed slot plus fill/snapshot bank identity. Then close any genuinely additional +238/+240 implementation through its terminal reads/calls. Current nineteen tables and42 references cannot authorize a whitelist. Keep null drawable ingress exclusions separate from snapshot eligibility. This task does not repeat the solved22-call ingress census.
- **R2 — phase/camera quiescence:** prove the configured lifetime order from044A1010(event1)→0472C820 through06457710/free and036DC7C0(event20)→036DC5F0→036E01B0, against every admitted phase/list/ingress/snapshot/camera reader, pool-alias reset04FC2740, visibility cursor reset064C0B00 and init069A1170; resolve0692AC8F's saved incoming predecessor handles and actual dependencies. The exact stale-alias interval and camera node are now known. No whole scheduler rebuild/census, state-shape guard, synthetic synchronous return or wait for an un-kicked record is an acceptable substitute.
- Guard/libc/semaphore/TLS allocator provider ordering belongs to existingt_3ba89701; this report neither duplicates it nor waits for it. Even complete R1/R2 would not grant whole-world resource lifetimes or the production issuer.

The remaining edges are autonomously routed as evidence-only dependencies into t_44a1cac6. That parent must join the resulting contracts before enabling a production constructor; completing this checkpoint is not completion of the parent.

## Reproduction

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-receiver-closure/reproduce.py --source-root D:/SkylineVice
```

The CPU-only collector hash-checks the original image, parses real FDE ends, decodes from original entries, validates selected ABI/store/table assertions, retains raw dynamic/PLT RELA records, reruns the exact-target RIP-reference census and hashes available pseudo-C exports. Missing exports retain original full-FDE code. Large builders retain full bytes/hash and selected original spans rather than implying pseudo-C exists. It seals documentation/extractor hashes over canonical Git blob bytes (Git's CRLF→LF clean conversion), separately from raw ELF/source fingerprints. The emitted `counts` are authoritative. Independent Reviewer-Claude checked original instructions and found six correction areas (active-bit null dereference, conditional slot/bank join, related-arm policy, pointer-escaped publishers, lifecycle resets and an overstated alias). Those corrections were joined into the authoritative README/TSV/collector and locally re-extracted; no second full independent review is claimed. Source extraction and whitespace/manifest checks are the only executed verification; no race freedom, installed hook, title rendering, test or boot witness is claimed.
