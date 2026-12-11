# World type-30 resource-pair contract

## Scope and pins

Static source diagnosis for `t_8db6b2d0`, prerequisite into `t_b41a619e`. Runtime source is exact `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; prerequisite research is `1da32d59cb0568dfc97aeed306f6173daad4a7b8`. No legacy `ed3e0a2b` runtime was merged. The private worktree imported the prerequisite documentation separately because that research commit depends on earlier research absent from the coherent runtime. Integrators should cherry-pick the **resource-contract commit**, not its documentation-import parent.

Authority: original retail ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`; bulk pseudo-C `D:/SkylineVice/target/pseudoc`. All numerical addresses here are that ELF's VAs, not portable hook addresses. Native source references below mean **`7cefa165:path:line`**. Native fingerprints in `evidence.json` hash canonical Git blob bytes; pseudo-C hashes identify local raw exports. Original raw bytes and decoded function ranges are included for missing exports rather than claiming those files were read.

**Closed:** constructor/getter dispatch for every registered record-taking factory and the post-loop predecessor; independent image key/source, image descriptor, initialized byte footprint and destruction; concrete two-output acquire/retire recipe and CPU mutation seams. **Not installed:** synchronized acquisition, production CPU borrow, upload receipt transfer or world draw. Physical owners exist, but their current APIs do not yet constitute this pair contract. A concrete multichannel seed-admission incompatibility is diagnosed below; engineering work must fix it before production admission. No tests, builds, GPU/window fixtures, boot, main-tree or canonical IDA edits were performed.

## 1. Complete registered predecessor set, not speculative vtables

`021BADF0` mode2 registers **37 metadata rows, 36 distinct singleton factory methods** through `021BBE90` into `0C14F8A0`. Both metadata cells `0A9466B0` and `0A9468F0` use singleton `0A944668`, factory `00CCAB50`, and type25. `00CCB2C0` takes a definition child, obtains its metadata, reads metadata+68, searches that exact registry, then invokes factory+10 with `(factory, registry_record)`. This is not the other low22-index factory registry `0E63A748`.

Every row in `evidence.json.receiver_rows` joins metadata cell -> singleton relocation -> factory-vptr+10 relocation -> constructor's actual vptr publication -> payload-vptr+10 relocation -> pure u32 getter -> original packed type initializer. `contracts.tsv` carries the same authoritative rows. The extractor checks all original getter bytes and constructor instruction boundaries, not only historical names. `021BBE90` has 37 decoded direct calls, all in this initializer; the factory-registry RIP-reference census is also retained. As always, this does not assert that arbitrary computed pointers or unframed code cannot mutate memory.

| Type | Actual list receiver vptr | Getter | Record-taking factory |
|---|---|---|---|
|08|0A1C57E0|06738C80|00CCC290|
|31|0A1C5860|06738E00|02F61670|
|09|0A1C58A0|00172780|06732110|
|0A|0A1C58E0|06738F00|03985120|
|0C|0A1C5960|067390D0|06732310|
|0D|0A1C4D70|067390E0|03DF03F0|
|0E|0A1C59A0|067391A0|02F4AAA0|
|11|0A1C5A20|067392F0|03C466F0|
|12|0A1C4F40|06739300|02D1ED60|
|13|0A1C6160|0572EAD0|067324F0|
|14|0A1C5A60|06739340|0324C5C0|
|16|0A1C5AE0|06739440|03B45F60|
|17|0A1C4B20|067222E0|0364CE40|
|18|0A1C5B20|067394F0|02BB1D50|
|19|0A1C5080|06739500|02FA4380|
|1A|0A1C50F0|06739510|027B6960|
|1B|0A1C5160|06739520|028C2130|
|1C|0A1C5B60|06739530|03890610|
|1D|0A1C5200|06739540|02E384B0|
|1F|0A1C52D0|06739720|03A29260|
|20|0A1C5BE0|00172700|00CCAAD0 -> 00CCB110|
|21|0A1C5CA0|06739710|03282130|
|23|0A1C5CE0|06739830|067326D0|
|24|0A1C5D20|067398E0|067328B0|
|25|0A1C5410|00172790|00CCAB50 -> 00CCAED0|
|26|0A1C5DA0|06739A60|02D113C0|
|27|0A1C5EE0|0673A070|033C8AD0|
|28|0A1C5550|0673A080|03909900|
|2A|0A1C5630|0673A1D0|038AE140|
|2B|0A1C5F60|0673A1B0|06733210|
|2C|0A1C5FE0|0673A3D0|06732E50|
|2D|0A1C6020|0673A410|03A1F180|
|2F|0A1C5740|0673A590|034F7400|
|30|0A1C60E0|0673A640|06733030|
|32|0A1C5E20|06739CA0|06732A90|
|33|0A1C5EA0|06739FF0|06732C70|
|2E|0A1C60A0|0673A570|post-loop 00CCBD90|

