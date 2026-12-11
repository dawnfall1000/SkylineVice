# Typed world pool returns, frame packets and access receipts

## Authority and status

Static prerequisite for `t_e2274ffd`, task `t_74fda396`. Exact research baseline **ad41f54bd6963b2787b418fe6395796be947c1e5**, runtime **7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542**. No legacy `ed3e0a2b` or later unfinished implementation ancestry was imported. Original ELF SHA-256 **8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a**.

**Bounded static prerequisite complete; production approval remains CLOSED.** Operation-specific type3 CPU returns are recovered without normalization; all four reserve packets have whole-group initialized-footprint proofs; completed ordinary draw-row categories are source-proved0..3;52 actual original-ISA reads in four of five code-and-metadata-pinned stages join to their semantic producers. Unresolved83 descriptor origins and90 nested/dynamic chains are explicitly conservative, never no-access. The native receipt contract below requires complete actual owner-issued initialized coverage, aliases and final physical access/OOB proof before admission. This is not unconditional shader-access/lifetime closure or an installed native issuer: `production_gate=false`, `selected_shader_access_closed=false`, `unconditional_selected_access_closure=false`. No execution, race, universal stock exclusion, loaded-world material choice, or native GPU completion was observed.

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

### Actual sinks, completed category producer and two additional copy paths

- The copy-side summary at `06371200@063720F8..06372111` already reads category `+60` from rows at `[outer+300]`, selects header `outer+880+16*category+C` without a clamp and writes its low byte to row `+63`. Include that earlier dependent consumer when proving the category domain.
- `00147360@001479B7` reads a draw-row category byte `+60` from `[outer+5C0]+row_offset`, shifts it by four and selects `outer+880+16*category`. Nonnull pointer **and** nonzero advertised count bind `2737F80B` as stride4; otherwise it selects **independent** `C02F010`. This consumer does not itself clamp category to four. The completed producer proof below supplies the four-group domain without manufacturing a clamp.
- `0653C670` is another real sink. It accepts a packet pointer in RDI; nonnull packet bytes and count call the pointer-descriptor path `00933580` with `4*count` bytes, stride4; otherwise it binds `C02F010`. That same semantic's default rebind also occurs at `0092EC40@0092F18D`; last-binder state cannot be inferred solely from `00147360`.
- `0636D7E0` copies **group0** to a different object's `+750` frame packet (`0636E369..0636E491`).
- `063701A0` copies group0 to another object's `+908` packet (`06370652..0637077D`).

The latter copies use the same `[128*n,64*n]` split, original cfg and reserve backing, but are **not aliases of `outer+880`** merely because their packet shape matches. Their consumers are positive joins, not exclusions: constructor `01180F50@011823B3` installs `A34C8C0` with update `+10=0636D7E0` and draw `+30=06354370`; the latter requires `outer+784 bit1` and nonzero `+748`, then passes that exact `outer+750` at `063543ED` to `0653C670`. Constructor `01180F50@01182201` installs `A38C928` with update `+10=063701A0` and draw `+30=0636E880`; that draw requires `outer+92C bit1` and nonzero `+900`, then passes exact `outer+908` at `0636E9C8`. Thus both copied CPU products reach the same packet/default semantic binder. The other direct caller `0091CF40@0091D330` explicitly supplies a zeroed stack packet and selects the independent default. All four table cells, original constructor stores and draw gates are retained. **The original binder does not copy payload bytes**: the borrowed frame-arena packet remains GPU-addressed after header encoding. A real native owned-byte copy is a required replacement operation, not an observed original effect; only its actual completion can end that native capture borrow. The native contents then require the ordinary recording/completion lease.

### Completed category source and update order (joined selector receipt)

Pinned prerequisite **a6e183f342602a729af986de83f143a7aff9ca40**, based only on checkpoint27f4553c, supplies the original complete FDEs/branches and12 operation rows now joined into this directory. The extractor reads immutable Git blobs, verifies their canonical hashes, rechecks original ELF bytes/bounds and retains the receipts in `evidence.json.joined_source_receipts.selector`; it does not depend on a sibling checkout.

