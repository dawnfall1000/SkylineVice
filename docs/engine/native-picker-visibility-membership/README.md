# Picker visibility membership: escaped batch append and slot publication

## Result

This is the **source-pinned narrower-graph acceptance path**, not an actual-selected-receiver or production-borrow certificate. The escaped visibility descriptor is resolved to its concrete batch callback, local row emitter and two payload layouts. The second descriptor is a range-receipt publisher, not a second entity row table. The phase's constructor slot publication is now joined to the work-index table structurally. Actual selected source population/final vptrs, active-row scheduling and the fill-to-snapshot bank interval remain false gates and are routed as explicit autonomous prerequisites into `t_44a1cac6`.

Baseline merged exactly `1909055378555a221399c0ef6543b10d0c77ab8c` (including `e8fa0c0c` and camera `3a92b7cb`). Original ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses/offsets below are hex. This task reads the five `native-picker-receiver-closure` files; their evidence's original 69 FDEs/167 spans and nineteen input tables remain prior evidence, not newly proved actual membership. The collector pins all five baseline Git blobs and verifies the four-file canonical manifest inside that baseline evidence.

Only this directory's five files are authored. No runtime, installers, main tree, canonical IDA, tests, builds, boots, GPU or window changes. Names are queued aliases only. Instructions here do not authorize a patch window. Runtime integration ancestry remains `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; no executing-build identity is inferred from this report.

## 1. Escaped descriptor: actual consumer, not a RIP-store guess

Camera task `06239980` installs the following fields in context **S=E6C7200** (its R12 is assigned by `0623AE78`):

| Context offset | Global cell | Value / role |
|---|---|---|
|28560|E6EF760|00365AD0, local visibility-row postprocessor|
|28568|E6EF768|010E2A30, pointer-list side callback|
|28570|E6EF770|C186CE0, primary row base|
|28578|E6EF778|**address** C2F9E60, primary cursor cell|
|28580|E6EF780|B98C primary row capacity|
|28588|E6EF788|C171510, secondary 10-byte receipt base|
|28590|E6EF790|**address** C186CD0, secondary receipt count cell|
|28598|E6EF798|157C secondary receipt capacity|

Original publications are `0623B86C/87A/888/88F/8A4/8B5/8AE/8BC`. Primary extent `C186CE0+B98C*20=C2F9E60`; secondary extent `C171510+157C*10=C186CD0`. These numerical extents do not supply concurrency/capacity ownership. The context prefix at E6EEB90 is offset27990, **not** the base from which these 285xx offsets are measured. Its 370-byte prefix copies do not copy the descriptors at BE0 relative to that prefix.

Actual root callback registration: `08BEFEE0` loads callback08BF03B0 at `08BF0152`, stores it to recordE705B70 at `08BF0159`. That callback constructs work records with callback08BF2680 at `08BF0B20/2F`; helper08BF2490 constructs the same callback at `08BF25A1/A8`. Both store a payload header into record+40, masks into+48, count into+60, start into+68. The helper is reached by eight direct calls inside the root; this is a finite original call-edge count, not a scheduler census or an execution witness.

`08BF2680` builds local context C on its stack. `08BF26D8/6ED` installs C[0]=S. It copies record+40 into C+1E0 (`08BF26FB`), +60 into C+1E8 (count), +68 into C+1EC (start), +50 into C+264 (flags), +48 into C+268 (mask). Local output header at rbp-2830 starts with capacity140, count0; rows start at rbp-2820 with stride20. Original calls/stores:

1. `08BF275B` calls **010DB7A0(C, output_header)**, producing local rows.
2. `08BF2771` calls `[S+28560]` = **00365AD0(rows,count)**, before global publication.
3. If count is nonzero, `08BF278E` loads `[S+28578]` = &C2F9E60; `08BF2795 LOCK XADD [cursor],count*20` reserves a global span; `08BF27A7 memcpy` copies completed local rows there. The reservation precedes the global row copy; the cursor is not a completion receipt.
4. `08BF27BE/C5` load secondary base/count-pointer. `08BF27DC LOCK CMPXCHG16B` claims a zero secondary entry for **{global span pointer, row count}**; on failure it rereads the count cell and retries. `08BF27F7 LOCK INC [count_pointer]` advances the secondary count after the receipt store. These are not entity pointers at stride20. Capacity fields28580/28598 are **not read by this callback**; this observation does not prove capacity never matters elsewhere.

