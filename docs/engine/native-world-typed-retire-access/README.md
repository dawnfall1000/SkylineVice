# Typed world pool returns, frame packets and access receipts

## Authority and status

Static prerequisite for `t_e2274ffd`, task `t_74fda396`. Exact research baseline **ad41f54bd6963b2787b418fe6395796be947c1e5**, runtime **7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542**. No legacy `ed3e0a2b` or later unfinished implementation ancestry was imported. Original ELF SHA-256 **8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a**.

**Checkpoint, not full access/lifetime closure.** The operation-specific type3 raw return is recovered without normalization; the four reserve packets have an exact initialized-footprint proof on their real whole-group producer path; the six resource semantics now join to explicitly pinned local candidate pass tables. Actual selected ISA data accesses, ordinary draw-row category source/domain, and production receipt wiring remain open. The alternative packet consumers are now joined through actual constructor/vtable identities. `production_gate=false` and `selected_shader_access_closed=false` are intentional. Descriptor presence is not shader liveness. No execution, race, universal stock exclusion, loaded-world material choice, or native GPU completion was observed.

All addresses/field offsets are hexadecimal; explicit lengths, counts and strides in prose/tables are decimal. `contracts.tsv` uses the parent's ten-column operation schema. `reproduce.py` owns its rows and `names.tsv`; `evidence.json` retains original complete FDE bytes/instructions and aligned branch spans. Names are queued aliases only; no canonical IDA write occurred. No runtime, installer, main-tree or shared-cache change, build, test, title/GPU/window execution occurred. Only GPU-free static extraction/verification was executed.

## 1. Three ID domains are not interchangeable

1. **Resource pool index:** identifies the 256-byte type3, 300-byte type10 or 1,280-byte type18 data slot. Their shader element strides are respectively 16, 100 and 1,280 bytes. Type6 is instead two current scratch byte ranges, not this fixed-slot family.
2. **Typed live ID:** `(u32[ext+14]<<8)|u8[ext+10]`, enqueued to `BF8FBB0`, identifies the extension's copied live-data row. Type3 getter `A1BD1A8+30=0655ADC0` returns `ext+1C`; this is copied through `00351970@00353C72`, independently of the resource slot retirement. The constructor's type word is 3. Do not treat this live ID as the type3 data pool index.
3. **Instance48 ID:** outer `+C0`, with the 48-byte table at `E639E18/BF8F640`. `003E85D0@003E86F9` actually reads it; `00924760` binds the instance table and registered typed resource bindings. This table is neither the deferred child object nor source S. Its packed typed live data and resource contents must be captured coherently, not by separately looking up each current address later.

The existing source-splits report already owns CPU rotate/retire order and the scheduled/postdrain callback census; this task did not repeat that census. In particular neither two-bank/three-bank age nor CPU queue drain is a GPU-completion receipt.

## 2. Type3 raw-delete: the unusual operation is real

### Producer and deleting reachability

`09ED2D08` relocates to constructor `0653C840`; it attaches through the existing `0117F2F0` factory. Successful construction writes vptr `A1BD1A8`, `ext+10=3`, `+14=FFFFFFFF`, `+1C=FFFFFFFF`, dirty `+24=0`, source `+28=0`. That actual vptr has nondeleting `+0=065425C0`, deleting `+8=06542640`, refresh `+20=065426C0`, getter `+30=0655ADC0`. These relocation cells are checked against the original ELF, not guessed by neighboring slots.

The actual extension-list destroy `011BCBE0@011BCDBA` invokes each nonnull extension's deleting `+8`. There is **no** test there that a type3 resource word must be zero or invalid. This proves an admitted destroying call chain, not that any particular nonzero value was observed at runtime.

Refresh only enters for dirty byte `+24==1`. With nonnull `+28`:

- Old non-sentinel `u32[+1C]` is queued **after logical shift-right four** at `065426F6`.
- It invalidates the old word, obtains a slot from `C032188`, computes `(slot_address-pool.base)/pool.stride`, stores its low32 value at `06542788`, unlocks, then shifts that **stored dword** left four at `06542790`.
- It fills the selected slot with sixteen `{source float3, zero dword}` rows (256 initialized bytes), then clears dirty at `0654294B`. Source float3 comes from source-record byte offsets `8+20*i..19+20*i`, `i=0..15`.
- Entry failure/no source/availability branches are not equivalent to a completed content publication. The empty-pool branch at `06542728` clears dirty after queuing the old shifted word without producing a new slot. In contrast, null source at `065426DC` skips the clear and leaves dirty set.

Both `065425C0` and `06542640` queue **the unshifted original dword**, only omitting exactly `FFFFFFFF`. Both paths also queue the independent typed live ID when `+14` is nonnegative. Only the deleting wrapper tails to CPU free with size `30`hex. The nondeleting path changes to its base vptr and does not free the shell. Neither scrubs `+1C` before the shell ceases to be owned.

### Exact native input, not a guessed repair

At `002A5920`, the selected queued dword is **sign-extended** at `002A59BA`, multiplied by actual pool stride, then returned by writing:

```text
r = signextend_i32(original_queue_word)
a = pool.base + pool.stride * r
[a]:q = pool.free_head
pool.free_head = a
pool.free_count += 1
queue_cell = FFFFFFFF                 # also when backing base is absent
```

No range, allocation-state or generation check occurs in that body. For an ordinary successful unwrapped allocation `j`, refresh publishes `word=u32(j<<4)`. A later refresh queues `word>>4`; deletion queues `word`. The latter asks for slot `16*j`, **not** `j`. With `j=0` the results coincide; that is not proof of a zero-only domain. `03DF1290` obtains the actual configured capacity through key `D8DFA872`, default 1, while `037C9230/037C93E0` create the full multi-slot linked pool. A default capacity of 1 is not proof every admitted configured title state has capacity 1. With wrapped/high-bit words retain the actual u32 shift/sign-extension behavior rather than the simple `16*j` description.

The accepted source interface must therefore carry:

```text
CpuPoolReturn {
  actual_pool_publication,
  origin: RefreshNormalized | DestroyRaw | DeleteRaw,
  original_extension_publication,      # ownership acquired before source reads
  sampled_extension_word: u32,
  exact_queue_word: u32,               # operation-specific transform only
  original_bank_and_append_identity
}
```

**Never translate `exact_queue_word` into a native destruction/generation token.** Native contents retire by the actual producer-issued backing/range publication used by the extension and its draw snapshot, independently from the legacy CPU pool free-list request. Keep the CPU raw operation visible in the recipe. A normalized native slot-return API silently changes original behavior and is not authorized by this report.

The original word's legal *CPU slot* condition is `0 <= signextend_i32(word) < actual_capacity`; original code does not establish/check it. This report does not assert it. Preserving an operation-specific raw CPU request is the task's alternative to inventing a bounds invariant. Any implementation that needs a bounded native memory operation must separately supply that real owner/domain proof, not mask, shift or clamp this word by intuition.

## 3. Initialized typed-resource products and conservative access

| Resource identity | Source operation / initialized result | Actual binding |
|---|---|---|
| `C032188` type3 | `065426C0`: sixteen 16-byte rows = 256 bytes | `64D513E0`, `00925250`, element16 |
| `BF71B98` type10 | `065358F0`: per dirty 504-byte CPU row, copy source `[0,100)`, `[160,260)`, `[320,420)` into contiguous `[0,300)`; publish `3*slot` | `1DA5EFE3`, `00925280`, element100 |
| `BF8F578` type6 scratch | `014435C0`: `2*n` source index bytes and `28*n` record bytes, separate successful range receipts | `CBF6A2BD` index2, `47FCC77D` record28, `009252F0` |
| `C02EF88` type18 | `0653C3A0`: source `ext+22C` copied for `500`hex bytes | `C77B9D70`, `00925400`; original `R8=C02EFA0=500`hex, omitted by pseudo-C's signature |
| **Different** `C02F008` type18 reserve | Whole 192-byte CPU slots zeroed before per-channel updates; then copied into frame-owned packet | packet `2737F80B`, stride4, **not** the type18 binding above |