The source is current **S=[outer+150]**, 16-byte source rows at[S+10], signed-positive logical count S+1C. It is not the128-byte row array at[outer+300]. Completed `05C6A210@05C6C42E` replaces bits19..21 with codes: h=9681DED9→0,84533F51→1,7B953E23→2,C1103DBF→3, zero/every other h→4. Original `06375450@06376341` and `0637B150@0637B939` read those bits; only code4 remaps source bits12..14 through **09E1F2D0={1,2,3,0,0,0,0,0}**. Completed output row+60 is therefore0..3. Reset02A61E71 initializes0; the fresh-count invalidated-index arm uses remap[5]=0. Companion row+61bit1=(source class==2) is preserved. Foreign5..7 are passed unchanged by stock: **no clamp or universal corrupt/intermediate-state invariant** is authorized.

Reset samples S+1C before allocation; the later category loop resolves current S/count again. Count/identity coherence requires actual cooperative writer/capture admission, not two unsynchronized count reads. Source row count publication precedes full row construction; a completed producer receipt must exclude that prefix. The paired272/16-byte append CFG resolves all10 entries09D2C644 and reaches the paired append05C6C2E5 or originalINT41@05C6CB6B (1045 instructions; calls assumed returning), not a universal concurrency proof.

The ped row callable's32-byte payload is `{outer,entity,definition,flag,padding}`; definition is not a retained S. `06374D10` chooses embedded bit8 atouter+9D0 (invoke06375440→06375450,copy0047CBA0,drop000012D0), else queued bit9 via0071BC30, else inline06375450. Invoke resolves **current S again**. Copy retains no referents; RET drop is not build completion. Admission/actual child-invoke-or-drop acknowledgement must precede dependent capture; do not hold a thread-affine lock waiting for a kick this publisher must perform.

**Preserve distinct update order:**

| Owner | Actual original order |
|---|---|
|06371200|packet copy063720CB → reserve returns063720DA → source category/cfg summary063720F8/06372100, source row+63 store06372105 → frame-row copy06372133|
|014BF6F0|frame-row copy014BFC4E **first** → packet copy014BFCA2 → source category/cfg summary014BFCE5/ED, source row+63 store014BFCF2; **no second frame copy**|

Missing-extension arms leave four headers zero, zero source row+63 overouter+5A8 rows and rejoin at06372125 (ped, before frame copy) or014BFD11 (composite, after it). An individual group count0 also leaves its headerzero. These are empty/default-selection products, not successful nonempty copies.

**Frame memcpy is not all source-row CPU last use.**06371200 later reloads[outer+300]@0637279D and reads dword+74@063727A4, conditionally dword+78@063727AF and byte+61@063727F0, with loops through their original exits06372747/0637325B and rejoin063721AA. Preserve enclosing update admission through those consumers/return; do not release/free source rows after014BEC62. That memcpy only ends its own copy borrow. Destruction011AC310 count0/frees destination@011AC39E then source@011AC3D2; it does not retroactively wait for borrowers.

**Header last reads are not payload copy receipts.** Ordinary binder00147360 reads category@001479B7, pointer@001479BF, count@001479D8 (guarded diagnostic reload001479F2), then encodes pointer/count@00147A36/40/51. Shared0653C670 reads pointer@0653C677,count@0653C67F (guarded70E), then0653C73C→00933580→00936560. Nonzero stride4 selects009365B3..00936621; count/pointer descriptor stores009365CA/CE/D6/E3 (conditionalEC) encode the original borrowed address.009365D9 is a shift, not a store. No CPU payload read/memcpy happens in that arm. Original GPU use still references those bytes. The native operation must copy while actual frame-arena/source publication is admitted and retain uploaded contents afterwards; binder return is neither CPU payload-copy completion nor GPU completion.

### Concrete frame-arena source/recycle identity

