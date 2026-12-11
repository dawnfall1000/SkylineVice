# Picker configured work item and fill/snapshot bank frontier

## Result and source identity

**Strictly narrower exact configured-edge checkpoint, not a complete bank-interval certificate.** The picker has a concrete enumerate → fill → postprocess dependency chain in the scheduler configured by `042FD320`, whose owner is published at `D81E1F0`. Its fill wrapper is `061C2490`, key `21760A05`; it is not every workIndex or the raw23/type35 filler. Snapshot remains in the separate `C354748` phase-processing graph. The exact unresolved edge is this first graph's selected work/group completion into the second graph's `3D3FA992` processing invocation, together with exclusion of intervening bank flips. `picker_fill_to_snapshot_bank_interval_closed`, `picker_list_slot_bank_join_closed` and every production gate remain **false**.

Private worktree merged exact `01a11606c1bb402a50b86535ca4a7aa935dbae15`. Original image `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses, offsets, keys and strides below are hexadecimal. This is static original-1.0 evidence, not a 1.002 mapping or runtime witness. No runtime, installer, main tree, canonical IDA, tests, builds, boots, GPU or window changes. Only this directory's five files are authored; aliases are queued, not applied.

## 1. Correct physical slot and actual picker workIndex

The prior source-pinned structural relation is retained: constructor `03FB99C2` calls `03FBA350(7,this)`, then `03FB99D5` stores the returned physical slot **s** into phase+C. Registration publishes the same phase at slot s in both banks (`03FBA39E/3C7`), but initializes their headers separately. For completed, unmutated registration and the correct selected picker, the phase slot in the work table equals phase+C. This is not a lifetime or stability proof.

`061C0650` initializes the type-to-workIndex cells to -1, samples the bank at `061C06EC` (and can reload it after the raw15 allocation arm), and enumerates physical slots. Nonnull phase with byte+752==1 publishes physical EBX into `C906408+1D0+4*workIndex` at `061C072D`, and the corresponding `1<<s` selection mask into `C906408+8+8*workIndex` at `061C0749`. The original raw2D table arm is `061C0866`, which writes that workIndex to **C906748**. This joins a real selector cell, not a guessed wrapper ordinal.

`061C2490` loads EDI from C906748 at `061C2494`, calls shared dispatcher `064C2BF0` at `061C249A`, and returns AL=1. Its separately installed eligibility callable `061C24B0` returns `u32[C906748] != FFFFFFFF`; it is not a completion callback. If multiple eligible raw2D phases were enumerated, this single type cell would contain the last such workIndex: the receipt does **not** invent uniqueness or turn the wrapper into a loop over every picker. Registration, final vptr and correct-workitem assumptions remain explicit.

### Important correction: the bank is sampled before the slot lookup

The task's `064C2C30` is **LEA**, not a bank load. Original order:

```text
064C2BFD  RSI = sign_extend(u32[E6B6FE8])       // actual independent sample b_fill
064C2C22  EDX = u32[C906408+1D0+4*workIndex]
064C2C30  RDI = D4B61A8 + 548*b_fill + 208 + 18*s
064C2C38  phase = qword[RDI+10]
064C2CF6  RSI = qword[C906408+8+8*workIndex]
064C2CFB  call 064CF3D0                        // raw2D, table09D2FB88
```

The header pointer read by the filler is slot+8, hence `H(b,s)=qword[D4B61A8+210+548*b+18*s]`. Snapshot `0036E4DF` independently samples b_snapshot, `0036E4E6` reads phase+C, and `0036E4F8` acquires H. Equality of s does not prove equality of b or H. If exactly one flip intervenes while slots are unmutated, the header **cells differ by 548**; their allocated pointer values are not proved equal. An even number of flips restores the index but does not restore content/lifetime. Neither mismatch nor equality was observed at runtime.

## 2. New exact configured chain: enumerate → picker fill → picker postprocess

`042FC0D0` allocates/constructs an owner, publishes the same saved RBX to **D81E1F0 at042FC0EB**, and tails `042FD320`. That builder installs its incoming owner in `fs:[0]-1088` at `042FD34E`; the selected registration reloads that TLS owner at `04324DFA`. This identifies the configured graph, not a claim that arbitrary TLS mutation or all lifecycle routes are excluded.

The selected dependency vector is `payload(row)+F00`, with u16 count/capacity +F08/+F0A; payload is selected through row+80/+88 and owner+20. Direction is **stored predecessor → dependent**, not registration order. The collector retains full original FDEs and whole-instruction slices through both optional vector-growth branches.

| Node | Registration and retained identity | Exact dependency evidence |
|---|---|---|
| Enumerator `061C0650`, key0835A7AF | callback04319EA5, call0283DB90@04319EEF; returned row saved `[rbp-740]` at04319EFE | This spill is not overwritten before selected reload043253C3. |
| Picker fill `061C2490`, key21760A05 | callback04324DC2, key04324DD0, call04324E09; row R13=RAX@04324E0E | Witness061C24B0 installed at043252DC/2FD; row+73=1@04325304; returned row saved `[rbp-728]`@04325309. Last-row selection04325310..319 refers to this fill row, before any next registration. Its payload is selected at04325329..33D; **043253C3 loads enumerator spill;043253E6 appends it to fill's vector**. |
| Picker postprocess `061C24C0`, keyA6F16FE4 | callback043253FC, key0432540A, call04325443; row R15=RAX@04325448 | Same eligibility061C24B0 installed04325955/976. Last-row selection04325983..98C refers to this postprocess row; payload0432599C..9B0. **04325A36 loads saved fill row;04325A59 appends it to postprocess's vector**. Fill spill is unmodified between04325309 and04325A36. |

Do **not** assign append04324DAC to the picker fill: it precedes the fill registration and belongs to the preceding row. Do not assign append043253E6 to postprocess: it precedes that registration and attaches enumerator to fill. The original source includes those neighboring instructions to prevent this off-by-one graph interpretation.

Postprocess `061C24C0` independently loads C906748, samples E6B6FE8 at061C24CA, resolves the physical slot again, and calls `004B6BA0(slot)` at061C24FC. That callee partitions/sorts/modifies row contents; it is **not** a bank-free completion marker. Thus there are at least **three** relevant independent samples (fill, postprocess, snapshot), plus enumeration. A configured predecessor establishes conditional callback order when admitted; it does not freeze the bank or prove the header allocated storage persists.

The configured row pointer, owner and eligibility callable must be preserved through actual scheduler activation/retirement. Guest scheduler current-row TLS is distinct from render FIFO record TLS: existing scheduler `000E7FE0`/`00796190` uses the real row/bookkeeping, while the later render record uses fs:-418. Neither numerical key, type45, row+73, nor AL=1 is an issued source borrow. Full child-retirement semantics are not newly certified here.

## 3. Snapshot-side and kick-side facts, with the missing cross-owner edge left open

The existing phase-processing row is key3D3FA992/callback0627ABD0 in **C354748**, not D81E1F0. `0627ABDB` calls0645C4D0 with phase listC167780. That body samples the list count, fetches each actual phase, performs its optional +760 side reset, and invokes phase+90 at **0645C6DC unconditionally for that visited phase**. The subsequent +753/+751/+68 tests gate extra compute work, not the preceding +90 snapshot. Original RELA **A1BAE90→0036E3F0** resolves picker snapshot. This does not establish that the independently enumerated raw2D phase is the same live list entry throughout the interval.

Existing configured `0627ABD0 → 0627DFA0` is source-pinned in the inherited scheduler report. Original selected appends042EE041/065 are retained here, but this receipt does not rewalk the whole builder. `0627DFA0` later gates phase+70 by byte+753==1, byte+751==0 and successful +68 before `0627E283`; picker+A70 cellA1BAE70 resolves019168A0. The snapshot therefore precedes its admitted render enqueue on this configured processing→publication route, **not** after a render-worker completion.

The ordinary `064FE420` path pumps **C354748 at064FE5AC**, waits its counted +48/+50 work at064FE615..63D when owed, runs scheduler +48 (fast target00792ED0@064FE66A, alternate064FE82E), then independently joins BF04558/BF04560 at064FE67E..6A0. Only after these does it publish the tail record, signal the render batch at **064FE7CD** and flip update bank at **064FE7E5**. This is a useful conditional bound: **the joined A snapshot precedes this ordinary flip**, given the actual successful covered A invocation and waits. It does not show when D81E1F0's selected fill or postprocess retired relative to that snapshot or exclude reentrant/other kick routes. Do not make the pre-kick record wait on its own future kick.

All original direct update-bank writers are retained from the inherited237-reference census and independently byte/instruction checked:

| Writer | Original condition/order | What is not proved |
|---|---|---|
|08BCFDFD, FDE08BCFDC0|Initialization store|No concurrent reinitialization exclusion from this normal-interval receipt|
|064FE7E5, FDE064FE420|After the two joins and ordinary render kick|No C→A selected epoch join; alternate/reentrant routes not excluded|
|08BD3B19, FDE08BD3A50|Queue state !=3 arm; terminator/signal08BD3B05 precedes flip|No dominance/exclusion against the C fill→A snapshot interval|
|08BD4191, FDE08BD4040|Entry queue/provider gate, `(arg_low !=0 || E6B705A==0)`, queue state !=3 for first kick|No universal exclusion of this branch or reentry during that interval|
|08BD438F/4583/476A/495C, FDE08BD4040|Later drain/poll state-machine kick arms, each retained as complete original FDE|Not counted as harmless simply because they are in a drain; branch-specific cross-owner interval exclusion remains open|

Each non-init writer computes **1-oldBank**, not an atomic toggle or mutex operation. Bank values are ordinary loads/stores; no bank mutex, frozen sample, equality guard, implicit memory-order certificate or native lease is inferred.

The six real bank-address LEAs0197D716,01981422,019815AF,01981611,0198173D,0198179F select update versus render bank using TLS-F0 bits6 and feed a **load through the selected address**, then camera indexing. The first pair's selected RCX also remains live across a diagnostic CALL0 in its marker-gated branch. These are read-address uses, not demonstrated normal bank mutations; retaining them is not an exhaustive indirect-writer exclusion. The inherited exact RIP census cannot exclude arbitrary derived aliases. No new whole executable/ingress/descriptor census was performed.

## 4. Autonomous remaining edge and non-overlap with siblings

Remaining **B1-C** is now precisely:

```text
D81E1F0 graph:
 0835A7AF /061C0650 → 21760A05 /061C2490 → A6F16FE4 /061C24C0
 actual group release + selected row activation/child acknowledgement
    → C354748 3D3FA992 /0627ABD0 →0645C6DC picker+90