Type6 is especially not a transactional two-output success. It first invalidates `+1C/+20`. Model/source gates can return before either reservation. Each XADD advances its original u32 cursor even when its strict capacity condition fails. Index succeeds only if `2*u32(old+n)<I`; records only if `28*u32(old+n)<W`. The index copy can succeed while the record copy fails. Preserve partial CPU outcomes and an already produced upload receipt; do not rewind a cursor or invalidate an earlier recorded range on later refusal. Rotation/init base formulas are already mapped by the parent and must not be homogenized.

None of these bindings proves every shader uses every advertised element. Conversely, an unused-looking semantic cannot be dropped without a selected access proof. In particular u16 type6 indices are not proved to target only the records allocated by the same extension. Until the shader index relation is recovered, retaining only that extension's record interval is insufficient; capture the actual selected bank/content publications conservatively. Entire pool capacity is not automatically initialized: fixed-slot free lists initialize only their linkage until successful products fill slots. Do not upload uninitialized CPU bytes just because a whole-pool descriptor is bound.

## 4. Four reserve packets: exact source-to-byte proof

### Whole-group allocation and newly recovered writer

`038D7790` creates the independent reserve pool (`stride=C0`hex), independent zero-default structured buffer (`240`hex bytes), copies `09AC2910` into four cfg dwords, and writes packed reserve counts `01030202` at `C02F028`.

| Group | IDs/count in extension | cfg dwords | Reserved 192-byte rows | Packet advertised dwords | Initialized bytes |
|---|---|---:|---:|---:|---:|
| 0 | `+1DC`, count`+1E8` | 64 | 2 | 96 | 384 |
| 1 | `+1EC`, count`+1F8` | 64 | 2 | 96 | 384 |
| 2 | `+1FC`, count`+208` | 96 | 3 | 144 | 576 |
| 3 | `+20C`, count`+218` | 32 | 1 | 48 | 192 |

The positive allocation arms in `03722C70`, `0460B6E0`, **and previously omitted `0460BE10`** choose the whole configured group count, test capacity, publish count before filling ID cells, pop each slot, zero all six 32-byte chunks of its 192-byte payload, then apply channel writes. Existing nonzero group counts reuse those already initialized slots. Failed capacity admission does not claim newly initialized rows. Protect before the count/flags and model-chain lookup, not just at the later pool lock.

`0460BE10` is an additional real writer: it resolves the type`12`hex extension through the same actual model chain, consumes 32-byte input rows, maps category byte through `09C7A2CC`, sets extension `+227`bit7, whole-group-reserves/zeros if absent, clamps/quantizes its two source values and selects slot `IDs[lane>>5]` and writes paired bytes at that row `+80+2*(lane&1F)` after checking `lane<cfg[group]`, then sets `+227`bit8. It must join the shared writer domain. Its pseudo-C export is absent; the complete original FDE is included. This is not permission to call its mixed chain under an assumed immutable model.

### Packet memory layout and exact initialized spans

`014A8070(ext, packets)` clears four 16-byte headers. For a nonzero group count `n`, header `{ptr:q, advertised_count:d, cfg:d}` contains `advertised_count=cfg+trunc(cfg/2)`; it allocates `4*advertised_count` bytes. Each reserve row contributes:

- original bytes `[0,128)` to packet offset `128*i`;
- original bytes `[128,192)` to packet offset `4*cfg+64*i`.

Null pool **backing base** produces zero bytes for those same destinations; the pool object itself is still dereferenced. This is not a copy of raw descriptor indices. Counts are checked as signed `>0` in the copy loops, but header allocation is entered on `count!=0`; do not reinterpret a negative/corrupt count as a valid empty producer.