The packet allocator is not a new unowned arena: **014A8520** is the existing mode-two geometry class allocator. All these real packet calls pass **ESI=4,RDX=1,ECX=1**, bytecount inRDI: ordinary014A8107, variant750@0636E3A4 and908@0637068F. The selected source is therefore **class1**: replica slotsE639D18 (three-qword stride per class), selection byteE639E25, replica countE639DB4, active baseE639E38 and packed capacity-high/cursor-low qwordE639E68. Alignment combines09EA29B0[4] and1 byLCM;014A8622 CAS-reserves the aligned lowcursor while preserving highcapacity, then returns activebase+offset. Successful reservation is not packet initialization; successful014A8070 copy is that particular CPU product.

Two concrete recycle windows are pinned from full originalFDE entries:

- **064FE420** selects nextclass1 at064FE48E, publishes activebase064FE4A1, resets packedcursor064FE4E6. This is **before** its later scheduler pump/counted waits. A later wait cannot establish exclusion for an earlier source borrow.
- **08B25B30** selects nextclass1 at08B25B82, publishes activebase08B25B95 and resetscursor08B25BDA **before** the E639F70 deletion lock/drains. Its epoch increment3 is not three rotations or a GPU completion receipt.

Existing native owner at runtime7cefa165, `crates/skylinevice-arena-host/src/sched/startup_geometry_rotation.rs`: `GeometryRotation::capture_binding(address,length)` captures an actual slot-generation ticket; `GeometryRotationBinding::retain_storage_binding(commands,FrameGeneration)` retains a current native binding. `before/after` reserve next replica write access, preserve source rotations and publish native generations; `startup_mode2_geometry.rs` owns the backing layout; existing `attach_ps5_geometry_rotation.py` brackets mapped reuse. The extractor pins those exact runtimeGitblob hashes, not an installed-launch claim. Reuse these services instead of a second arena/catalogue.

**A ticket alone is not CPU source admission, initialized coverage or a copy receipt.** Capture must occur while the producer/selected arena replica are protected through final native copy/read, and parent admission must participate in the already identified rotation/shutdown paths **before** reuse. Native generation revalidation can refuse stale contents; it cannot synchronize a foreign unsynchronized writer. Full arena-writer exclusion, layout teardown and actual installed source-domain issuer remain parent/native-owner integration work; this finite three-FDE recipe does not claim an exhaustive global writer census or authorize a blanket lock across scheduler waits. A real owned copy avoids retaining raw arena bytes until GPU completion; its native contents then follow ordinary submission retirement.

## 5. Local selected pass joins and actual ISA reads

No online shader source/payload was acquired. The local archive `target/shader-cache/r380/shaders.rpf`, member offset `40000`hex, is source-pinned to member SHA-256 **e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9**. The extractor reads this member and the existing `r55_n1_pass_slots.py` parser, pins each selected stage carrier **and metadata independently**, and emits no shader payload bytes.

These are static **candidate** source materials, not an observed save/world selection:

| Effect/pass | Family0 stage | Family1 stage | Pass side indices |
|---|---|---|---|
| `ped_standard_muv`, 0 | ordinal1427 `MS_VS_PedTransformAlpha_8611190c_Wrapped` | ordinal1500 `PS_PedTextured_Eight_Alpha_8611190c_Wrapped` | 1,11,9,FF |
| `ped_standard_muv`, 24 | ordinal1532 `MS_VS_PedTransformD_e42d3fde_Wrapped` | ordinal1512 `PS_DeferredPedTexturedNC_e42d3fde_Wrapped` | 0,17,9,FF |
| `default_spec_inst`, 0 | ordinal103 `MS_VS_Transform_PositionOnly_b69f39ce_Wrapped` | none | 0,8,6,FF |

For `ped_standard_muv` pass24, user table0/side0 declares tableA type6-index at **qword14**, type10 at **48**, type3 at **54**, type18 at **118**, type6-record at **140**. User table1/side17 declares reserve-packet at **qword4**. At pass0 these are side1 qwords12/46/**no type3 in that side**/112/136 and side11 reserve qword6. Offsets are **qwords**, not dwords. The full selected table list, raw table SHA, stage carrier SHA, metadata SHA and pass row are in evidence.json.