**Important constructor correction:** `0364CE40` creates a multiply addressed allocation. `0364CF43` puts `0A1C4AF0` at allocation+0; `0364CF47` puts `0A1C4B20` at allocation+60. The node stores **R14 = allocation+60** at `0364CFA3`; the factory returns that same interface. Thus `0A1C4AF0` is NOT an admitted receiver in this walk merely because its +10 slot shares `067222E0`. The additional vptrs0A1C62E0/0A1C6CA0/0A1C6BB0/0A1C6BE0/0A1C6AC0 in types0A/14/21/2A/2D are definition-member subobjects at payload+10, not list receivers and not temporarily installed base vptrs. Type17's packed initializer is in **`066322F0@066336E2/066336EC`**, not `0672CBF0`.

The post-reflection `00CCB2C0` paths create/reuse type20 via `00CCB110`; optional `00CC9AD0` constructs type09 (`00CC9BC5`) and can call039851A0 for type0A (`00CCA808`), both already in the factory set. `00CCBD90` can prepend type2E after the definition loop (`00CCC00B`, head `00CCC08D`). It therefore really can precede type30. No speculative shared-method `33E2` candidates are needed. All factories reuse first existing matching type or prepend a node from `0E63A6C0`; arbitrary definition order means the consumer must decode **all 37 actual receiver identities** until first match. Unknown receivers are an explicit unsupported source identity in the native operation, never an arbitrary virtual call or a silently skipped node. This finite set characterizes these closed producer routes, not every heterogeneous list anywhere in the title.

Each getter is exactly `mov eax,[type_cell]; ret`. Decode its **live initialized type-cell contents under the producer borrow**, or use the verified immutable bootstrap IDs only after that initialization is guaranteed. Do not equate vptr match with completed payload initialization. `06738BD0` copies u64 source+10 to payload+8 with no retain, after node publication; `00CCDFC0@00CCE9C9` publishes the registry pointer before calling `00CCB2C0`. Existing source-field/name-loader proof remains in `native-world-list-contract/type30-closure.md`.

## 2. Selection is one key and two independent resources

`028AC9A0` gates the pair on flags `&02800000`. Preserve the exact low22 registry index/sentinel and original u32 multiply; the fallback key is the **contents of record+60**, not its address. If bit25 requests type30 and the presence/head walk finds a match, use payload+8 **even when zero**, stop walking, and retain its origin. Missing record on the required container path is an invalid required source, not a default miss.

Both maps probe from low key bits, then compare the **entire u64 key**. A key hit containing null is a hit/clear, not a miss and not permission to retry the default. Key0 is legal input to the keyed search. Map miss selects the respective default cell contents. Semantic0 disables that binding, independently of whether a selected root exists.

| Output | Group count / used / storage | Group / entry | Default | Semantic | Resource |
|---|---|---|---|---|---|
|parameter buffer|D6FF2D8 / D6FF2DC / D6FF2E0|110 / 10|D6FF2C8|u16 D6FF2D0|structured root, aux `[root+28]`|
|curve image|CC65B38 / CC65B3C / CC65B40|190 / 18|CC65B20|u16 CC65B58|1D half-float sampled image, aux `[root+28]`|

**Never alias `CC65B30` with the image table.** It is the separate sibling default root, whose count/used/storage are `CC65B48/4C/50`, group110/entry10, semantic `CC65B5A`, insertion `064D9B80`. `04090E10` creates both families, but `028AC9A0`'s second binding selects only the first image family.

Keep these states in the result: `NotRequested`, `SemanticDisabled`, `SelectedNull { Hit | DefaultMiss }`, and `SelectedLive { Hit | DefaultMiss, lease }`; retain key and `RegistryDefault | FirstType30Override` origin outside the per-binding state. `SelectedNull` means an explicit native clear on an active semantic, not stale previous binding. `DefaultMiss` remains a provenance even if its default root is live. Native acquisition failure is a separate error, never a successful null or placeholder.