For arbitrary partial `n`, initialized intervals would be `[0,128*n)` and `[4*cfg,4*cfg+64*n)`, potentially leaving a gap. **For the real successful whole-group producers above, `cfg=32*n`, so the intervals meet exactly and cover the full advertised allocation.** `reproduce.py` checks this mechanically for all four configured groups. Thus this path can upload the full packet as initialized bytes without reading an unused tail. Do not generalize this proof to foreign/corrupt counts or intervening configuration replacement.

`06371200` calls the copy at `063720CB` **before** `0653C490@063720DA` queues reserve IDs. That later operation preserves its existing policy gates and count resets, and the callback returns the separate reserve prefix. Native snapshots own the copied packet bytes, not a borrowed vector of reserve pointers. Once that copy is complete, reserve CPU slots can be returned according to source order; native GPU users then retain the frame upload's contents, not those recycled CPU reserve IDs.

### Actual sinks and two additional copy paths

- The copy-side summary at `06371200@063720F8..06372111` already reads category `+60` from rows at `[outer+300]`, selects header `outer+880+16*category+C` without a clamp and writes its low byte to row `+63`. Include that earlier dependent consumer when proving the category domain.
- `00147360@001479B7` reads a draw-row category byte `+60` from `[outer+5C0]+row_offset`, shifts it by four and selects `outer+880+16*category`. Nonnull pointer **and** nonzero advertised count bind `2737F80B` as stride4; otherwise it selects **independent** `C02F010`. This consumer does not itself clamp category to four. A four-group proof must include the actual producer of that draw-row byte, not manufacture a clamp.
- `0653C670` is another real sink. It accepts a packet pointer in RDI; nonnull packet bytes and count call the transient path `00933580` with `4*count` bytes, stride4; otherwise it binds `C02F010`. That same semantic's default rebind also occurs at `0092EC40@0092F18D`; last-binder state cannot be inferred solely from `00147360`.
- `0636D7E0` copies **group0** to a different object's `+750` frame packet (`0636E369..0636E491`).
- `063701A0` copies group0 to another object's `+908` packet (`06370652..0637077D`).

The latter copies use the same `[128*n,64*n]` split, original cfg and reserve backing, but are **not aliases of `outer+880`** merely because their packet shape matches. Their consumers are positive joins, not exclusions: constructor `01180F50@011823B3` installs `A34C8C0` with update `+10=0636D7E0` and draw `+30=06354370`; the latter requires `outer+784 bit1` and nonzero `+748`, then passes that exact `outer+750` at `063543ED` to `0653C670`. Constructor `01180F50@01182201` installs `A38C928` with update `+10=063701A0` and draw `+30=0636E880`; that draw requires `outer+92C bit1` and nonzero `+900`, then passes exact `outer+908` at `0636E9C8`. Thus both copied CPU products reach the same packet/default semantic binder. The other direct caller `0091CF40@0091D330` explicitly supplies a zeroed stack packet and selects the independent default. All four table cells, original constructor stores and draw gates are retained. The borrowed CPU packet must survive until this actual transient upload copies it; its native contents then require the same recording/completion lease as the ordinary packet.

## 5. Local selected pass joins: declared use, not ISA liveness

No online shader source/payload was acquired. The local archive `target/shader-cache/r380/shaders.rpf`, member offset `40000`hex, is source-pinned to member SHA-256 **e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9**. The extractor reads this member and the existing `r55_n1_pass_slots.py` parser, pins each selected stage carrier **and metadata independently**, and emits no shader payload bytes.

These are static **candidate** source materials, not an observed save/world selection:

| Effect/pass | Family0 stage | Family1 stage | Pass side indices |
|---|---|---|---|
| `ped_standard_muv`, 0 | ordinal1427 `MS_VS_PedTransformAlpha_8611190c_Wrapped` | ordinal1500 `PS_PedTextured_Eight_Alpha_8611190c_Wrapped` | 1,11,9,FF |
| `ped_standard_muv`, 24 | ordinal1532 `MS_VS_PedTransformD_e42d3fde_Wrapped` | ordinal1512 `PS_DeferredPedTexturedNC_e42d3fde_Wrapped` | 0,17,9,FF |
| `default_spec_inst`, 0 | ordinal103 `MS_VS_Transform_PositionOnly_b69f39ce_Wrapped` | none | 0,8,6,FF |

For `ped_standard_muv` pass24, user table0/side0 declares tableA type6-index at **qword14**, type10 at **48**, type3 at **54**, type18 at **118**, type6-record at **140**. User table1/side17 declares reserve-packet at **qword4**. At pass0 these are side1 qwords12/46/**no type3 in that side**/112/136 and side11 reserve qword6. Offsets are **qwords**, not dwords. The full selected table list, raw table SHA, stage carrier SHA, metadata SHA and pass row are in evidence.json.

This confirms the resources have real selected-pass descriptor declarations, including a common table that can carry them independently of per-pass declarations. It does **not** prove which stages load them, actual element indices, conditional predicates, physical byte reads or emitted lowerer descriptor requirements. The parser succeeded for every table of these three selected cases. An exploratory wider census hit invalid raw side-record headers; no completeness or absence claim from that wider census is retained. The shipped LLVM tool on this machine lists no AMDGPU target, so it was not used to invent an ISA decode.

The remaining finite proof is now specific: these source-pinned candidate stages → table pointer/user-data layout → descriptor qword → actual `s_buffer`/typed-buffer access → address arithmetic/predicate. Preserve stage and original binding identity; do not rename a VS claim as PS because a linker relocates set bindings. An absent loaded-world selection and an unproved static data access are different limitations.

## 6. Native engine-owner handoff (specified, not implemented)

Use the existing native buffer/range/upload services; do not create a second catalogue or renderer-context mirror. These are **required internal receipt types/operations**, not guest ABI or already installed APIs:

```text
writer_enter(OperationIdentity, ActualOuterOrExtensionPublication)
    -> inherited-or-exclusive WriterTxn

publish_typed_range(txn, ActualPoolPublication, ActualExtensionPublication,
                    operation, source_initialized_spans, element_stride)
    -> TypedContentPublication {
         existing_native_backing_lease,
         actual_owner_issued_content_identity,
         logical_elements, byte_range, initialized_spans,
         real_upload_receipt, readiness
       }

enqueue_cpu_pool_return(txn, CpuPoolReturn) -> CpuAppendReceipt
apply_cpu_pool_return(txn, ExactBankDrainIdentity, original_word)
    -> CpuReturnReceipt                       # never NativeCompletion

capture_instance_and_typed(txn, actual_outer_publication,
                           actual_instance48_publication, selected_access)
    -> OwnedInstanceSnapshot + coherent TypedContentLeases

capture_reserve_packets(txn, ActualExtensionPublication,
                       actual_frame_arena_publication, original_four_headers)
    -> [PacketReceipt; 4] {
         owned_initialized_bytes,
         original_cfg, advertised_count,
         source_reserve_publications, copy_complete_receipt,
         existing_native_upload_lease
       }

acquire_packet_binding(txn, ActualDrawRowPublication, original_category,
                       packet_receipts, actual_default_publication,
                       SelectedStageAccess)
    -> ExplicitPacket | IndependentDefault | UnprovedSource

record_with_access(binding, ActualPassReadiness, source_pinned_stage_access)
    -> RecordingLease -> SubmittedUse(actual_submission_completion)
```

Coherent capture means one source-admission interval protects packet header, category, cfg, IDs, backing and bytes through the last raw read. A pointer-vector copy retains none of them. A generation comes from its actual native owner publication, not `addr`, queue bank, frame counter, vptr or a synthetic guest epoch. For wholly copied reserve packets, source reserve leases can end after the copy; native frame bytes remain pinned until actual recorded/submitted use ends. For directly bound typed ranges, leases must pin **contents**, not merely the Vulkan allocation.

