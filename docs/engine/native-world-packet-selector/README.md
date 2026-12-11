# Original world packet category and source publication contract

## Authority and result

Read-only prerequisite `t_fd81588e` into `t_74fda396`. Exact base **27f4553c48efb88a016e628b2f5c6a00c44f68a7**, parent research **ad41f54bd6963b2787b418fe6395796be947c1e5**, runtime **7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542**. No legacy `ed3e0a2b` or incomplete sibling implementation ancestry was imported. Original ELF SHA-256 **8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a**.

**The missing producer is recovered.** `06375450@06376341` and `0637B150@0637B939` write ordinary 128-byte draw-row `+60`. Their input is the actual source record's 16-byte row, not skeletal lookup `062F4480`. Its completed producer `05C6A210@05C6C42E` admits packed category codes **0..4**. Code4 alone remaps through original eight-byte table `09E1F2D0={1,2,3,0,0,0,0,0}`. Completed constructor-backed rows therefore carry **0..3**. No consumer clamp is needed or authorized. This is a bounded source-producer proof, not a universal invariant for corrupt/foreign/intermediate publications.

**Correction to the parent checkpoint:** original `0653C670 -> 00933580 -> 00936560`, with stride4, does **not** copy CPU packet payload bytes. It encodes the borrowed address in a descriptor. `00147360` performs the equivalent operation inline. A native owned-byte copy/upload receipt is required; original binder return is **not** such a receipt. The source contract and exact last header reads below close the static question without inventing copy completion.

`category_producer_domain_closed=true`, `source_order_contract_closed=true`; **production_gate=false**. Native capture/synchronization is specified, not implemented. Selected shader reads and the parent's scheduling/seal remain independently gated. No observed execution, race, universal stock exclusion, build, test, boot, GPU/window, runtime/installer/main/shared-cache or canonical IDA modification is claimed. Queued names are aliases only.

Addresses and field offsets are hexadecimal; explicit byte lengths/counts are decimal. Evidence retains complete FDE-entry linear decodes, not just fingerprint windows. These spans are evidence, not authorized installer windows.

## 1. Identity chain, not inferred class/stride

* `01180F50@011812D6` calls `01493920`; `011812E4/EF` installs vptr **A34D1F0**. Original relocation `A34D200` (`+10`) is update **06371200**, and `A34D220` (`+30`) is draw **003E85D0**. `A34D3A0` (`+1B0`) is **06374D10**, the real source-publication entry.
* `01180F50@01181AF3` calls the same base constructor, then `01181B00/0C` installs **A34D3D0**. Its original `+10=014BF6F0`, `+30=018E9340`. Do not reuse the next table's slots. The composite refresh writer **0637B150** has actual direct callers `05C3ED70@05C3EF65` and `@05C3F36C`; it is not an invented missing vtable slot.
* The base constructs source draw header **outer+2F0** and frame draw header **outer+5B0** with `01493B30`. Both hold capacity at `+8`, count at `+C`, owned row pointer at `+10`; their pointers are therefore **outer+300** and **outer+5C0**.
* The actual current source record **S=[outer+150]** has its packed 16-byte array at `[S+10]`; the admitted logical row traversal uses signed-positive **S+1C**. `S+10` is not `[outer+300]`, and the 16-byte source is not the 128-byte product. `S+1C` also counts its companion 272-byte row product; do not substitute the source header `+C` without the completed-builder receipt.
* `06375450` receives a 32-byte callable payload `{outer:q, entity:q, definition:q, flag:u8, padding}`. At invocation it resolves **current `[outer+150]` again**. Payload `+10` is the definition, **not a retained S**. Capturing an earlier S pointer when the callable is published would change that identity relation.

Full original bytes and the five constructor/vtable relocation cells are in `evidence.json`. The source's existing `05C71CA0 -> 05C6A210` bit0 producer/attachment teardown is reused from `native-world-source-splits`, not re-censused as a callback/lifecycle project.

## 2. Source classifier: every admitted category arm

Within `05C6A210`, builder scratch contains the exact signed dword hash **h at `[builder_stackbase+620+4*i]`**, read at `05C6C3A1`. The recipe owns that computed input; no new semantic name/catalogue is inferred. The source row has already been appended by then: count store `05C6C2E5` precedes intermediate field stores beginning `05C6C2F8`.

At `05C6C3A8..05C6C42E`, the complete decision is:

| Original h (u32 bits) | Original branch | Packed code at bits19..21 |
|---|---|---:|
| `9681DED9` | negative, second equality hit | 0 |
| `84533F51` | negative, first equality hit | 1 |
| `7B953E23` | nonnegative, nonzero equality hit | 2 |
| `C1103DBF` | negative, neither earlier hit; final equality | 3 |
| `00000000` | nonnegative zero branch | 4 |
| Every other signed dword | final inequality | 4 |

The final fallback computes `((h != C1103DBF) << 19) + 180000`. The selected field is written as **`(old_word & FFC7FFFF) | selected_bits` at 05C6C42E**. Thus arbitrary hash values cannot generate codes5..7. The earlier `255000` default and intermediate flag writes do not authorize a reader to sample a half-built row. Following source-row stores at `05C6C50F` and `05C6C53B` change low flags only; `05C6D5DB` changes bit5 only. These preserve the final category. Full FDE bytes retain the remaining source/metadata operations rather than claiming the classifier replaces the entire mixed builder.

The class/subcategory extraction used for remap is the separate **bits12..14** field. Its full three-bit domain is accepted; no assumption that this class is 0..2 is necessary because all eight table entries are retained.

The paired source-array append is also closed intraprocedurally: starting at the 272-byte row count increment **05C6B1FB**, the original CFG reaches the 16-byte row append **05C6C2E5** or the original **INT41 at05C6CB6B**, with no other return/indirect frontier before that append. The collector resolves all ten relative entries of jump table **09D2C644** used by05C6B439. This treats ordinary calls as returning and does not prove termination or concurrent reader safety. Later byte80 fills at05C6EF0B/16 are the separate 144-byte hash-table cleanup rooted in builder scratch `[stackbase+188]` (05C6EE86), not a new S+10 row-category store.

**Earliest admission:** before the outer source lookup and `05C71CA0` mutation, not at `05C6C42E`, not after the row-count store, and not only at a reserve-pool lock. This includes in-place source refresh and replacement/dependency-drop paths. Native capture must distinguish a completed source product from an in-progress prefix.

## 3. Row reset and the two real category stores

Both writers reset **outer+2F0** through **02A61D80**, using the actual current `S+1C`:

* ped callable: setup `06375B7F..06375B99`;
* composite refresh: setup `0637B46E..0637B480`.

`02A61D80` first writes header count0 at `02A61D9A`, may allocate `128*n`, releases the prior row allocation on growth, then initializes rows. **02A61E71 writes row+60=0.** It also initializes default resource pointer fields and flags; these are not owned resource leases merely because their bytes were copied. Count `n` publishes at **02A61EA9**, after initialization. For `n=0` there is no row access.

Preserve original failure behavior: allocation does not have a clean null-return transaction; the loop's null-address check can skip the first zero address and continue. Do not claim a successful initialized product after allocation failure. Source failure/diagnostic paths are not normal native outputs.

After material/resource/numeric helpers, the actual category loops are:

```text
S = [outer+150]                       # fresh current source at this point
if S == null or signextend32(S[1C]) <= 0: no category override
for each i in the admitted initial signed-positive count:
    reread S[1C]
    if u32(i) < u32(current_count):
        w = u32[[S+10] + 16*i + A]
        c = (w >> 19) & 7
        if c == 4: c = remap[(w >> 12) & 7]
    else:
        c = remap[5]                  # original explicit arm, zero
    u8[[outer+300] + 128*i + 60] = c
```

* **06375450:** `0637631E` reads packed word, `0637632C` compares4, `06376331/36` extracts/remaps class, **06376341 writes category**. Cold current-count fallback `06376386` selects table index5.
* **0637B150:** `0637B913` reads packed word, `0637B923` compares4, `0637B929/2E` extracts/remaps, **0637B939 writes category**. Cold fallback `0637B97C` selects index5.

These arms have no unresolved indirect target. `06375440` is a five-byte direct tail alias to `06375450`, not a separate speculative builder. The preceding helpers (`0636D2A0`, `063763D0`, `06377AC0`) update other row material/resource/numeric fields; the category stores above occur **after** them. `06377AC0` later refreshes only row+50/+62/+61 in its row-output tail, not +60.

The category loops also write **row+61 bit1 = (source class==2)** at06376373 /0637B96C, clearing it on the stale-index arm. Preserve that companion output; it is not part of category+60.

**Count/identity coherence is a required admission condition, not an original runtime check:** reset samples S+1C at06375B92 /0637B479; the later category loop freshly loads current S and its count at063762D9/E9 /0637B8CE/DE, then rereads count inside the loop. The original does not check that this later bound fits the earlier allocation. Summary loops separately use **outer+5A8**, set by reset at02A61D8B, not source header count outer+2FC. Native capture must obtain these under the same cooperative writer/capture interval (including child admission); merely comparing shape/count twice would not synchronize foreign writers. No new guard in front of stock CPU work is proposed.