## 3. Primary structured parameter buffer

The existing proof closes `03507B50 -> 03828380/064D9FF0 -> 014C9990`: mounted family309, full-width key from input+10 into bank224-byte rows, template lookup by row+4 (NOT world registry index), template entries70-byte stride -> `064DA520` -> exact50-byte output records. Default is256 records/5000 bytes; keyed image-independent buffer has `(template_count+1)*50` initialized bytes. Flag8 embeds its auxiliary at root+40, `[root+28]=root+40`. Class0 FXDB semantic seed is1948E9AA.

Existing native owner: `crates/sv-prim/src/startup_prim_misc.rs:1084–1162`, installed shared structured-child cut at014C9BB4. It captures the actual source record's initialized length, plans the alias, allocates a host-visible `OwnedBuffer` and writes the initialized prefix (`:419–507`). `Descriptor` supplies offset/range/layout/format/view-generation; `root_buffer` supplies Arc and logical size. Use **one `with_owner` closure** to validate aux->object identity, descriptor range, root generation and clone the root Arc. The present public `root_buffer(object)` and `descriptor(aux)` do not expose enough identity checking for an external caller; add a shared typed acquire inside this owner, not a second registry and not independent calls separated by a race. `startup_prim_rawview::resolve_root` is not a substitute for this alias-specific join.

For this source, require Structured layout, stride80, offset0, full initialized `(count*80)` range, and actual storage-buffer use. This is not a sampled image or a typed texel-buffer view. Retain the actual owner generation and buffer Arc. Host writes complete/flush before publication through `OwnedBuffer::write_prefix`; the native recording must still declare the range read by the selected shader stages. There are **two original buffer binding sinks**, not necessarily two resources:0650A47B calls0092E0D0 for the primary renderer state, and0650A4D1..0650A521 also binds the same selected auxiliary/semantic through00930790 whenever the original secondary-context cell TLS[-3F0] is nonnull. Its ACB/async role is a name-table inference; the second binding/predicate is proved from instructions. The image028ACDC1 binds only the primary sink. The native operation must carry the actual producer-enabled primary/secondary recording selection and bind/clear the same owned buffer lease into both enabled native sinks; retaining one buffer does not itself execute both bindings. Derive that selection at the replaced context/job producer, not by manufacturing, borrowing or mirroring stock TLS/context state. Preserve each recording's actual last use: if both sinks record, clone the same backing-generation lease into each completion owner. No source proof established that the secondary sink is absent on all world paths, so the interface must not drop it. No recopy/refresh from guest data is necessary for these immutable seeded roots after producer success; do not invoke a generic refresh while previous GPU readers may use them.

`0699D430` walks/destroys keyed roots (`0699E9F8`), clears each, frees table storage (`0699E909..928`), then destroys/nulls default (`0699E932..943`). Both root paths reach002F0BE0 ->002F2630. Map reachability is withdrawn under the CPU domain before native acquisition can race it. Native misc alias retirement currently **refuses outstanding `retain` counts**, while a plain cloned buffer Arc can outlive alias logical destruction. Choose an owner-issued immutable storage-buffer lease (Arc + range + generations), then allow alias/map logical removal without needing a later `release(aux)` on a reused address. If a counter-retain is reused instead, its exact generation must remain releasable after unpublication and destruction must be deferred; current counter API alone does not provide that. GPU completion releases the exact old generation, never a lookup by recycled guest address.

## 4. Independent image producer, numeric footprint and retirement

### Source and map publication

`064D9620` runs only stage2. It selects a configuration descriptor from `E7C42A0`: C0-byte rows, field+90 == C0, fallback source descriptor+60. When field+94 != -1 it calls `03E4AEE0`, which reads the **pmt** member using metadata `A9204D8` through037084F0 into the stack-local definition. `04090E10` consumes that fully materialized definition; do not add another loader/catalog or recompute name hashes.

The input default curve is definition+0; its scalar companion is definition+20. Input keyed table has count at definition+48, storage+50, groups310 and entries30: `{u64 key, curve32 at+8, scalar at+28}`. `04090F4F -> 064D9830` selects/inserts using that exact u64 key; it calls `04091160(input_entry+8)` and stores returned root at output_entry+8 (`04090F87`), scalar at+10 (`04090F91`). Default root publishes at04090E38. This is the same full key as the registry/type30 selection; no ordinal/template-index conversion intervenes.