The executable displacement scan independently finds the real 28560/568/578/588/590 consumers. Identical displacements also occur in06419CC0 and08302290; they are retained as **unjoined base identities**, not automatically interpreted as writes to S. RIP references and literal-displacement scans do not discover arbitrary derived aliases; `visibility_producer_set_closed=false` remains mandatory.

## 2. Source narrowed to concrete spatial payloads

The primary cursor escape is no longer an unspecified indirect callback. Its batch source is `P=qword[C+1E0]`, supplied by the actual work record+40. Root08BF03B0 selects source node N from its supplied node-pointer array (`08BF09A4`), then uses these arms:

| Original node case | Payload P passed to batch records |
|---|---|
|byte[N+30]==2|qword[N+40], direct arm08BF0A03 -> record store08BF0B5D|
|byte[N+30]==1|qword[N+80] and qword[N+88], calls08BF0C31/51|
|byte[N+30]==0|qword[N+50/+58/+40/+48/+60/+68], calls08BF0CDE/CEF/D00/D11/D22/D4E|

The case byte is a **spatial-node layout selector**, not proof of entity pool-kind byte+30 or an entity vptr. In08BF2490, P+4C controls accepted batch count, P+28 bit0 changes flags, and record+40 receives the incoming P. The last field above, N+68, is a payload header here; do not confuse it with work-record+68's start index.

`010DB7A0` then branches on byte[P+28] bit0 at `010E0925`:

- **Bit0 clear:** `010E0A2F..3E` forms `qword[P+8]+50*start`. A compacted original-index vector selects the item; `010E26EA..2727` loads the entity qword at the selected 50-byte record's offset0. `010E2865/2869` writes output.entity and dword output+C=(entity!=0).
- **Bit0 set:** `010E092F..3A` forms `qword[P+50]+8*start`. `010E2242/24A` uses the compacted original index to load a qword pointer. `010E2026/2034` writes output.entity and dword output+C=(entity!=0).
- Both write numerical distance at+8, selected mask/quantized byte at+10, packed policy at+18. The selector arrays are filtered through `010E2A70` at `010E0907`; a compacted index is **not** a fresh canonical pool handle. No second E799500 lookup or final-vptr check occurs at these emission stores.

The auxiliary callback `010E2489` uses `[S+28568]`=010E2A30 on a **different local pointer list**. That terminal body checks pointer+F9 bit0 and writes through pointer+F0; it does not append primary entity rows. It is not a row-retain operation and its pointer-list identity must not be conflated with output_header rows.

These are actual source paths, but not actual selected class closure. Remaining exact source edge **M1** is:

`selected N payload slots -> P+8 (50-byte records) / P+50 (qword column) + compacted index -> entity -> byte[entity+30] canonical-pool placement/final vptr -> +238/+240`.

Join the payload writers/attachment/population (including replacements), not just allocation. Fresh ingress01EB3210's independently supplied handle pools and064AA440's related00396F20 records remain part of the complete membership obligation. The latter resolves a per-kind column in E76F6F0 with stride238, live column selector+39 and mapped entry stride; pointers at resolved-record+18/+20 still need their writer join. Neither those pointers nor inherited nineteen tables authorize a whitelist. No genuinely additional getter is declared selected here; all-selected no-reentry stays false, including default00365050's unjoined+238 arm.

## 3. Active/nonnull invariant is still a producer/order obligation

Both batch emitter arms explicitly set row+C to the boolean of the loaded entity. That proves consistency of **that local row's flag and pointer at emission**, not that every admitted row has bit0 set.00365AD0 then processes local rows before global copy; its branch at row+C and mask-dependent entity accesses must be included.061A5140 can subsequently remove invalid/bit0-clear rows and truncate the cursor;061AAF10 filters/sorts. None is a retain.

Picker filler064CF3D0 still tests selectionMask against row+10, sets R13=0 when row+C bit0 is clear, and then dereferences [R13+28] at064CF438. proxy+60 at064CF45B precedes category tests. There is no skip or synthetic fallback to add. The exact missing implication is **mask passes at filler => row+C bit0 set and entity/proxy still live**, across batch postprocessing, append completion, compaction and filler. Publication XADD alone proves none of it. Even active bit and pointer consistency would not prove proxy+28 nonnull or final construction. M1 must close those original source/order facts; no null row is claimed observed.