```

Recover the actual selected group gate and completion edge, not the registration order or the global graph owner alone. Then bracket those samples against the seven listed flip sites, including alternate kick/drain/reentrant branches. Correct-workitem identity must include the same completed registered phase, physical slot, actual selected workIndex and applicable graph activation; copied pointer/formula equality is insufficient. Parent/sibling source ownership is still required even if bank equality is established.

This continuation is autonomously routed into `t_44a1cac6` as an additional evidence prerequisite (exact task ID and commit in the board handoff). Only configured fill→snapshot interval is delegated there. Lifecycle/event1/event20/reset/camera predecessors stay R2/t_0385bcc4 and its descendants; actual entity/payload membership and active-mask invariant stay M1/t_a2c34572; allocator/provider wait-holder progress stays t_8977cc6f. Header backing last CPU use/retirement and production issuer remain parent scope. No duplicate lifecycle/camera census or runtime fix is requested.

## Reproduction and limits

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-bank-interval/reproduce.py
```

The collector was actually run against the exact original ELF. It parses true FDE starts/ends through the inherited pinned helper, fully decodes selected FDEs including cold tails, retains complete raw bytes/control transfers, preserves exact raw RELA records and signed relative selector cells, validates workIndex/registration/spill/append/dispatch assertions and rechecks every inherited bank-reference instruction without repeating its scan. Missing pseudo-C exports are explicit and use original bytes, never fabricated text. Counts in evidence.json are authoritative. Document/extractor seals are canonical Git blob bytes; ELF and source-export fingerprints are raw bytes. These spans are evidence, not replay/installer authorization. No observed race, observed header mismatch, source-domain implementation, independent review or production certificate is claimed.