`064D9830` grows/rehashes the CPU table and frees old storage. It writes occupancy/count before a new entry is complete: control `064D9AD9`, used-count `064D9ADD`, key `064D9B57`, null root `064D9B5C`, initial scalar `064D9B65`. The caller only later publishes the image. Protect the **whole call and caller assignment**, not the final root store or a double-read count loop. `064D9620@064D978B` publishes the independent semantic from class0 hash569D8396 (sibling940F2139 at064D979E).

### Exact description and initialized bytes

`04091160` reads curve+18 -> value descriptor+18 to select channels:

| value kind | Engine fmt / native format | Width,height,depth/layers,kind,mips | stack reserve / cfg+8 | initialized prefix actually generated |
|---|---|---|---|---|
|null or other|36 / R16_SFLOAT|128,1,1,0 (1D),1|100 /100|100 bytes|
|1|22 / R16G16_SFLOAT|same|400 /400|200 bytes|
|2 or3|0A / R16G16B16A16_SFLOAT|same|1000 /1000|400 bytes|

All byte counts in this table are hexadecimal. Descriptor bytes are stored at0409123D..267: dword10080, count1, kind0, selected format at+7, FF tile selector, samples0, mips1 and remaining tail zero. Flags8 requests the inline sampled auxiliary; tag/a3/init/extra inputs are zero. `0409126F -> 01BCBCD0` creates128-byte shell including embedded view at+60 (the `[root+28]` pointer); normalized view is mip0/count1, layer0/count1, COLOR aspect, 1D, exact float format and identity swizzle. Do not turn it into RGBA8/2D or use the sibling root.

`064D9EB0` emits exactly128 samples. The original table09E1F140 is `{2,4,4}` channels for value kinds1..3, otherwise1. Zero curve count initializes exactly `channels << 8` bytes using memset. Nonzero count reads32-byte keyframes, computes time `float32(i) * float32_bits(3C010204)` and follows original ordered/unordered comparisons, segment search, component arithmetic and fused multiply-add. The last sample branch clamps via the last keyframe; interpolation uses the previous/next frame and the reciprocal-duration lane. Converts with `VCVTPS2PH immediate3` (toward zero) and stores2/4/8 bytes per sample. Preserve this CPU-only primitive or translate it exactly; do not replace the data with a clear or treat a pointer as content readiness.

**Diagnosed native gap:** the original multichannel creator advertises a larger allocated source span than its initialized image footprint. The current native `seed_contract` (`startup_prim_texfamily.rs:1390–1432`) requires cfg length equal to tight chain/mip0. Consequently its RG16/RGBA16 cases are rejected (400 !=200,1000 !=400), even though original layout copying consumes only the initialized128 texels. `01BCC4E0` loads cfg+0 and cfg+10 borrowed pointer, then derives source offsets and `v170` byte counts from the descriptor; `01BCDD18..01BCDE4A` passes exactly width*height*channels*2 for this single-mip/layer case to03CF2B20. It does **not** copy cfg+8 bytes. The oversized stack tail is not initialized and must never be copied/read to make native admission succeed. Fix the shared nonborrowed seed-span normalization: a source capacity >= the proved required footprint may supply that exact footprint (a conservative native bound, not a stock cfg+8 read); keep short-span, overflow, borrowed/layout/depth/block/mip-order validation. Do not add a per-return whitelist, fake resource, or caller thunk. The source generator and its stack bytes remain alive only through the factory call.

### Native content and destruction

Existing owner is `startup_prim_texfamily` shared backing producer, not `streamed_binding` (which can return placeholders). `prepare_backing:2326–2372` creates image/inline view, invokes initial uploader **before** guest/native publication. Existing `startup_texfamily_initial_upload.rs:115–127` owns a CPU copy before producer return; `submit_levels:49–112` stages all levels, queues copies retaining target Arc and staging leases, then publishes `SHADER_READ_ONLY_OPTIMAL`. This is queue ordering/layout publication, **not completed GPU work**: its q.submit result (`sv_vkcore::vk_upload_ring::UploadPoint { private queue_id,value }`, vk_upload_ring.rs:315–318) is discarded by this API. Return/store the actual opaque UploadPoint with the same generation; never synthesize its fields. A correct lease must retain/order against the actual upload receipt or establish the uploader's exact queue dependency in the existing recording owner. Do not turn `Ok(())`, nonnull root, layout cell or generation!=0 into a completion claim.

