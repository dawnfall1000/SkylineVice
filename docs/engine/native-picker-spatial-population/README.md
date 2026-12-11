# Picker spatial population: concrete pointer writers and completion frontier

## Result and scope

**Narrower exact-graph acceptance, not full receiver or lifetime closure.** The spatial source now reaches a concrete shared pointer-writing primitive, `01FCA020`, in both payload modes, with real insertion/update callers, a streamed placement factory path, and actual related-list attach/unlink stores. `061A5140` establishes a nonnull/active **prefix under quiescent completed input**, but neither its ordering against all publishers nor entity/proxy liveness is proved. In particular a real bulk publisher advertises `P+4C` **before** invoking its record-writing callbacks. Actual selected final-vptr/getter closure and the completion-to-filler interval remain false and are autonomously routed as M2/M3 into `t_44a1cac6`.

Exact predecessor `01a11606c1bb402a50b86535ca4a7aa935dbae15` was fast-forwarded into the clean private worktree; it includes `1909055378555a221399c0ef6543b10d0c77ab8c`, `e8fa0c0c` and camera `3a92b7cb`. The five visibility-membership files and receiver-closure README sections1–3 are the pinned input. Original ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`; shared pseudo-C is corroborative, original instructions decide. Addresses, strides and offsets below are hexadecimal.

Only this directory's five files are authored. No runtime/installers/main-tree/canonical-IDA edits, tests, builds, boots, GPU or window work. Alias queue only; no applied names or patch windows. This is static source diagnosis, not an observed crash, a native owner, a whitelist, or a production borrow issuer. The already resolved descriptor/receipt walk, 22-ingress census and full scheduler census are not repeated.

## 1. Actual spatial root and payload attachment

The selected N is a traversed **spatial node**, not the per-view context S and not an entity inferred from a same-offset byte.

- `06221711/172D` copies the contents of **E6B75D0** into **E750F10**. `0623BF8C/BFEC` puts that sampled root into job `E704280+48`. The record's +38 is the distinct address E750F30 (`0623BFDE`), not this root.
- `08BEFEE0` copies original job+30..4F to the root callback's record+30..4F at `08BF0181`. Thus callback record+48 is still the sampled root. `08BF03FA/041D/0984` forwards it to the traversal stack, whose node load is `08BF09A4`.
- Child traversal reads node+28 then node+20 at `08BF0D71/D84`. N+30 is its layout selector: case0 has six payload slots +40/+48/+50/+58/+60/+68; case1 +80/+88; case2 +40. This is distinct from byte[entity+30], which is read later by actual population code.
- Concrete **case0 attachment**: `08BEE460` first destroys/releases its prior root, constructs node N with layout byte0 at `08BEE59E`, then installs payloads at `08BEE67E` (N+40, R12=N+40), `08BEE705` (+48), `08BEE78C` (+50), `08BEE816` (+58), `08BEE8F9` (+60), `08BEE9CA` (+68), finally publishes N to E6B75D0 at `08BEE9DF`.
- The first four headers use `08BEC770` (P+28 bit0 set, P+20=N, allocated qword column P+50); the last two are record-mode headers with bit0 clear. These are attachment/allocation facts, **not entity population**. Their real population is below.

The exact-target root census retains 112 validated RIP references and four direct writes: init `08BCF8C1` (RBX zeroed at08BCF850), clear `08BEE521`, fresh root `08BEE9DF`, teardown `0677D654`. It retains LEA escapes rather than claiming arbitrary indirect writers absent. Other node layouts and child/replacement attachment paths are not exhausted by this case0 constructor. Neither a sampled root nor a header count establishes its continued lifetime.

## 2. Concrete shared entity-pointer writer, not merely storage creation

**01FCA020(entity,index)** is the real known publication/update primitive for both reader layouts:

1. Nonnull entity is saved in RBX (`01FCA042..051`). Its spatial placement word `entity+A4` chooses E76AF30 (bit0 set) or E76AF28 (clear), extracts a14-bit header slot from bits1..14, checks the header-pool live bitmap, and computes P at `01FCA0A9/0AE`. This is a **spatial-header** pool lookup, not the second canonical **entity** E799500 validation from fresh ingress.
2. Before writing the pointer, it calls entity virtual+240 at `01FCA460` on the non-C/D numerical branch, virtual+228 at `01FCA493`, selected receiver virtual+198 at `01FCA5CE`, and helper003642B0 at `01FCA650`. Reaching a caller is not proof of completed publication or no reentry; dynamic targets and their ownership remain conditional.
3. Bit0 clear: `01FCA682..697` forms `qword[P+8]+50*index` when index<u16[P+4C], otherwise RAX stays zero; `01FCA69B` writes **[record+0]=entity**. It does not silently skip an out-of-range record. Bit0 set: `01FCA704..713` writes **qword[P+50][index]=entity**. These precisely join the two original local-emitter reader modes inherited from01a11606.

The exact original E8/E9 caller scan validates **eight direct calls**: `00362DE4`, `01FC99C0`, `01FC9DA0`, `01FCAB3B`, `0226962C`, `06F36391`, `08BD8647`, `08BEC24C`. This is a finite direct-edge census to a known primitive, **not proof that no inlined/indirect/copy writer exists**.

Actual known insertion/publication routes:

- `08BEDFC0` receives an entity vector and node. It drops null input entries at `08BEE081`, partitions by **entity+34 flags and entity+30 kind**, then the six calls `08BEE103/11A/131/144/157/16B` pass node+40/+48/+50/+58/+60/+68 to `08BEC130`.
- `08BEC130` record-mode arm calls `01FC9840`; the column-mode arm checks nonnull entity and capacity, increments P+4C at `08BEC1B7`, writes entity+A4, conditionally invokes entity+190, then calls `01FCA020` at `08BEC24C`. `01FC9840` similarly reserves its slot, updates entity+A4 and calls the same primitive at `01FC99C0`. Their nonnull **input** tests do not guarantee that all advertised slots already completed their leaf writes.
- `01FC9C90` selects the same six root payloads by flags/kind, or branches into subtree placement `01FCC4C0` using a separately resolved source. It calls01FCA020 at `01FC9DA0` or record insertion01FC9840. `01FCA9E0` accepts an explicit payload and calls the same column/record paths (`01FCAB3B`/`01FCAED9`), or routes via01FC9C90. These are actual attach/update/migration inputs; they do not witness final construction.
- `011D1020` partitions its real input vector `qword[input+8]`, count u32[input+10], into six root payload batches. Record-mode arms use01FC9840; column-mode arms use012E17E0. The input-vector writers and every class selected from them remain an actual-membership frontier, not an inferred whitelist.

## 3. Bulk reserve is earlier than pointer-write completion

`012E17E0(P, entity_vector, count, executor)` checks `old u16[P+4C]+count < u16[P+2A]`, then **stores new P+4C at012E1831**. It subsequently builds embedded records with invoke `08BD8550`, copy `0047CBA0`, drop `000012D0`, and calls executor virtual+10 at `012E18C1`. The post-invoke drop at012E18D4 does not prove execution was synchronous. No executor wait/reentry classification is invented here.

`08BD8550` actually reads the pointer vector in chunks of at most40 elements, writes each entity+A4, conditionally calls entity+190 at08BD8636, then calls01FCA020 at08BD8647 and increments per-kind counters. Unlike the preceding partition it does not first null-test the loaded entity before reading+A4. Thus the original producer must supply a completed nonnull source vector and preserve it through the real executor's **last callback**, not just012E17E0 return. Full bytes/FDE ends and call records are retained.

This is a new concrete completion edge, not the already solved global visibility append. Neither P+4C nor primary cursor XADD is a completed entity-publication receipt.

## 4. One live placement-source join; final factory identity remains open

`067460E0` has a real source path into root population:

- It uses each placement source's +20 identity to select a live mapped entry via E561800 and E758078, with provider `qword[E758058 + u32[E758060]*mappedIndex]` at `0674635E`.
- `06746380` invokes provider+28 with ESI=C and EDX=placement byte+7D; a null returned pointer is skipped. ESI=C is a **factory operation argument**, not proof of returned entity kindC. The returned entity receives virtual+50 (`06746398`) and virtual+38 (`067463B5`) with the actual placement record/provider/owner inputs.
- After those calls, it derives a canonical-format handle using **byte[entity+30]**, the corresponding E799500 header/base/stride and generation entry (`06746441..477`). It stores the **same entity pointer** into its temporary vector at `06746491`, and `06746581` passes that vector to08BEDFC0. This is a real population-to-canonical-handle-encoding join. It is not the independent fresh-ingress validation, nor proof that provider+28 and entity+38 completed an identified final vptr.

The remaining membership task starts at these exact virtual factory/placement calls and at011D1020's actual vector producers, then joins all other admitted01FCA020 source/copy/replacement paths and the independently supplied fresh01EB3210 handles. Do not rediscover the known constructor finals from19090553, count destructor/base-reset references as live publications, or turn the inherited19 tables/42 references into a complete selected-set certificate. No genuinely additional getter is declared selected here. The default00365050 unknown+238 dispatch and every genuinely additional +238/+240 target must remain gated until this producer-to-final-vptr relation is proved through terminal calls/reads and wait/reentry classification.

## 5. Related pointers: actual attachment and unlink stores

The earlier missing related-pointer writer is narrowed to concrete linked records, not an allocation guess:

- `040F160F/1632` installs **0039C170** in ABC5680; `040F1619/1640` installs **00334610** in ABC5688. The cells' file qwords are zero and have no RELA; the executable stores, not initial zeros, establish these callback identities after initialization.
- `0039C170(entity)` first resolves00396F20(entity+9C), then tail-calls0039C1A0 only on a miss. The latter can invoke the actual per-kind column provider's virtual+10; returning a record or allocating it is not its final pointer publication.
- `02DA2A50` calls ABC5680 for the attaching entity (`02DA3C27`) and chosen parent (`02DA3C66`). It unlinks previous parentage at02DA3C59. It computes **child=qword[childRecord+8]&~F** at02DA3C6C/70. If parent's +18 is empty it stores child at **02DA3C7F**. Otherwise it walks sibling record+20 through00396F20 and stores child at **02DA3CC5**; empty initial sibling rejoins through02DA4B2C. It then stores parent in childRecord+10 at02DA3CC9. Parent selection and record+8 owner publication remain separate provenance edges, not guessed allocations.
- `00333B10` is the complementary actual replacement/unlink: **00333BB2** writes parent's record+18 to removedRecord+20, or **00333C56** writes predecessor record+20 to that next pointer. It clears removedRecord+10/+20 at00333B30/45, with conditional callbacks and numerical-state reset; it is not a retain or a final entity constructor.
-00396F20 uses `E76F6F0+238*((handle>>11)&1F)`, u32+14 map-row width, byte+39 column (FF means absent), u16 mapping at `[+20]+2*(width*(handle&1FFFF)+column)` (FFFF absent), then the **mapped index times entry stride** from `[+30]+10*column+8`, added to entry base. It does not canonicalize an arbitrary related pointer or validate its final vptr.

These actual +18/+20 stores feed064AA440's existing conditional +18 recursion and ESI0-only +20 tail, with BF0BF60 handle exclusion retained. They close **known attach/unlink writer paths**, not every writer/actual class or object lifetime. Fresh01EB3210 still performs the independent second E799500 pool validation via object+30. Null-drawable constructor publications01180DC4/02C27F93 remain excluded as active ingress witnesses without a real later drawable writer.

## 6. What compaction proves, and what it cannot prove

`00365AD0` can explicitly **clear row+C bit0 at0036956B** before the global batch append. Nonnull source emission therefore does not imply the filler's active bit remains set.

`061A5140` first partitions the primary span by `(byte[row+C]&1)!=0 && qword[row]!=0` (`061A51A5/1AB` and tail51CC/1D2), swaps whole20-byte rows, and holds RDX as the accepted-prefix end. Later partitions only permute subsets within that accepted prefix; they do not introduce an invalid row. `061A5315/5318` adds `(acceptedEnd-oldCursor)` to the global cursor. **If all input writes completed before this routine, no conflicting writer runs through its return, and oldCursor is still the cursor being truncated**, its resulting visible prefix contains only bit0-set, nonnull entities. This conditional local property is true; it proves neither proxy+28 nonnull nor liveness/final construction.

The missing exact temporal implication is now:

`all spatial fill callbacks + visibility postprocess/copy complete ->061A5140 -> no subsequent append/bit clear/reset/source replacement ->064CF3D0's last row/proxy/getter read`.