Pinned prerequisite **b269096e86a1aaf2848cb239b0d129be2ee07d50**, independently based on checkpoint27f4553c, closes positive descriptor-load→data-read joins for these candidates. Its complete receipts are retained under `evidence.json.joined_source_receipts.shader`;27 stage/semantic operation rows are joined into this directory's authoritative TSV. The collector rechecks carrier+metadata against this directory's direct member parse, original CPU FDE/spans, source-runtime Git blob pins and every retained positive instruction/descriptor/context hash against the private local member. This is a source recheck, not final shader lowering or GPU execution.

### Positive access ledger

All shader PCs below are hex; strides/byte lengths are decimal. Original stage identity includes family and ordinal; binding relocation does not rename stage-local semantic claims.

| Semantic | Family/ordinal | Descriptor fetch PC | Actual data-read PCs | Read count |
|---|---|---|---|---:|
|Type18 C77B9D70|0/1427|B24, common USER2+380|D50,E14|2|
|Type18 C77B9D70|0/1532|2C00, common USER2+3B0|2C84,2D48|2|
|Type10 1DA5EFE3|1/1500|23F0, common USER2+170|2548,2550,2558,2560,26F4,26FC,2704,270C|8|
|Type10 1DA5EFE3|0/1532|29D0, common USER2+180|2A60..2A90 and2B44..2B74, step8|14|
|Type10 1DA5EFE3|1/1512|1FF4, common USER2+180|2054..206C,24F4..250C,329C/32A4/32AC,3974/397C/3984|14|
|Reserve2737F80B|1/1500|1FD4, pass USER4+30|2074,207C,2084,208C,20BC,20C4|6|
|Reserve2737F80B|1/1512|1D38, pass USER4+20|1DE8,1DF0,1DF8,1E00,1E1C,1E24|6|

Type10 uses actual `s_buffer_load_dword*`, dynamic byte offsets row*100 or(row+1)*100. Source relative ranges include[0,8),[8,12),[32,36),[80,84) in first PS groups; VS ranges[0,4),[8,12),[20,28),[28,32),[36,44),[44,48),[68,100); later PS1512 groups[8,12),[84,100),[52,84). These are initialized by each successful300-byte three-element publication, but numeric row-to-owner identity remains a required receipt, not inferred from three elements.

Type18 uses `buffer_load_dwordx4`, idxen=offen=1: address expression is1280*structured_index+dynamic_byte_offset+immediate0 or280hex (640decimal). Scalar/EXEC predicates remain in the retained contexts; none is promoted into an external record-generation/range theorem. Reserve uses `buffer_load_dword`, idxen=1/offen=0, physical source expression4*dynamic_element; integer min/max/half-index arithmetic and later value masking do not erase the actual loads. Do not equate its scalar base with cfg by name alone.

The strict positive collector accepts only singleton contiguous scalar definitions through CFG joins; **all spill-restored origins stay unknown**. Selected userlayout is[2,4,6,255,0,255,10,2,8,1,255,0] in decimal; family0 USERk is physicals[8+k], family1 is s[k]. Common and passblock roots cannot be conflated.

### Conservative access, initialized bytes and final-module gate

**83 unresolved origins and90 dynamic/nested chain sites remain separate conservative classes.** No-positive Type3/Type6/default_spec_inst rows are not absence proofs. Source cdbg branches use pinned native normal-policy fallthrough; three external debug callbacks remain explicit unclosed frontiers. PS1512VOPC219@49C4 is a local disassembler extension, not baseline native decoder support. Those are static limitations, not runtime-selected values.

The bounded alternative is a **whole actual owner-issued descriptor-domain receipt**, not a fabricated finite-count liveness proof:

1. Capture actual descriptor extent[0,E), stride, bank, IDs, aliases, initialized-span ledger and native content publications under one real source-admission interval.
2. Retain every possibly selected actual content/alias publication, including unresolved origins. No same-extension shrink forType6, no copied pointer vector lease and no address/frame-derived generation.
3. Source initialized intervals must cover all[0,E); upload reads only those intervals. Fixed-slot linkage initialization is not initialized pool capacity. **With free/unpublished holes this deliberately specifies no admission**, including ordinary partially populated typed pools, until the actual owner supplies complete initialized coverage or a separately proved narrower domain. Never copy a free-list/pool tail or invent zero padding.
4. A **separate actual final-module receipt** must prove stage-local bindings, physical read widths, queries/bounds and source-equivalentOOB. Source raw loads normally require read-onlyStorageBuffer; actual scalar-onlyType10 may useUniformBuffer only under compatible prefer_uniform lowering. Final module can addOpArrayLength and wider physical reads. Baseline16-bit lowering loads32bits: oddType6u16 tails need real initialized adjacent coverage or separately proved safe lowering, not fabricated bytes.
5. Keep contents pinned against overwrite **and destruction** through recordings and actual submission completion, including aliases. CPU retire word, bank age and callback return never substitute.

Sufficiency is conditional: every final physical read is either within the coherently retained initialized content or handled by a proved source-equivalentOOB operation without an uncovered backing read. Whole[0,E) overapproximates every in-domain source read without a predicate/index shrinking theorem. Unknown alias identity or unavailable initialized coverage means **UnprovedSource**, not no-access or a dummy resource. This report does not claim an actual issuer presently satisfies that condition.

The four original whole-count reserve products are a positive full-domain case: initialized384/384/576/192bytes, independent default576zero bytes. Partial-count products are not admitted by that equation. Raw typed pools andType6 have exact successful initialized products but **no unconditional complete-pool initialized-domain theorem**. This boundary is machine-readable and handed to the native implementation owner; it is not disguised production approval.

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

acquire_conservative_access(ActualPassReadiness, CodeAndMetadataStageIdentity,
    OriginalSemanticAndBindingPath, ActualOwnerContentPublications,
    ActualDescriptorDomain, InitializedCoverage, ActualFinalPhysicalAccessReceipt)
    -> ConservativeAccessReceipt | UnprovedSource

child_attach(Actual32BytePayload, Embedded|Queued|Inline, inherited_admission)
    -> ChildTicket