Use a new typed acquire inside the existing texfamily `with_bank` lock: record, backing entry, native generation, sampled role, view format/range and Arc must be resolved **together**. Current `resolve_view_with_format:1180–1202` coherently returns view+Arc+format+range but omits backing/generation/readiness; `resolve_backing` called separately can see a different publication. `resolve_token_with_format` also performs two lookups. The world pair must not use that split lookup. Reuse the same registry; extend its result, not a catalogue shadow. A missing uploader/readiness dependency is an explicit error. The upload owns its temporary bytes; prepared world work owns the image/view Arc and its content dependency.

Actual image teardown is **`064E8860(stage1)`**, not the primary buffer callback0699D430. Default drops at064E8880 ->00C87990 and clears064E8885; sibling default drops separately. Keyed first-map entries drop at064E8B76, clear064E8B7B, then its occupancy/used count reset. The table allocation/capacity is retained by this stage (not freed/nullified here); do not infer free from reset. `00C87990` atomically decrements u16 root+46; final ref takes002F2630 and shell delete002F2490 for this constructor. Native `retire_backing:1725–1747` logically removes views/backing; old `Arc<NativeImage>` retains the exact view/image/memory and destroys them only at final drop (`:493–509`). Root+46 does not by itself protect native GPU resources, and retaining the native Arc does not keep the CPU root/map entry alive. Those are different domains.

## 5. Concrete CPU-domain seams and lock order

Resource mutations join the **one** world publication/capture exclusion domain owned by the CPU lifetime task; do not invent a separate per-map synchronization universe. Required named operations are in `hook-plan.tsv`, all source-pinned to original whole-instruction entry windows or explicitly marked fingerprints. Preserve original CPU work; these wrappers are shared primitive gateways, not renderer continuations or per-callsite native adapters.

- Enter writer domain before00CCDFC0 can publish the record; keep it through00CCB2C0 and nested factory/assign writes. Full clear00CCFAC0/00CD1A60 and selective splice00CD16D0/00CD4D90 enter before first unlink/destruction. Type getter reads/head/presence/key are protected together; allocator pool CAS is not this protection.
- Buffer03828380 (default, semantic and nested keyed initialization),064D9FF0 (whole insert/rehash/seed/publication),0699D430 (teardown) participate.
- Image064D9620 (including semantic),04090E10 (whole map publication) and nested064D9830 participate;064E8860 enters before first default decrement. Bootstrap06486730 zeroes both map headers/defaults/semantics (not allocated groups; it sets scalarCC65B28 to20.0f) and must precede all admitted readers or participate as writer.
- Acquire lock order: **world CPU borrow -> misc OR texfamily owner lock -> short descriptor/range capture**. No simultaneous misc+texfamily owner locks are required. Writer nesting carries one reentrant token into map helper/native construction calls; don't reacquire a nonreentrant world lock. No owner may call back into the world domain while holding its internal mutex.
- Never wait for GPU completion while holding an admitted CPU reader borrow or owner mutex. Capture both owned leases and all needed CPU inputs, release CPU borrow, then order/record/submit. World writer exclusion protects CPU addresses only until capture; native generation leases extend GPU lifetime. The064E8860 entry window is9 bytes including rel32 JNE: any original-body gateway must relocate that branch, preserve its non-stage1 return and not assume it is a stage1-only entry. On abort, drop unrecorded leases; preserve already recorded work's leases until actual completion.
- A broad bootstrap/shutdown callback can include allocation/upload waits. It must not be invoked under a render read borrow or from a callback which is waiting on that same job. The CPU lifetime task owns scheduler admission/drain integration, not this report. If its finished plan uses native immutable map publications instead, replacement must still capture the original key/semantic/default/null protocol under writer ownership; no unsynchronized initial snapshot is authorized.

## 6. Exact consumer service handoff (proposed, not implemented)