The ped special source gate **`S+3A1==1`** bypasses this reset/category-building branch (it clears the companion work rather than synthesizing categories). It does not create a new unbounded category value. Source-null/nonpositive-count arms do not prove an unrelated old allocation is newly initialized. The receiver's prior complete row publication remains distinct from a new no-work receipt.

For valid completed products: source codes0..3 pass unchanged, source code4 maps all eight classes into0..3, and the explicit invalidated-current-count arm yields0. Initial reset yields0. **This proves the finite category domain without changing unchecked consumer semantics.** If presented with a foreign packed code5..7, the original writer passes it unchanged; native admission must report the missing producer proof, never silently clamp it. This report does not authorize reading arbitrary memory beyond four packet headers.

## 4. Writer children and publication are different events

`06374D10` mutates/replaces current S before constructing the category-building callable. Its new builder tail has three original arms, in precedence order:

1. `outer+AC0 bit8`: embedded 32-byte payload at **outer+9D0**; invoke **outer+A20=06375440**, copy **outer+A28=0047CBA0**, drop **outer+A30=000012D0**. Previous nonnull drop is invoked before overwrite. Copy is exactly a 32-byte copy; drop is RET. Neither retains outer/entity/definition or acknowledges a completed build.
2. Else bit9: queue **0071BC30** at **063753EE**, with the same invoke/copy/drop triple and stack payload. Queue publication is not row initialization or last use.
3. Else: inline **06375450** at **06375328**.

The earlier distinct callable `063745E0` at outer+A88/A90/A98 is preserved as the earlier operation, not confused with this category builder. The parent already owns scheduler invocation/count/dependency retirement; do not repeat or replace that census.

Required child receipt: actual publisher/payload/queue-or-embedded identity, inherited source transaction, `Invoked` versus `OverwrittenWithoutInvoke`/`DroppedWithoutInvoke`, actual builder result, and acknowledgement only after actual CPU invocation/retirement. A normal `06375450` tail still calls **00C7BC80**; category-store rejoin is not the end of its full raw-pointer use. The original source publisher's return is not acknowledgement for an asynchronous child. Do not transfer a thread-affine lock across these arms or wait while holding admission for a child whose kick needs the same caller to continue.

## 5. Frame-copy and packet order

`014BEC20(dst=outer+5B0,src=outer+2F0)` resets destination count, grows if necessary, copies **128*n bytes at014BEC62**, then publishes destination count at **014BEC67**. Category+60 is included unchanged. The source==destination arm skips this row copy. Growth frees old destination rows before allocation; null new allocation reaches **INT41 at014BF326**, not a fabricated empty success. The following metadata copy is not retention of every embedded pointer.

The two update owners do **not** have identical ordering:

| Update | Original order |
|---|---|
| **06371200** | packet copy `014A8070@063720CB` → reserve-return enqueue `0653C490@063720DA` → source category read **063720F8**, read packet header cfg low byte at06372100, write source row+63 at06372105 → frame-row copy **014BEC20@06372133** |
| **014BF6F0** | frame-row copy **014BEC20@014BFC4E** → later packet copy `014A8070@014BFCA2` → source category read **014BFCE5**, cfg read014BFCED, write source row+63 at014BFCF2; **no second frame-row copy** |

Consequently the newly written summary+63 in the composite source rows must not be silently moved into its already-copied destination. Category+60 itself was already copied correctly. Both early summary loops select `outer+880+16*category+C` **without a clamp**.

**Missing-extension/no-packet arms are real:** the four headers are cleared before the extension test. In06371200,063720B5→06372115→063736DE skips packet copy and reserve return; the vectorized byte-write loop (first store06373798) sets source row+63=0 for outer+5A8 rows and jumps **06373F07→06372125**, rejoining the frame copy. In014BF6F0,014BFC93→014BFD02→014C0013 zeroes those source summaries and rejoins **014C0838→014BFD11**, after its already completed frame copy. An individual zero group count inside014A8070 similarly leaves that group's headerzero; it is not a successful nonempty copy. These empty arms select the independent default at the later binder.