The filler still zeros R13 on bit0 clear at064CF435, dereferences `[R13+28]` unconditionally at064CF438, then invokes proxy+60 at064CF45B before category filters. No guard, synthetic null-success, or source-liveness claim is added. The collector does not execute a scheduler or prove these preconditions hold in any actual frame.

## Handoff and reproduction

M2 = actual source populations/canonical final receiver/getter closure; M3 = exact callback/append/compaction-to-filler completion and exclusion interval. They are separately routed evidence prerequisites into t_44a1cac6; exact card IDs and this checkpoint commit are in the board handoff. B1's bank interval, R2/t_0385bcc4 lifecycle/camera/reset and t_8977cc6f provider wait-holder analysis are **not duplicated or awaited**. M3 must consume their eventual exclusion constraints without redoing them.

All broad gates in evidence.json remain false: selected membership/getters, mask-pass active/live invariant, source completion, bank/lifecycle/camera, whole-world lifetime and production issuer. The three true fields concern only concrete known pointer writers, known related attach/unlink paths, and conditional quiescent compaction-prefix correctness.

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-spatial-population/reproduce.py
```

This CPU-only extractor hash-checks the original image, starts each decode at its true FDE and retains its real end/full bytes, exact stores/control transfers, raw RELA records (and explicit zero/no-RELA cells), targeted references, source-export fingerprints and predecessor five-blob hashes. Missing pseudo-C uses original bytes, not invented text. Four own documents are sealed over **canonical Git blob bytes**, separately from raw ELF/pseudo-C; evidence.json does not self-hash. Emitted counts are authoritative. Static extraction/schema/manifest/whitespace checks are not tests, execution, race-freedom or installed-renderer witnesses.