```text
capture_world_binding_pair(image, TitleProducerBorrow&, RegistrySelection,
                           ExactSelectedPassPublication) -> Result<OwnedWorldBindingPair>

OwnedWorldBindingPair {
  key: u64, origin: RegistryDefault | FirstType30Override,
  registry_publication: owned CPU-capture identity,
  buffer_sinks: { primary, optional_secondary_recording },
  parameter: BindingState<OwnedStructuredRead>,
  image: BindingState<OwnedSampledImageRead>,
}
BindingState<T> = NotRequested | SemanticDisabled
               | SelectedNull { semantic:u16, selection:Hit|DefaultMiss }
               | SelectedLive { semantic:u16, selection:Hit|DefaultMiss, value:T }
OwnedStructuredRead {
  buffer: Arc<existing OwnedBuffer>, root_generation, alias_generation,
  offset:u64, bytes:u64, stride:80, initialized_bytes:u64,
  layout:Structured, native_resource_access_identity,
}
OwnedSampledImageRead {
  owner: Arc<existing NativeImage>, backing_generation, view_generation,
  sampled_view, exact_float_format, image_type:1D,
  subresource:{COLOR,mip0,1,layer0,1}, content_publication,
  upload_dependency: existing recorder-compatible queue/completion receipt,
}
```

No numerical generation field mints a lease. These types are constructed only by the actual owners and coherent CPU capture; do not accept guest addresses masquerading as owned values. Match semantic+stage against the exact selected effect/readiness/pass publication and its resource-kind contract. Buffer semantic is a storage-buffer record array, image semantic is a sampled float image; neither proves shader access solely from its nonzero semantic number. Reuse the existing raster slot/resource-access services for that validation. Selected null actively clears; disabled leaves that semantic unbound by this operation. Pair acquisition is transactional: if required image fails after buffer acquire, return error and drop the unrecorded buffer lease, not half-bind stale material state.

`world_proxy::prepare_proxy` captures this pair while its producer borrow is valid, puts it in owned ProxyWork and never defers a raw record/map/root pointer. `world_visibility::prepare_item` consumes/derives the exact same captured ownership rather than repeating key lookup later or changing selection to default. Existing recording retains the resources, range declarations and upload dependency; native frame/submission completion retires them. A retained prepared pair can be reused only for the same CPU publication and selected pass/readiness; not across a map generation or effect publication change.

## Reproduction and limits

Run `python docs/engine/native-world-resource-contract/repro.py --source-root D:/SkylineVice` in an environment with the existing capstone/numpy dependencies. It verifies ELF hash, original FDE ranges, every getter, packed type initializer, constructor address-point load, singleton relocation and37 registrations; collects decoded map/factory direct references and raw functions; emits evidence and installer requests. This is read-only static extraction, not a unit/GPU/title test. `contracts.tsv` and `names.tsv` are handoff tables; names are queued, not canonical-IDA-applied.

## Routed engineering prerequisites

`t_f5999ba5` owns the diagnosed primitive-owner coherent acquires, initialized-prefix seed correction and generation-matched actual UploadPoint publication. It is dependency-linked into`t_b41a619e`, independently of the already-running shared CPU-domain diagnosis`t_37f7eab5`; this source research is its prerequisite. Parent owns shared wiring and integration. Do not release the world production/QA lane as if these service changes had already landed.

Final static extraction:37 registrations,36 distinct registered factories/receivers,37 closed receiver identities including post2E (38 registration/receiver rows including duplicate type25),115 raw FDE functions,58 contract rows,122 queued names,32 hook/symbol requests (16 entry/fingerprint requests plus16 globals). Independent Reviewer-Claude verified the ELF and core claims and reproduced the pre-correction extractor output; reviewed corrections were applied and the extractor rerun. No second full review or runtime verification is claimed.

Full producer/consumer **runtime readiness remains false** until the CPU domain and owner acquire/upload-completion extensions are installed and independently exercised by integration QA. These are engineering dependencies with concrete scope, not requests for the user to supply binary semantics. No live selected key, mounted pmt contents, shader-stage admission, nonempty command recording or GPU completion was observed by this task.

## Owner implementation handoff

The existing-owner service extension is documented in [implementation-handoff.md](implementation-handoff.md), with exported coherent acquire APIs, the exact tracked-upload composition hunk, compile/build receipts and unexecuted integration regressions. [consumer-selection-regressions.json](consumer-selection-regressions.json) carries reserved-consumer selection/sink vectors. Neither document is a claim that the real CPU borrow, world recording or upload dependency consumption is installed.