Keep the original null-drawable constructor exclusion:01180DC4 and02C27F93 do not witness ingress+48/+60 without a later drawable writer. Snapshot eligibility cannot erase it. No waits or reentry are ruled out for unjoined receivers. Existing known numerical getters remain conditional certificates from the pinned baseline, not complete selected-set proof.

## 4. Phase slot publication joined; actual bank interval not joined

New structural join (under completed, unmutated registration):

1. Picker constructor sets EDI=7, RSI=this and calls03FBA350 at **03FB99C2**; stores returned EAX into **phase+C at03FB99D5**, superseding initial -1 from0198FEE1.
2. Registration computes `s=old u32[D4B61A8+C+4*7]+u32[BF14320+10*7+8]`. It stores phase into `D4B61A8+208+18*s+10` at03FBA39E and the **same phase** into bank1 `D4B61A8+750+18*s+10` at03FBA3C7. Header initialization03837000 and exact picker+A8=064579E0 apply to each bank separately; the latter sets header's first qword to200000003. They do not prove the two allocated headers are the same pointer.
3.061C0650 enumerates bank-selected slot.phase pointers with EBX as physical slot. For a nonnull phase with byte+752==1 it writes EBX to `u32[C906408+1D0+4*workIndex]` at061C072D. For the completed picker registration that is **s**, i.e. phase+C, rather than a second unrelated ID namespace. The identity requires the work item selected for that registered phase and no intervening registration/table mutation; not every workIndex names picker.
4. Dispatcher064C2C22 uses that work-index table; snapshot0036E4E6 uses phase+C. Both select the header at `D4B61A8+210+548*bank+18*s`. This closes the missing constructor/publication relation, **not** actual sampled-bank equality or header lifetime.

The targeted exact RIP census of E6B6FE8 retains every accepted instruction and its real FDE. Original direct writes: init08BCFDFD, flip064FE7E5,08BD3B19,08BD4191,08BD438F,08BD4583,08BD476A,08BD495C. The seven non-init stores are 1-oldBank. It also retains real LEA escapes in0197D3B0/0197DD10; these selected read-address escapes are not silently dropped or taken as a complete indirect-writer exclusion. A formula, nonnull phase or these writes' existence alone cannot establish that no flip intervenes between061C0650,064C2BF0 and phase+90/0036E3F0.

Remaining exact edge **B1**: identify the configured fill/snapshot interval and show which of the seven flips can/cannot occur across those independent bank samples, with the selected registered picker and real workIndex. B1 is not event1 teardown/event20 reconstruction or camera predecessor analysis (R2/t_0385bcc4), nor provider wait-holder analysis (t_8977cc6f). `picker_slot_publication_structural_join_closed=true` is deliberately separate from `picker_list_slot_bank_join_closed=false`.

## 5. Handoff and gates

M1 and B1 are separately scoped follow-ons linked into t_44a1cac6; their concrete task IDs and exact checkpoint commit are in the board handoff. This checkpoint does not wait on lifecycle/provider siblings or edit their files. Its acceptance is the explicitly permitted strictly narrower exact-graph/routed-work alternative, **not whole-world closure**.

False gates: `all_selected_receivers_closed`, `completed_ingress_reentrancy_closed`, `visibility_producer_set_closed`, `selected_mask_pass_nonnull_active_invariant_closed`, `picker_list_slot_bank_join_closed`, `picker_camera_epoch_closed`, `phase_lifecycle_quiescence_closed`, `deadlock_safe_capture_schedule_closed`, `whole_world_source_lifetime_closed`, `production_borrow_issuer_exists`. No production constructor, guessed live-type whitelist, runtime guard, native source lease or installed replacement is authorized.

## Reproduction

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-visibility-membership/reproduce.py
```

CPU-only extraction validates the original SHA, parses true FDE starts/ends, decodes complete selected original FDEs, preserves bytes/hash/full control transfers and selected instruction spans, raw RELA records, targeted descriptor/context/bank references and source-export fingerprints. Missing pseudo-C uses original bytes, not fabricated text. ELF facts are raw-byte hashes; document/extractor seals are **canonical Git blobs**, including CRLF clean conversion. evidence.json's emitted counts are authoritative; no standalone test, build, boot, race-freedom or runtime witness is claimed.