**Frame memcpy is not the last original source-row use.**06371200 subsequently calls014C1510 at0637218C and executes additional draw-preparation loops. It reloads `[outer+300]` at**0637279D** and reads row dword+74 at**063727A4**, conditionally dword+78 at**063727AF**, and byte+61 at**063727F0**. That is the late source-row read set for this direct source-row root; the inner/outer loops can revisit it until their original exits06372747 /0637325B and rejoin063721AA. A branch omitting the conditional reads ends this local raw-row use at+74, not+61. Preserve the enclosing operation's admission through these consumers and through its actual return; do not free raw source rows after014BEC62. The frame-copy receipt ends only that particular copy borrow. Owned native capture can end its own foreign-byte borrow at its real final copy/read, but that does not alter the original update's remaining CPU lifetime.

Reuse the prior whole-group packet proof: independent reserve pool **C02F008**, not type18 **C02EF88**; four initialized packet byte counts **384/384/576/192**, cfg **64/64/96/32**. This report neither repeats the reserve-retire/callback census nor weakens that footprint proof. After actual `014A8070` completion, reserve slot source bytes are no longer needed for **that packet copy**. Other source products retain their own consumers/lifetimes. Reserve-return append, CPU drain/bank age and GPU completion are different events.

## 6. Actual binder: header reads, not a CPU payload copy

### Ordinary row consumer

`00147360@001479B7` reads the category from the copied row `[outer+5C0]+rowoffset+60`. It computes `16*category` without a bounds check and reads packet pointer at **001479BF**, then count at **001479D8**. Under the original optional diagnostic guard, **001479F2 reloads count**. Only nonnull pointer AND nonzero count take explicit binding; otherwise independent **C02F010** supplies the default.

Explicit binding writes count at **00147A36**, pointer low32 at **00147A40**, and pointer upper16 plus stride4 at **00147A51**. This sequence does not read/copy the packet's payload bytes. It records an address for subsequent GPU work. Last packet-selector category read is001479B7; last header scalar read on this local route is001479D8 or001479F2, not a claimed memcpy completion. Other row consumers later in the function still need row ownership; a category-specific last read is not permission to free the entire outer.

### Shared packet binder

`0653C670` reads pointer **0653C677** and count **0653C67F**; the optional diagnostic path reloads count at **0653C70E**. Explicit route tails at0653C73C to **00933580(ctx,semantic,packet_ptr,4*count,4)**. With nonzero semantic, it calls **00936560** with `r9=0`. There, nonzero stride4 takes **009365B3..00936621**, divides bytecount by stride, and encodes the original pointer at **009365D6/D9/E3**. No memory read through that pointer or payload copy occurs in this arm. The wrapper's later slot bookkeeping is not copy completion either.

The `+750/+908` constructor-matched variants and zeroed-stack default caller are the already recovered distinct producers. They use this same **header-only** binder; this report does not redo their callback census. They are not aliases of outer+880 and cannot inherit an ordinary row-publication identity just because the header shape matches.

### Source versus native lifetime

Original CPU use of the packet **header** ends at those actual scalar reads (or guarded reloads) for each invocation. Original descriptor publication still references the packet **bytes**; GPU use is not a CPU memcpy. No static claim here proves a foreign frame arena may be overwritten at binder return.

The native solution is to perform a real owned-byte copy at capture while the original producer and arena are admitted, and require a copy-complete receipt. Thereafter the native binder consumes only the immutable owned packet/row product and native leases. Raw source ownership ends after the final actual copy/read, **not** when a native GPU fence signals. Native GPU completion separately retires uploaded contents referenced by recordings/submissions.

Original final row teardown is concrete: **011AC388 count0**, destination free **011AC39E**, pointer null; **011AC3BF source count0**, source free **011AC3D2**, pointer null. These frees do not wait for CPU borrowers. Admission must already exclude them; they are not the mechanism for acquiring a borrow retroactively.

## 7. Exact native-owner handoff (required operations, not installed APIs)

Reuse existing root/view/range/upload and world-source domain services. Do not create another catalogue, TLS/context mirror, whole-mixed-body trampoline or address-derived generation. The following names describe required receipts, not exported guest functions:

```text
writer_enter(op, ActualOuterPublication, ActualSourceOrDefinitionPublication)
    -> inherited-or-exclusive WriterTxn

publish_category_source(txn, ActualS, actual_definition, row_i,
                        actual_hash_bits, final_packed_word)
    -> CompletedSourceRowReceipt        # issued only after full producer work

begin_rows(txn, ActualOuter, actual_current_S, n, original_reset_operation)
    -> RowsBuilding | OriginalFailure
publish_rows(txn, reset_receipt, exact_initialized_128_byte_rows,
             original_category_store_sites, coherent_native_resource_leases)
    -> OwnedRows                         # rowbytes are owned, pointers aren't leases

child_attach(txn, ActualCallablePayloadIdentity, Embedded|Queued|Inline)
    -> ChildTicket
child_invoke_or_drop(ticket, ActualCurrentSAtInvoke) -> BuildResult | NoBuild
child_ack(ticket, ActualInvokeAndCpuRetirementReceipt)

copy_packets(txn, ActualExtensionPublication, ActualFrameArenaPublication,
             exact_original_headers, initialized_spans)
    -> OwnedPacketBytes[4] + ActualCopyCompleteReceipt
copy_frame_rows(txn, ActualSourceRows, ActualDestinationPublication,
                original_owner_order)
    -> OwnedFrameRows + ActualCopyCompleteReceipt

select_packet(OwnedFrameRows,row_i,OwnedPacketBytes[4],ActualDefaultPublication)
    -> ExplicitPacket | IndependentDefault | UnprovedSource
record_packet(selection, ActualUploadRangeReceipt, ActualPassReadiness,
              ActualSelectedAccess) -> RecordingLease
submit(recording, ActualNativeSubmissionCompletion) -> SubmittedUse
unpublish_rows(txn, ActualOuterPublication) -> CpuSourceRetireReceipt
```

**Input identity:** actual source producer/callable invocation and current S, actual row index and raw category byte, exact row/header/cfg/count bytes, reserve extension/pool/slot publications while copying, actual frame arena publication, actual independent-default publication, and coherent native backing/view/range/content identities from their real owners. A class/vptr or numeric address alone is not a publication token.

**Output identity:** owned immutable bytes plus real upload/copy receipts and native resource leases. Source16, source128, frame128, four frame packet bytes, default resource, and recorded native range are distinct products. Successful frame memcpy does not itself retain embedded resources. Do not defer raw S/entity/material/row pointers after the source-admission interval.

**Abort identity/order:**

* Before first irreversible CPU mutation, native preparation may discard its own uncommitted products. After source-count/reset/dependency/ID writes, report the exact partial operation and failure site; do not roll back original CPU free lists or pretend an old row publication survived a free unchanged.
* A dropped/overwritten category callable yields **NoBuild**, not completed rows. A completed source mutation with pending row child is not a sealed frame product. Parent scheduling must join that actual child before admitting dependent capture, without self-deadlock.
* Packet0 success followed by a later packet failure preserves the earlier copy receipt. Frame destination allocation failure retains its original INT41 identity. Native refusal must not resume a half-executed stock descriptor path.
* After a successful native recording, later failure invalidates/restores only that operation's touched uncommitted binding state. Previously recorded contents leases stay alive. Never rewind uploads still referenced by earlier draws.
* CPU last raw read/copy acknowledgement is separate from row unpublication/free and from actual native GPU completion. Neither queue age nor callback return fabricates completion.

This completes the **static selector/source-order contract**, not the cooperative implementation or the parent's global scheduling proof. No new prerequisite is invented: the existing parent owns that seal/child-admission join, and the selected-shader sibling owns access footprints. Those machine gates stay false here.

## 8. Reproduction and truthful gate

```bash
cd "$HERMES_KANBAN_WORKSPACE"
unset PYTHONPATH PYTHONHOME
py -3.12 -B docs/engine/native-world-packet-selector/reproduce.py --write
py -3.12 -B docs/engine/native-world-packet-selector/reproduce.py
```

The collector verifies the raw whole ELF SHA, pinned canonical helper, actual FDE starts/ends, complete linear decoding, instruction-aligned spans, constructor/vtable relocation cells, actual remap bytes, opcode stores and the finite category model. `--write` emits only `evidence.json`, `contracts.tsv`, `names.tsv` here; default mode compares them. It is GPU-free static extraction/verification, not a test suite or runtime witness. Category branch interpretation is an analyst-derived recipe checked against retained complete original instructions, not a claim that the collector executed the title or formally proved every writer in the binary.

An independent Reviewer-Claude original-ELF pass confirmed the classifier, actual stores/table, reset/failure path, constructor/vtable identity and descriptor-no-copy correction. Its corrections are joined: late source-row reads after frame memcpy, empty-packet arms, reset-versus-loop count coherence, row+61 companion output, and ped-specific queued aliases. This is bounded static review, not production scheduling/access approval.

Text fingerprints use LF canonical bytes. Raw ELF and supplementary pseudo-C fingerprints are separate. Shared pseudo-C can be renamed/re-exported concurrently; its captured hashes record the version read, while reproducibility authority remains original ELF bytes. Default verification preserves the recorded export fingerprints rather than silently replacing them with a later dump. The extractor itself is fingerprinted; names are queued for the single canonical writer, not applied by this card.