child_invoke_or_drop(ticket, ActualCurrentSAtInvoke) -> CompletedRows | NoBuild
child_ack(ticket, ActualInvocationAndCpuRetirementReceipt)
```

Coherent capture means one source-admission interval protects packet header, category, cfg, IDs, backing and bytes through the last raw read. A pointer-vector copy retains none of them. A generation comes from its actual native owner publication, not `addr`, queue bank, frame counter, vptr or a synthetic guest epoch. For wholly copied reserve packets, source reserve leases for that copy can end after014A8070, but its frame-arena packet bytes remain admitted until the real native copy completes; enclosing original row operations retain their separate later CPU reads; native frame bytes remain pinned until actual recorded/submitted use ends. For directly bound typed ranges, leases must pin **contents**, not merely the Vulkan allocation.

Writer admission precedes each source lookup/mutation and original bank/resource lock. Deleting/drain callbacks under an original lock inherit admission; never block reacquiring world from inside pool/bank lock. No GPU wait under CPU writer admission. Preserve CPU queue order and typed-before-instance retirement. The parent owns scheduling/seal and callback reentrancy proofs; this task does not assert they exist.

Abort identities are explicit:

- Before first irreversible CPU publication, failed native preparation can discard its own uncommitted packet/upload/binding receipt.
- After ID/header/count publication or a successful earlier copy, return a **partial CPU receipt** with the exact operation/append/copy identities; do not roll back original CPU free lists or the successful type6 half by generic transaction rewind.
- A recorded or submitted use retains every referenced content lease even if a later bind/draw fails. Restore only touched uncommitted native bindings; never recycle content still held by earlier recordings.
- Source release, a reserve-return append, bank age, callback return and final CPU shell free are not GPU completion. An incomplete child/drop is not a copy-complete acknowledgement.

## 7. Independent review and joined prerequisite authority

Reviewer-Claude checked original ELF identity, constructor/vtable relocation cells and stores, type3 raw/normalized paths, reserve allocation/copy spans, third writer and selected declaration metadata. No substantive error was reported within that scope. Its corrections are joined here: pair writes use `lane&1F` within `IDs[lane>>5]`; both type3 destroy paths queue the liveID; null-source dirty differs from empty-pool dirty; the earlier `06371200` category consumer is explicit. The two completed prerequisite original-ELF reviews additionally corrected header-only binder semantics, later source-row reads, branch/count/order differences, VINTRP opcode17:16, unknown spill provenance and final u16 physical-width obligations. Their canonical pinned evidence is joined/rechecked here. Final Reviewer-Claude checked this joined integration against original ELF and supported the bounded handoff. Its interface-signature, four-positive/five-pinned stage wording, descriptor-store and verify-scope corrections are joined. The subsequent arena recipe below was checked locally from original FDEs; no second full independent pass is claimed. No native implementation verification is implied.

## 8. Remaining gates and reproducibility

The two finite static prerequisite cards are complete and joined at exactb269096e and a6e183f3. This directory is the bounded static engine-owner handoff into`t_e2274ffd`: operation-specific CPU raw-return semantics, completed category/source-order identity, exact packet initialized products,52 positive selectedISA reads and an explicit conservative initialized-content/access contract. **Completing this read-only card does not open production access/lifetime or authorize a boot.** It releases the existing downstream source integration lane, not a draw gate.

Required implementation/admission obligations remain explicit and parent-owned:

- Actual shared source admission/seal and real child invoke/drop/retire acknowledgement before source pointer publication, mutations and capture; source-row late reads preserved. No blocking domain acquisition inside original bank/object locks and no GPU wait asCPU lifetime.
- Existing native owner-issued typed/instance/packet/default content publications, initialized coverage, actual native copy/upload receipts and content leases. No new catalogue,TLS mirror, guessed generations or whole mixed-body trampoline.
- Stage-local actual final-module physical reads, widths/queries/bounds/OOB, unresolved alias identities and actual initialized descriptor-domain coverage. Conservative native admission remains closed when any is unavailable. The static positive ISA ledger does not prove a loaded-world material or final module.
- A bounded native host memory operation for unusual type3 rawfree addressing still needs a real admitted domain; this source contract preserves exact raw input and does not authorize arbitrary host pointer writes or guessed normalization.

`bounded_static_source_contract_complete=true` describes that finite source handoff. `selected_shader_access_closed=false`, `unconditional_selected_access_closure=false`, `final_spirv_reflection_verified=false`, `actual_initialized_publication_issuer_verified=false`, `parent_scheduling_seal_proved=false`, `native_receipt_api_implemented=false` and `production_gate=false` remain separate. No new source task is created for already assigned implementation/scheduling work, and no unknown access is relabelled no-access to finish the card.

Original-byte/metadata extraction:

```bash
cd "$HERMES_KANBAN_WORKSPACE"
unset PYTHONPATH PYTHONHOME
py -3.12 -B docs/engine/native-world-typed-retire-access/reproduce.py --write
py -3.12 -B docs/engine/native-world-typed-retire-access/reproduce.py
```

`--archive` may locate the identical local member elsewhere; it must match the pinned member hash. Default mode verifies the generated evidence and TSVs without rewriting them. Original ELF SHA, FDE entry/end, complete linear decode, exact branch operands, nine local relocation cells plus the joined prerequisite cells, four initialized-packet equations and selected pass/table/stage identities are checked. The selected shader join now retains decoded originalISA descriptor/data-read receipts and explicit unknown inventories, independently byte-checked against the local archive; it is not actual final-module reflection/physical access evidence. Both prerequisite Git objects must be available (`git fetch` their exact reachable branches if transporting the report to another clone); full joined evidence is also retained locally, with no sibling-worktree path dependency. Canonical text digest is SHA-256 of LF-normalized Git bytes; raw ELF/archive hashes have separate scopes.
Default verification intentionally preserves the supplementary pseudo-C fingerprints captured by `--write`, because the canonical single writer can rename/re-export them concurrently. It does not claim current pseudo-C hash equality. Raw original ELF/FDE/spans, immutable prerequisite Git blobs, stage/code/metadata and retained ISA instruction hashes are still rechecked; those are the source authority.