Writer admission precedes each source lookup/mutation and original bank/resource lock. Deleting/drain callbacks under an original lock inherit admission; never block reacquiring world from inside pool/bank lock. No GPU wait under CPU writer admission. Preserve CPU queue order and typed-before-instance retirement. The parent owns scheduling/seal and callback reentrancy proofs; this task does not assert they exist.

Abort identities are explicit:

- Before first irreversible CPU publication, failed native preparation can discard its own uncommitted packet/upload/binding receipt.
- After ID/header/count publication or a successful earlier copy, return a **partial CPU receipt** with the exact operation/append/copy identities; do not roll back original CPU free lists or the successful type6 half by generic transaction rewind.
- A recorded or submitted use retains every referenced content lease even if a later bind/draw fails. Restore only touched uncommitted native bindings; never recycle content still held by earlier recordings.
- Source release, a reserve-return append, bank age, callback return and final CPU shell free are not GPU completion. An incomplete child/drop is not a copy-complete acknowledgement.

## 7. Independent review

Reviewer-Claude checked original ELF identity, constructor/vtable relocation cells and stores, type3 raw/normalized paths, reserve allocation/copy spans, third writer and selected declaration metadata. No substantive error was reported within that scope. Its corrections are joined here: pair writes use `lane&1F` within `IDs[lane>>5]`; both type3 destroy paths queue the liveID; null-source dirty differs from empty-pool dirty; the earlier `06371200` category consumer is explicit. This is a source checkpoint review, not selected shader liveness or native implementation verification.

## 8. Remaining gates and reproducibility

This card must not release its parent as if all requested access/ownership closure exists. The committed checkpoint `27f4553c48efb88a016e628b2f5c6a00c44f68a7` is the independent input for two source-only prerequisite cards, linked **into this card** for automatic resumption: `t_84fcd299` (selected stage ISA/access) and `t_fd81588e` (ordinary packet-category source/domain). They have no dependency on this unfinished card or its parent. The existing native receipt implementation/scheduling stays parent-owned; neither prerequisite is a runtime fix-stop brief.

New concrete prerequisites, rather than user decisions:

1. **Selected shader access:** decode the pinned candidate stage identities above, establish semantic descriptor and data-read/predicate/index footprints, distinguish common/pass tables and original/lowered access. If native admission deliberately uses a conservative descriptor footprint, prove initialized content and coherent leases over **that** complete footprint (especially type6 cross-indexed records), not merely common binding or finite counts.
2. **Selector source and producer lifetime:** close original draw-row `+60` category publication/domain through the128-byte row source (the `014BEC20` copy itself only preserves it). The `+750/+908` constructor-matched consumers above are source-joined; native transient upload/completion ownership remains mandatory, not supplied by that vtable proof.
3. Implementation consumes the exact source API above; any bounded host-side emulation of type3 raw free-list addressing still needs a true source-domain proof. This report authorizes neither a guessed normalization nor arbitrary host pointer writes.

Original-byte/metadata extraction:

```bash
cd "$HERMES_KANBAN_WORKSPACE"
unset PYTHONPATH PYTHONHOME
py -3.12 -B docs/engine/native-world-typed-retire-access/reproduce.py --write
py -3.12 -B docs/engine/native-world-typed-retire-access/reproduce.py
```

`--archive` may locate the identical local member elsewhere; it must match the pinned member hash. Default mode verifies the generated evidence and TSVs without rewriting them. Original ELF SHA, FDE entry/end, complete linear decode, exact branch operands, nine relocation cells, four initialized-packet equations and selected pass/table/stage identities are checked. The selected shader material is metadata-only in this deliverable: code hashes are not decoded access receipts. Canonical text digest is SHA-256 of LF-normalized Git bytes; raw ELF/archive hashes have separate scopes.
