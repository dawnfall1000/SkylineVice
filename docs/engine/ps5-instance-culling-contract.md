# Scheduled InstanceCulling: retail producer contract

## Live implementation on 2026-12-12

The scheduler prepares the shared table at the 024A0070 callback. It groups filtered source pairs by technique and variation and builds the packed row map at +68h. Each word combines a 29-bit cursor with a three-bit shift. Only rows with low 15 header bits equal to 1 enter this map.

### Indexed instance inputs

The native work list indexes a separate buffer of eight dwords per item in source-pair order. The fields are group lane base, source count, source kind, location, byte stride, first argument row, row count and owner +98h. The last field originates at 028C6F8A and is still untyped. Kind 0 denotes an absent source. Kind 1 uses a byte offset into the frame's deduplicated CPU array upload. Kind 2 uses an index into a CPU-side list of engine resource identities that still need native views. No engine address enters the GPU record. Deduplication is local to the batch and requires the same source address, count and stride.

For kind 2, the draw and culling paths both read the resource's +28h alias. The scheduler captures this identity while it owns the batch, then acquires the native structured allocation under the existing view owner lock. The alias must name the same resource and generation with matching stride, a fully initialized whole view and enough space for the source count. Successful leases stay with the frame. An unresolved reference retains its index with no lease. Neither a missing alias nor a failed range check authorizes a substitute buffer.

| Mounted CS | Direct address instruction PC (hex) | Source stride |
|---|---|---|
| 619, 624, 625 | 104 | 64 |
| 621 | E0 | 64 |
| 629, 639 | B4 | 16 |
| 634 | 12C | 16 |

The resource at source +68h takes precedence over +78h. The same choice appears in the draw at 001A9560 and 001A9C98. The shader's direct path scales the lane index by six or four bits. The two full-width CPU array loads are 001A9737 and 001A9E9D. A failed copy prevents publication of the input buffers, while the independent clear and dispatch setup remain valid.

The original 92-byte record starts at owner +60h. The draw-item producer initializes +8h through +24h before setting owner +A0h bit 22. The scheduled job supplies additional values. Three objects have distinct +68h fields.

| Object | Meaning of +68h | Evidence |
|---|---|---|
| Source | Primary engine resource | 024A16AB |
| Owner | Per-element mesh header counts, byte length at +70h | 028C7EA2 and 028C7F5F |
| Shared table | Packed argument-row map | 024A1176 and 024A2D96 |

### Mesh list reconstruction

For shared owners (owner +A4h mask 4 clear), +88h takes precedence over the per-element counts when present. Its 12-byte entries have two forms. At 028C781D a zero leading word precedes the count, with no established third word. At 028C7947 the first word is already a console descriptor index, followed by flags combined with the rounded group count and the low 15 mesh header bits.

The scheduler walks the four payload lists once per item. The pair at 028C7B9B/9F retains the same payload loaded at 028C76E0. It publishes one span per native record with list kind, first element, element count and the multiplier from record +20h. Detailed triples identify the engine root at 028C7910 before the +28h alias is translated. Native IDs start at one. Zero selects the count-only path. Material class 3 removes bit 24 from the flags.

For each detailed element the charge is ceil(count / 64) times the multiplier. At 028C7735 the producer combines the current and previous nonnull lists and keeps the maximum. Empty lists break adjacency, missing lists do not. If the maximum exceeds capacity, 028C7D51 rewrites the entire item as simple triples before publication. The native builder delays ID assignment until after this decision.

### Zero work-record capacity

The unsigned branch at 028C7D4B keeps the original triples when charge fits capacity, including equality at zero. The initial simple path clears the ID at 028C7807. On overflow the four loops clear IDs at 028C7DDD, 028C82AD, 028C833D and 028C83DD before testing for a mesh. They update only the first two dwords. The native builder explicitly zeros the unused third dword. Capacity alone cannot prove that a batch contains only simple triples.

The mounted programs read the first two triple dwords together. For CS621 the first such load is at shader PC 614h. The comparison at 620h tests the first dword against zero. A zero ID takes the branch at 624h to 6D0h, skipping the work reservation, selection increment and four-dword work store at 6C0h. The argument update at 6E8h remains reachable.

The static walk follows both edges of conditional branches, except in the simple case where it takes the zero-ID edge at each verified load, wait, comparison and branch sequence. Counts refer to distinct instruction PCs. These are control-flow bounds, not dynamic invocation counts.

| Program | Code hash | All reachable PCs | Simple PCs | Work stores, all / simple |
|---|---|---|---|---|
| CS619 | 81cef02d99e11681 | 3736 | 2763 | 28 / 0 |
| CS621 | 0a1704d6bc4a1989 | 2247 | 1274 | 28 / 0 |
| CS624 | d1e36b9885a22bad | 4289 | 3177 | 32 / 0 |
| CS625 | c1cb9815439f90d2 | 2008 | 1869 | 4 / 0 |

CS619, CS621, CS624 and CS625 use this proof at their mounted code hashes. With zero capacity, no work buffer, only [0,count,0] triples and descriptorBindingPartiallyBound enabled, omit the work descriptor at 9, 6, 12 and 12 respectively. Keep the remaining descriptors populated. Cache the two layouts separately. CS629, CS634 and CS639 have no optional work slot. The CS621 GPU test compares simple output with and without the descriptor and checks detailed output with the full layout.

Phase 22 uses the worker depth view and the shared pyramid pair from the same frame and image generation. Phase 35 still requires its matching work receipt. Record in scheduler order and finalize mapped rows with CS671 after the last scheduled dispatch. On world72zcv phase 22 ran CS619, CS624, CS625, CS629 and CS621 without a charged split. The absence of CS664 and CS665 is expected for those simple lists. Phase 35 used two charged flushes in that boot.

The phase 22 table on world72zcw selected bank 2 with neither a root nor an alias. Represent this as an empty runtime UINT bank only for the verified zero-capacity simple list. The shader count is zero. The lowered select_image still loads descriptor zero for OpImageQuerySize, so the Vulkan layout has one addressable R32_UINT element. The slot < count predicate prevents any texel fetch. Keep this allocation with the frame receipt and recheck the bank at consumption. Charged work still requires the retained reset, flush and live output identities.

### Depth pyramid parameters

In the mounted CS619 metadata the bank occupies the first user pair and side indices 0 and 2 occupy USER[2] and USER[4]. The offsets below are bytes. The side records encode offsets in qwords.

| CS619 binding | Side and field | Hash | Engine input |
|---|---|---|---|
| 3 | Side 2 F +50h | 07487391 | The 480-byte projection block. Shader PC C64h reads its matrix at +160h. See camera_constant_blocks in startup_output.rs. |
| 5 | Side 0 A +100h | CA14DCC1 | One 20-byte structured record. Shader PCs E90h and EA4h load the pair and product at +8h and +10h. |

0299799A publishes the latter semantic at 0B3EFDCA. The original 009331C0 selects one of two or three rotating entries at 0093322E using the shell at 0B9C7D58. Entry +38h supplies two unsigned 16-bit dimensions, widened to dwords. With TLS flags at -F0h, mask 6 selects the indirect frame serial at 0E7C53C8 instead of 0E7C53BC. Mask 26h selects the signed index at scheduler 0E6B6F90 +5Ch when nonzero and +58h otherwise.

009332CB reads x and y from 0D6FF298 with a 16-byte stride. 00933317 reads scale from 0D6FAC00 with an eight-byte stride. The original computes (y × x) × scale with two single-precision multiplies. 00933383 publishes a transient pointer at 0B3EFDD0. The tail call to 00933580 passes size and stride 20. The native producer needs owned bytes for the active job and a verified camera publication for the same view.

### Culling camera projection

The work camera is the pointer read at work +8h by 024A0486. The selector comes from phase +8h at 024A01F7. Both direct and async paths skip activation for phases 18 and 86. Those phases inherit an earlier binding and the native capture leaves it unresolved. The mask at 024A064A and 024A087A selects phases 22 through 28, 48 and 85 for an embedded camera. Its address is 0BE85980h + 3820h + 3360h times the signed bank index. The index is the dword at 0BED0A50h XOR one when worker TLS flags at -F0h have either bit of mask 6 set. Otherwise the index is the original dword.

The normal work camera can reuse the previous activation when equal to TLS -20h. The cascade path forces activation. The native job snapshots the selected camera without mutating TLS. At 024A0929 byte C+716h selects the inputs for the explicit async publication.

| Mode | Transform | Projection | Origin |
|---|---|---|---|
| 1 | C+240h | C+280h | 16 bytes at C+400h |
| Other | C | C+40h | 024A37AE through 024A37FB produce negative zero in x and y and zero in z and w |

003ECF30 packs the two blocks. The projection product at +160h starts at 003ED164. The 480-byte copy at 003ED389 joins semantic 0E3D1D12 at 003ED396 and the slot pointer at 003ED3C0. CS619 reads this product at shader PC C64h. The native producer reuses camera_constant_blocks and holds the projection upload through the frame fence.

### Phase constants

0645C760 registers 06447AD0 for the phase. It reserves 0x3CC bytes and publishes the pointer at work +150h. The worker input and shared phase input are distinct. The latter follows 0D65C1D0, phase +760h and work +150h with a fallback at 0BF04578. The former has no fallback on a missing publication. Native uploads preserve initialized ranges with holes zeroed. Two texture slots at +39Ch and +3A0h are excluded. CS619 checks the second at PC D3Ch and loads the first at PC D5Ch on the zero-secondary path. Both image identities must be resolved at the producer before shader use. An absent native texture cannot be inferred from a zero console slot.

### Phase image ownership

The worker calls 066FFB80 with the phase type. Type 35 and types 65 through 83 use bank zero. Types 22 through 28, 48 and 85 can use bank one. On the normal TLS path the shifted word must be at least two, the float comparison must avoid ordered zero and bit 0x40 at +8Ch must be set. Remaining types use route two.

| Route | Selection before conversion | Additional sampled record |
|---|---|---|
| 0 | 06448A08 reads the selected bank lane's +28h | 0B3EFCA0 with backing at wrapper +8h |
| 1 | 06448A08 reads the selected bank lane's +28h | None |
| 2 | 064488FA reads the default object's +28h after 064488ED | None |

0645C53E starts a fresh list after fallback publication. The two view loads capture the engine image and the block in R12, then replay stock. The native registry replaces an old entry before acquisition. A late completion can update only its own capture. The scheduler retains the selected worker and shared captures with the batch, excluding the shared fallback even if its address was reused.

01BC7B3C publishes the companion wrapper at 0B3EFC98. The engine reads wrapper +8h, then backing +28h, and publishes the resulting whole view at 0B3EFCA0. Both mip constructors also use wrapper +8h. For each primary the selected object itself is the backing.

The texture bank checks the sampled role, generation, backing identity and mip and layer ranges together. A retained view keeps its allocation alive. Sampling still requires evidence of the last writer, layout and visibility. Consumers of CPU uploads continue to require a matching content receipt.

### Optional per-instance bitset

024A1706 loads owner +20h. A null wrapper or null first qword leaves the item +34h sentinel at 0xFFFFFFFF. Otherwise 024A1717 subtracts the arena base from that first qword. Four mounted programs read a packed bit per source lane. The word address is the byte offset plus four times (lane >> 5). The bit test uses the low five lane bits. Capture the underlying bytes before rebasing and preserve the absent case separately from offset zero.

| CS | Item +34h load PC | Mask word load PC |
|---|---|---|
| 619 | 188h | 1C0h |
| 621 | 164h | 19Ch |
| 624 | 1DCh | 2E0h |
| 625 | 2A8h | 2E4h |

The native upload keeps one byte offset per record and packs the words separately. Repeated references share bytes only within the batch and only for the same address and rounded extent. Zero lanes and the three programs without a mask load do not follow the wrapper. Branches can bypass the shader test even when the data is present.

### Per-item constants and rows

The references in the original 92-byte item are arena offsets. The native scheduler follows the engine pointers before conversion and uses record order to index the following storage buffers.

| Item field | Engine input | Native addressing |
|---|---|---|
| +8h | Owner +10h at 028C73B5 | 140 bytes per record. The first byte is at 140 times the native record index. |
| +24h | Owner +58h at 028C7274 and count +50h | One pair of byte offset and count per record, followed in a separate buffer by 24-byte rows. Missing rows use 0xFFFFFFFF and zero. |
| +34h | Owner +20h wrapper's first pointer | Optional bitset above. |

028C73C2 through 028C73D6 clear the entire constants block. Source +30h supplies a vector, followed by two three-float vectors from source +10h and +20h. Constants +84h holds the row count excluding the sentinel. Constants +88h holds owner +74h. This last field supplies the first shared argument row on the 028C72F4 path.

028C72A4 repeats the source +48h array of source +40h rows four times for phase types 22 through 28, 48 and 85, once otherwise. 028C72D0 and 028C72D6 clear the first 20 bytes of one extra row. The snapshot reads through that prefix and leaves the last four bytes zero. CS634 loads item +8h and +24h at PCs 48h and 50h, reads constants +68h and +84h, scales their sum by 24 and issues an atomic compare-exchange at A4h through the writable binding at USER[2]+1150h. The dispatch needs a writable row range and visibility to later consumers.

### Lane output addresses

028C7038 multiplies source +8h by the repeat count. 028C7050 reserves four bytes per scaled lane for each enabled output. 028C7B11 publishes four offsets from owner +28h through +40h at item +0Ch through +18h. 028C7B26 publishes the optional fifth from owner +48h at item +1Ch. Null slots remain 0xFFFFFFFF. In CS619, PC 21CCh loads the first offset into s38. PC 23A8h adds s38 to the lane byte offset before the dword store at 23ACh. A native allocation alone establishes no written values.

### Group and work-list order

The retail lookup at 024A1466 starts at bucket zero. Each 0x210-byte bucket has 16 tags and 16 32-byte slots. Lookup compares both technique and variation. On insertion, 024A1A2E finds the lowest free tag and 024A1AB2 writes the pair. The first resize threshold is floor(1392/100) = 13. For seven distinct combinations in an empty table the forward scans at 024A2159 and 024A279A therefore give first-seen order. 024A187F appends owners in pair order. Existing keys or a resize would require separate evidence.

The native schedule stores a contiguous index list with offsets in dwords. The first lane resets at 024A2358 per group. Charge and range cross group boundaries. An over-budget addition leaves the item pending, even on the first item of a new group. Calls at 024A23CB and 024A2409 flush prior work. 0634F158 and 0634E739 reset charge and bounds before the same group resumes at 024A2439. The final flush follows the last occupied slot. The frame retains the uploaded list and a separate device-local array of 16-byte output records sized by capacity.

The mounted CS619, 621, 624, 625, 629 and 639 load the record lane base and count from +3Ch and +40h at PC 38h. CS634 performs this at PC 40h. The engine writes them at 024A17DB and 024A17D3. Before dispatch the shader must resolve native indices to typed records. Feeding these indices directly to the original arena byte-offset load would address unrelated data. Source +68h selects the descriptor route (record +28h) or the direct data route (+2Ch). The argument location at +58h must follow owner +74h in units of 16-byte rows.

### Read-only item data and work lists

The CPU schedule retains record indices. 024A24D1 subtracts a byte base before 024A24F0 broadcasts the offset. 024A253E writes one dword per workgroup. CS619 and CS621 load the work-list dword at PC 2Ch and use it to fetch the two words at item +3Ch via USER[2]+560h at PC 38h. Native upload therefore converts each record index to 92 times the index. The segment start remains an index into the work list. The work list and the read-only storage buffer are separate bindings.

The native read-only buffer begins with 23 dwords per item, in filtered pair order. The remaining sections are worker and shared phase constants, per-item constants, direct instance bytes, bitset words, count lists and triples. Section starts are four-byte aligned. The CPU builder does not copy an original 92-byte item.

| Item fields | Native meaning |
|---|---|
| +0h, +4h, +8h | Byte addresses of worker, shared and per-item constants in the read-only buffer |
| +0Ch through +1Ch | Five optional offsets into the writable lane region |
| +20h, +24h | Scaled lane count and writable item-row address |
| +28h, +2Ch | One-based structured view ID or zero, and direct read-only byte address or 0xFFFFFFFF |
| +30h, +34h | Unused by the seven mounted variants and set to 0xFFFFFFFF, then optional bitset address |
| +38h, +3Ch, +40h | Owner +98h, group-local first lane and source count |
| +44h, +48h | Triple source key and direct byte offset. Structured IDs carry bit 31. Direct data uses native buffer slot zero. |
| +4Ch, +50h, +54h | Triple offset, list length and count-only offset. Unused offsets are 0xFFFFFFFF. |
| +58h | Writable argument region start plus 16 times the first argument row |

Slot zero of the runtime buffer array is reserved for the read-only buffer. Structured IDs index retained native leases starting at one. Mesh triple IDs belong to the separate mesh resource list. Phase image IDs follow worker then shared selection, deduplicated by backing key, generations and native view. CS619 accepts zero for the primary but tests the companion against zero. A companion must therefore use a nonzero slot. The original snapshots remain masked. The native indices live only in the upload copies.

### Writable culling storage

Every program writes through USER[2]+1150h. The [mounted pipeline check](boundary-coverage/world62.md#mounted-compute-pipeline-check) links three CS621 operations to this one storage buffer. The native layout packs the following regions in order.

| Region | Byte start | Length | Initial contents |
|---|---|---|---|
| Indirect arguments | 0 | 16 × argument rows | [0,1,0,0] per row |
| Item rows | End of arguments | 24 × total item rows | Repeated source data and sentinel |
| Lane outputs | End of item rows aligned to four bytes | Sum of distinct lane extents | GPU writes only |

The CPU span tables stay relative to each region. The uploaded tables add their region start to each present offset, preserving 0xFFFFFFFF. The frame retains the device-local buffer and its upload source. A copy initializes only the first two regions. The transfer barrier makes that prefix available for compute reads and writes and indirect reads. A later compute-to-consumer dependency is still required for shader writes.

CS619, 621, 624 and 625 also use USER[4]+10h, +20h and +30h. A controlled CS621 dispatch corrected the earlier interpretation of the two atomic operations. PC 65Ch allocates work records from the dispatch counter through +10h. PC 694h updates selection at the argument row index through +30h. PC 6C0h stores four dwords through +20h. CS624, 625 and 634 also write through USER[4]+40h. CS624 at 56F8h and 5700h and CS625 at 2928h and 2930h perform an atomic OR and unsigned minimum at offsets zero and four. CS634 performs those operations at 210Ch and 212Ch. The +40h target is the current write view of the billboard instance bank. The native lifetime and initialization must cover the atomic operations. See [billboard writes](#billboard-writes).

### Mounted CS621 bindings

The pass 2 code hash is 0A1704D6BC4A1989. All eight bindings are storage buffers in set zero. Push words 0 through 5 are unused after descriptor lowering. Word 6 carries the segment's first lane. Words 7 and 8 give the selection and work-record strides in bytes.

| Binding | Original resource | Native content |
|---|---|---|
| 0 | USER[4]+0 | Work list starting at the selected segment |
| 1 | USER[2]+560h | Read-only item table and inputs |
| 2 | Dynamic buffer array | Read-only buffer at zero, then the retained structured sources |
| 3 | USER[2]+1150h | Writable arguments, item rows and lane outputs |
| 4 | USER[4]+10h | Table +58h dispatch counter, initialized to [0,1,1] |
| 5 | USER[4]+30h | Table +50h selection dwords |
| 6 | USER[4]+20h | Table +48h work records, 16 bytes each |
| 7 | Transformer metadata | Number of buffer descriptors, then a byte stride per element |

With one direct source and a simple triple the GPU incremented argument dword zero and item-row dword one, then wrote FFFF0000h at the selected lane. With four repeats and the triple [1,03000002h,65] it incremented four row counts, wrote four lane values and produced eight work records. Moving constants +88h to three moved the four selection increments of 65 to indices three through six. The counter advanced to [8,1,1]. Changing first lane and item +3Ch together from zero to 64 preserved the result. These are offscreen observations on controlled inputs. Earlier groups in a live batch can change the initial counter and selection state.

The recording retains native buffers until its fence retires. Lookups use the frame generation and table address. The +38h argument template starts as [0,1,0,0] per row. The selection allocation at +50h holds one dword per row. The mounted meshlet_culling programs establish two independent initialization writes.

| Pass | Retail evidence | Native recording |
|---|---|---|
| 11 | 024A0C86 and 024A31BF select CS663, hash 6293c1dfa99c200a | Clear exactly (table[+30h] >> 4) words when +50h is present. Make transfer writes visible to compute. |
| 10 | 024A0F71 and 024A3436 supply +58h to CS662, hash 31a60d6303b29a4d | Update the first 12 bytes of one 32-byte record with [0,1,1]. Leave the tail untouched. Make writes visible to compute and indirect reads. |

Both queues select through the mounted technique. The native path checks registration, stage and program hash before replacing either write. The two transfers address separate allocations. The instance shader uses the declaration retained at 02996EE2 in startup_row180_next. Resolve it by image, effect name and object pointer at 0BF6EC48. The scheduler continues to report skipped work until the actual cull, dependent meshlet passes and proxy draw are connected.

## Historical baseline

All locations are ELF VAs; PE RVAs add `0x10000`. Coverage was checked against the untouched relinked baseline and `ps5-boot-native-menu-r21-r22b` from `ed8fdf9`, not inferred from the census. The installed PE traps at `024A0420` and at aggregate reader `024A1815`. It detours the optional billboard-bank read `024A2612` and shared effect registration `03948FC0`; the call at `02996EE2` itself remains stock. None of those installations records a native InstanceCulling dispatch. The existing billboard arm must retain precedence for the supported ownership states; its nonempty native branch is still guarded.

## Observed and static edges

- **Stock observed:** `menu-x1/report/boundary-hits.tsv:440–446` samples `RunScheduledComputeItemJob (024A0070) → BuildScheduledComputeItemBatches (024A0420) → 00226E30 → sceAgcCbDispatch`, with additional direct/setup and later indirect dispatches from the same job. Samples contain return/breadcrumb PCs, not per-stage identity. In x1-long, the provider program/FXDB join independently identifies `InstanceCulling/Prop:0`, technique 0, pass 0, family-5 ordinal 619, key `b1cb6dc5cf83a872`; `InstanceCulling/Slod:0`, technique 3, pass 18, family-5 ordinal 634, key `1d63f69627d8044a`. Both original stage headers encode `64×1×1`. Queue `0x20` submission `8890` is directly logged for Prop; no equivalent Slod submit join is available by log adjacency.
- **Static:** `014A7DE5` takes the callback address and `014A7DEF` publishes it. `024A01FE` calls the producer with the owner and the worker's `+8` value between virtual entry/exit callbacks. Return is `024A0203`, then worker `vtable+0xA0` at `024A0209`. These callbacks are not GPU completion receipts. The producer's zero-item gate is `owner+0x196`; nonempty walks `owner+0x160` as 16-byte slots at `024A1038`, skipping absent second qwords. `024A143C` selects a technique; batch search key includes type/variation and the selected byte. `024A187F` appends the engine item pointer. The appropriate cut for a complete replacement is **before** `024A16A8` first translates the item's source into console indexes/offsets (with the whole-producer guard still present). Bypassing only the call at `024A26A3` would leave earlier console resources and commands live.

## Verified CPU segment and state

`S = owner[+0x158]` in the relevant branch at `024A1C24`. The list reservation (`024A2222..024A232F`) uses atomic packed ring cursor `0E639E68`, base `0E639E38`, size `(batch[+0x1C] >> 4) & ~3`, and an original pressure path with `INT 41` at `024A2283` before retry. The native planner does not reserve guest space, update guest state, or decide the refill/pressure policy.

1. In `024A2439..024A2571`, compute candidate `S[+8] + item[+0x94]`; break on unsigned `> S[+0x40]`, without consuming the rejected item. Accepted items update the charge, minimum `item[+0x74]` and maximum `item[+0x74]+item[+0x50]` in `S+0x08/+0x0C/+0x10`, even when the item contributes zero groups. `S+0x08/+0x0C/+0x10` is initialized/reset to `0 / 0xFFFFFFFF / 0` on the observed static paths, including `024A0A7E` and `0634E739`'s empty branch.
2. Group contribution is `ceil(f32(u32(source[+8])) * 1/64)`. The engine copies `source[+8]` into record `+0x40` and reads `0x09C7D530 = 0x3C800000`. Each list entry covers **one workgroup**. The CPU planner appends one record index per contribution. The upload converts each index to a byte offset in the native 92-byte item table. CS621 binds a separate segment list at offset zero so a segment can start at any dword regardless of the device's storage-buffer alignment.
3. Zero list length branches to `024A26DF` without binding or dispatch. Otherwise `024A25AA` binds the list by `0BF6EC44` with byte length `4*groups_x`, stride four. The optional billboard view is selected by type `0x23/0x53` or the stock unsigned test of `(type-0x41) <= 0x11`, a nonzero parameter `0BF2AF38`, and the active bank gate in `S`'s neighboring global `0BF2AF40`. `024A2624..024A266F` computes `((effect.technique[batch.technique] >> 15) & 0x1FF)+batch.variation`, indexes the 24-byte pass record, and uses byte 5 to select family 5. Context `+0x68` selects the program, `+0x78` receives accumulated lane offset, and `+0x168` dispatches `(groups_x,1,1)`. It does **not** round up a second time. `024A26A9` commits `old_lane_offset + 64*groups_x`, reloads batch state, then loops or advances to the later phases. Validated native planning rejects overflow rather than publishing wrapped/bad ranges; this is not a guest failure continuation.

## Resource roles and publication still owed

| Engine input | Evidence at producer/first use | Status |
|---|---|---|
| `item`, `source=item[0]`, `record=item[+0x60]` | `024A16A8..024A1862` selects `source[+0x68]` resource or `source[+0x78]` aggregate backing. Record `+0x04` selects `[[0D65C1D0]+0x760]+0x150` contents or fallback global `0BF04578`. Optional `item[+0x18/+0x20]` populate `+0x30/+0x34`. Preferred span `item[+0x88]` covers `12*floor(item[+0x90]/12)` bytes; alternate `item[+0x68]` covers `4*(item[+0x70]>>2)` bytes. Optional `record+0x58` is selected secondary base plus `16*item[+0x74]`. | Allocation extents, texture/frustum/LOD/material data meanings and shader load/store mapping not all known. Never bind the historical full aggregate arena. |
| `S[+0x48]`, capacity `S[+0x40]` | Producer selects `0BF6EC58` at `024A1EDB`/`024A2042`. `024A0A55..7A` publishes `+0x48` from independent scratch ring `0E639E50` with `16*capacity` reserved. `0634E76B..7DF` applies a stock sync helper and carries the same pointer into the later phase. | Sharing and backing length established; element interpretation, exact writer and access masks still open. |
| `S[+0x50]`, byte span `S[+0x60]` | `024A1F63..024A2127` selects parameter `0BF6EC5A` and describes `bytes>>2` dwords. `0634E80A..84A` / `0634EBCE..EC44` uses same pointer and length in later binding; also checked again at `024A2881`. | Shared range established, but not a proof all bytes are written by cull or of layout/draw readership. |
| Optional `S[+0x58]` | Parameter `0BF6EC56` binds a one-entry buffer at `024A1E4D..024A1EDB`. The preceding `024A0F78 → 063EE7A0` binds the **same pointer** to a different stage in the `0BDB0488` pass family (not the InstanceCulling effect) and issues a direct setup dispatch. `024A287C → 0634E710` saves `S[+0x58]` in its `-0x80` local at `0634E7D5` after the side-dependent sync helper, and `0634EF62..6D` passes it directly to `sceAgcAcbDispatchIndirect`. | First GPU indirect argument consumer proven: 12-byte group triplet from byte 0 of this selected pointer. Exact stores (setup, cull, intermediate), GPU publication barrier and timeline/label still open. Preserve as a GPU dependency, not a CPU readback. |
| Later `S[+0x68]` | `024A2881..289F` requires `+0x50` and `+0x68`, then later direct dispatch at `024A2C95`; `S+0x70` is converted from byte count toward dwords and groups. | A neighboring dispatch, not evidence that Prop/Slod write this pointer or proof of its eventual draw consumer. |

Static stock sync calls in `024A1D05..024A1D77`, `0634E79D/7CC/85F` and around `024A2881` are ordering leads, not Vulkan barriers. The witness is for a stock capture: it samples state, the selected stage object and the argument pointer passed to the indirect reader; additional per-stage rooted resource/operation data are needed. Identify every native slice and its writer, lifetime owner and next consumer. Once `+0x58`'s final compute writer is established, retain that slice to native completion with storage plus indirect usage and an explicit compute-write → indirect-command-read dependency; do not infer remaining barriers from proximity or the CPU callback's return. The frame fence/heartbeat path in `target/handoff-watchdog-x1.md` is a queue-level observed dependency, not a precise per-slice retirement receipt.

The offline provider module resource surface contains a guest address/pagetable mapping and descriptor tables; that is discovery evidence only, not a native shader interface. No Vulkan shader or pipeline is introduced without a semantic shader lowering or a local stage transformer that generates native resource bindings for both variants and preserves observable outputs. The pure Rust planning function is not called by either guard. Native prebuild and dispatch, the writer/reader queue chain, and the x64 detour on the engine path remain open.

## Billboard writes

At 035099DE the engine creates the rotating bank at 0BF2AF40 with eight-byte entries and capacity rounded up to an even count. 035099E7 resolves 72BE9840 class one, mounted side 2 C offset 40h for CS624, CS625 and CS634. The 024A25C9 path runs for phase 35, phases 65 through 82 and phase 83. For a negative slot word whose stamp differs from the renderer epoch, 024A26F1 updates the slot with a compare-exchange. The current write view at 024A2612 is shell +58h indexed by the low nibble modulo three or one depending on bit 3 of flags at +54h.

Job 66 instead increments the index at 0134F89F before taking the modulus. Its 0134F8B4 therefore selects the next slot in three-slot mode. The normal world65o enqueue snapshot showed slot zero, three slots and 801 entries. It does not show the later slot advance. The legacy semantic ID was zero. The [verified producer mapping](boundary-coverage/world65o-verify.tsv) links the engine inputs without requiring that ID in the Vulkan path.

The shader selector hash 6AC710C2 resolves to billboard_nobump technique zero, pass zero, CS58 with FNV-1a E26C9A82753A3782. The mounted stage reads the count at byte 48 of the 68-byte EED2A2AA block. Valid lanes store [0,3840] at stride eight through 72BE9840. Dispatch 0134FBBE uses ceil(count/1024) groups. The CPU mirror at 03509A6F gets the same pair. A reset on the wrong slot could erase the atomic results before their reader. Local audit evidence is target/world65p-bb.log and target/world65p-clear.asm.

## CS624 input ownership

The mounted InstanceCulling technique 1 variation 0 selects stage 5-624, hash D1E36B9885A22BAD. It has 16 bindings, a 64-lane group and ten push words. The last three words describe strides of 4, 16 and 8 bytes at bindings 11 to 13. The sampled array moves to binding 6, with the corresponding count at 15. The source array stays at 2 and its stride table moves to 14. Bindings 9 to 12 continue the shared writable, dispatch counter, selection and work records. Do not reset those between CS619 and CS624.

| Binding | Side record | Engine producer and read |
|---|---|---|
| 3 | A +590h E9DA8713 | 064D3BBF selects this hash. 00924A16 reads the extra geometry pointer 0E639E18 and byte capacity 0E639E20. 00924A2C passes stride 48. CS624 PC 14C loads the binding. |
| 4 | A +190h 9EA6D244 | Index 20 in 09E1F270, capacity key BDD12C78 at 09E1F1A0 and stride 76 at 09E1F250. 0653BF4B publishes the owner at 0BF8F520. 0092493F reads the owner and 0092494B reads its data pointer. CS624 PC 188 loads the binding and PC 194 scales by 76. |
| 8 | A +90h 9FC191E6 | 038E7200 creates the single-record 44-byte structured ring at 0C02F0F8. 0092C890 uses the serial, flags and stamp to select an entry and the view at +28h. CS624 PC 250C loads the binding. |
| 13 | C +40h 72BE9840 | The current write view described in [billboard writes](#billboard-writes). CS624 PC 56D4 loads it before the two atomic updates. |

The geometry owner and range evidence distinguishes byte capacity from row count. An arena lease keeps allocated storage alive. A live read also needs a stable generation until GPU retirement or an immutable snapshot of the CPU-produced span taken at the publication boundary. Local mounted evidence is in target/world63u-stage.txt and target/world65o-side.log.

## LOD culling inputs

[Verified PS5 producers](boundary-coverage/world65v-names.tsv) and the [normal boots](boundary-coverage/world62.md#world65v-and-world65w-first-capacity-flush) establish the bindings below. The shader code hashes are FNV-1a over the locally mounted stage bytes, distinct from the FXDB keys. All three use 64 threads per group.

| Stage | Technique and pass in effect | Code hash | Push dwords | Source array | Sampled array | Writable bindings |
|---|---|---|---|---|---|---|
| CS629 | 2, 12 | 943BD14AEA9FE87D | 7 | 2 | 9 | 11 |
| CS634 | 3, 18 | B75A4E71CD0B7FF2 | 9 | 3 | 9 | 2 and 12 |
| CS639 | 4, 24 | EF972F397E36F482 | 7 | 2 | 9 | 11 |

All use variation zero. Binding 0 selects the per-segment offsets, 1 the read blob, 8 projection and 10 depth parameters. The final two bindings are the source stride table and image count. The first seven push words include the lane base at index 6. CS634 adds strides 64 and 8. None of these three stages declares the work-record array or its counter.

| Input | CS629 and CS639 | CS634 | Producer and lifetime |
|---|---|---|---|
| E9DA8713 | 3 | 5 | Same frame snapshot as CS624 binding 3 |
| A6EF772F | 4 | 6 | Geometry row 7, key 19E760AA, stride 64. Frame snapshot of 320000 bytes in world65v |
| E836D48C | 5 | 7 | 02996E31 publishes a pointer to a ring. The [writer](boundary-coverage/world65v-lod.c) closes on the selected child at 0132110E. The native lease retains its initialized 248-byte buffer |
| 8540E9C4 | 6 | — | Geometry row 16, key F632DB1E, stride 912. Frame snapshot of 2736000 bytes in world65v |
| 4F7B90DF | 7 | — | 0149CD70 publishes a per-frame pointer at 0BF8F380. The 2000-byte CPU copy at 0149CD7A matches 125 rows of 16 at 00925BF8 |
| 81E387CC | — | 4 | 035098EC creates 1024 supplemental records of 64 bytes. 00926719 selects the root at 0BF2AF00 and the embedded view at +28h |
| 9FC191E6 and 72BE9840 | — | 11 and 12 | Same initialized frame record and atomic output as CS624 bindings 8 and 13 |

In world65w, 7465 of 7854 groups were recorded. The eighth segment still needs 389 groups of CS621 after the 32768-record capacity flush. The current recorder does not reuse that storage before the meshlet work is consumed. The CS664 direct reservation and CS665 indirect consumer are unrecorded. Their local reflection and ISA are in target/world65v-side.log.

The capacity array at 09C89660 is [32768,8192,0,0,0,0,0,0]. The live 32768 value read by batch::prepare implies index zero for this batch. The separate output limit at 09C8FF80 is 262144 for both populated slots. The default reflection dump for CS664 omits the native unsigned texel hint. The existing startup_sv_pixel_binding::lower_pass_stage_with_features applies it to USER[0]+10h for the verified code hash. Validate numeric classes separately from SPIR-V validation before recording CS665.

## Charged meshlet flush in phase 35 (world65x)

Job 65 enters 02E33470 through 02E33460. The loop at 02E334B6 visits eight potential counter views at 0B3F59C0. Pass 18 (CS670) writes a zero dword per populated view. The native recorder uses a four-byte Vulkan fill bracketed by buffer dependencies. It retains the reset generation for the culling consumer. The output bank at 0B3F5A50 is distinct from these counters.

At 0634E710, table +4 chooses the pipeline, +8 holds the charge, and +C and +10 bound the records. Pass 12 (CS664) reserves output using the counter and the table +50 selection buffer. Its push words are [0,0,0,first,end-first,capacity,4,4]. The dispatch at 0634EB5A covers 64 rows per group. Pass 13 (CS665) consumes the selection as unsigned texels, reads work records at +48, writes arguments at +38 and the selected output bank, and dispatches indirectly from +58. Camera mode +714 and projection +716 are separate fields. At 0634EFEB pass 10 restores only the first three dispatch words to [0,1,1] before storage reuse.

CS621 packs a source index in the second work word and a mesh index in the low 21 bits of the first word (PC 508h through 68Ch). CS665 resolves both through the same storage array (PC 80h through 148h). Slot zero holds the packed blob. Source leases occupy 1 through N. Mesh IDs begin at N+1, with zero preserved for simple records. This rebasing occurs when serializing inputs, before GPU culling.

Recording these commands alone establishes neither pass 19 finalization nor submission. The consumer at 001AE14C still needs the selected GPU row and the draw at 001AE1E2 needs the corresponding indirect arguments.

## Portable CS665 depth gathers and CS671 finalization (world65y)

The mounted stage 5-665 hash A8FD95929BAB9D49 selects a specialized lowering. PCs A18h through A88h form an integral mip in v16 by taking ceil(log2(span)), subtracting one or two and bounding the result below by zero. PCs B34h, B9Ch, C08h and C6Ch gather red. The static sampler words 000001B6 00FFF000 0A500000 00000000 specify normalized coordinates and transparent black borders. Each gather queries the bound mip count, clamps the level and queries its extent. The footprint starts at floor(uv * extent - 0.5) plus the two signed six-bit offsets. Taps are (0,1), (1,1), (1,0), (0,0). Each fetch uses safe coordinates and returns zero for a border tap. Other programs retain their original lowering.

The async route at 024A287C flushes the last charged range. At 024A2881 and 024A288E absent selection or row map skips finalization. Table +70 is the map size in bytes. At 024A290B the title shifts it right by two. The pass at 024A2AB0 is 5-671 (3A0C4B9A027A1FCA). At 024A2BE6 and 024A2BE9 the title pushes the number of mapped rows and the argument stride 16. The console ACB emission tests context +1E240 bit zero and rounds up to 64 lanes at 024A2C79 through 024A2C95. Native recording binds the packed map, the selection and only the argument region of the writable buffer. Its push layout is [0,0,map_count,16,4,4].

Stage 0-2262 is a separate consumer. With user word 10 bits 28 and 27 set, PC 164h reads the selected dword from USER[2]+560h using the low 27 bits as the row. The low 15 bits of that dword select a 16-element block or sentinel 7FFFh. PC 1B8h reads a descriptor index from USER[2]+320h at byte 7F8h, PC 1DCh uses it in the runtime table, and PC 1E8h reads the typed queue. The original DrawIndirect argument template is [count,1,0,0]. A Vulkan mesh dispatch needs a nonzero Z dimension for nonempty work. Direct reinterpretation of those first three words would launch no mesh groups.

## Primary proxy consumer (world65z)

The engine chooses the primary list at 001AE14C before truncating a pointer to a dword. The shared table is RDI, the packet R15, and geometry [RBP-38h]. The packet points to an owner whose +80h is the shared table and whose +74h is the base row. EBX adds the segment computed at 001ADD09 through 001ADD2C. ESI supplies the shift. Both header branches use this point. Alternate-list, private and direct paths do not enter it. The stock replay performs the original load and jumps to 001AE158. A completed native draw resumes at 001AE23D, where the title starts cleanup.

The argument owner retains a separate 12-byte command per 16-byte engine row. It fills three dwords with one and copies only X from the finalized GPU arguments. The consumer looks up the current frame, table and queue generation and uses row times 12 as the indirect offset. The memory dependency covers indirect command reads, selection storage reads and queue uniform texel reads. No readback of count or visibility is needed.

Stage 0-2262 in prop_batch_slod_regiontint_cpv, pass 0, hash 4F2C130CC76060E3, reads user dword 10. Its low 27 bits are the row relative to the beginning of the selection range. Bits 27 and 28 select the primary path, and the top three bits carry the shift. USER[2]+560h supplies the selection. The only read from USER[2]+320h is at byte 7F8h and selects index zero in the private one-entry R32_UINT queue bank. Binding 9 supplies count one. Indexing the bank requires the uniform texel nonuniform indexing feature separately from sampled image indexing.

| Binding | Side table and hash | Source |
|---|---|---|
| 0 | 14 A E0BF99E7 | Meshlet auxiliary view |
| 4 | 14 A 1AB3F264 | Dwords at 001ADA25, semantic 0BF6EC40 |
| 5 | 14 F 07487391 | Camera projection |
| 6 | Inline USER[8] | Raw vertex root at geometry +8 |
| 7 | 14 A 97071119 | Primary array at 001A9774, semantic 0C08BBA0 |
| 8 | 14 A F0B67341 | TLS bitset or default at 06540230, semantic 0BF6EC42 |

The world65y draw used 40 dwords at slot 736, 40 records of 64 bytes at slot 733 and the 256-dword fallback at slot 1266. Native views carry these strides. Slot numbers and array lengths depend on the title state.

### Scene attachments used by the primary proxy

The six colour records bound by 011E3B20 are the factory results from 0386A690. The builder 0386AD90 stores them in a different order from their logical slots. See the [retail sites](boundary-coverage/world66b-names.tsv).

| Slot | Key | Store | Root cell |
|---|---|---|---|
| 0 | 00AA0028 | 0386AE3E | 0D6FABC0 |
| 1 | 00A60028 | 0386AED4 | 0D6FABC8 |
| 2 | 00970028 | 0386AF9C | 0D6FABD0 |
| 3 | 00BB0028 | 0386AF38 | 0D6FABD8 |
| 4 | 00A40003 | 0386B066 | 0D6FABE0 |
| 5 | 00560028 | 0386B005 | 0D6FABE8 |

For an attachment read, match the engine wrapper and its +8 backing to the live factory generation in the title. Companion views can share the backing. Their identities must remain distinct. The keyed owner supplies the image format and mip-zero attachment over all layers. Upgrading the weak reference under the registry lock lets the recording retain the image until completion. Replacing or retiring the generation removes the old association. Sampled lookups and creation clears stay with their existing owners.

### Depth and stencil at the proxy draw

In world66b, 011E3B60 supplied the same depth record (10055BA2D0) as job 65, with backing 10055D8800, image FF31EBC6D0 and view FF31EFB4D0. The Vulkan view was D32_SFLOAT_S8_UINT with both depth and stencil. The token reader reported only depth, which made mesh pipeline validation reject the title stencil state. The fix is local to native metadata. Creation and lookup derive the aspect mask from the same view format and role. A sampled depth view still exposes depth alone.

### Primary list shader aliases

The mounted prop_batch_lod pass 0 (0-1859) and prop_batch_slod_regiontint_cpv pass 0 (0-2262) had identical program bytes and identical Vulkan mesh modules in a direct comparison. Both modules passed spirv-val for Vulkan 1.3. Their flags were CB30000000050000, with 11 user SGPRs and 11 SRT dwords. The first effect used side indices 0/15/10, the second 0/14/9. Resolve each through its own catalog links. Both have 0048742C at A+320 and 7B09BD38 at A+560.

| Local evidence | SHA-256 |
|---|---|
| Program bytes | EE253F03270AC06BD9E550D4956F25ACA4D8E1220D720EB11A28E5378F59DE1B |
| Generated mesh SPIR-V | 9232B9A971FF37EB43FD0A7FE43CE3216E6AD1861642FBB30366C8E54BEE36BB |

Admission uses the vertex family and existing program fingerprint 4F2C130CC76060E3. Fast launch, exact descriptor layout, push layout and pass bindings remain checked. The comparison tool and logs are local under target/world66d-vs.rs and target/world66d-prop_batch_*.log.

### Binding 7 resource-backed arrays

BindAndDrawProxyInstanceArrays (001A8C70) checks source +68 before using the inline +78 array. Both 001A95AD and 001A9CF1 bind the resource's +28 auxiliary view to the same semantic, 0C08BBA0. The inline alternatives at 001A9774 and 001A9ED9 encode 64 and 16 bytes respectively. The slot number and range alone cannot choose the stride.

The misc owner acquires that auxiliary view for culling in inputs.rs via structured_lane. The graphics reader now carries the nonzero structured Plan.stride through the same retained alias descriptor as its byte range and generation. A different alias on the same allocation can have a different stride. Raw and typed aliases do not inherit structured metadata. The existing inline upload path still owns inline views.

### Linked mesh list family

The PS5 shader PCs below are offsets inside the local FXDB program. See [the verified producer and clear sites](boundary-coverage/world66c-verify.tsv) for their ELF counterparts. The earlier whole-program check is superseded. On 0-1829, 0-1859 and 0-2262 the same selection block at 130h tests bits 28 and 27 of USER[10]. The load at 164h uses a masked row offset. The low 15 bits include sentinel 7FFFh. The queue selector at 1B8h uses config+7F8h, and the typed read at 220h uses the meshlet list. The code at 428h and later differs on 1829. Lower each original program and its own paired fragment stage.

The global side table names 7B09BD38 for selection and 0048742C for queue configuration. Resolve the qword offsets from its A records before matching the two USER[2] storage paths. Verify the runtime UINT texel array at USER[0]{0x20}+0x0[] and its own count. Check each remap and take all four bindings transactionally. Resolve reflected buffer_stride_N against its own native view. The selected and cleared shared draws use the same frame's indirect arguments. The cleared private case uses the CPU producer below. The alternate selection arm needs separate evidence.

#### Private proxy arguments

028C6E80 sets owner +A4h mask 4 for the private case. At 028C72DE this path separates from the shared triple builder. Owner +50h includes the sentinel. 028C733B publishes the +88h span and 028C736C initializes each 16-byte row to [0,1,0,0]. A nonzero +88h alone cannot distinguish the two layouts.

PrepareProxyDrawTablesAndIndirectArgs (06497460) selects two banks by work +18Ch, separate from the phase number at +188h. Each 16-byte header contains count +4h and list +8h. The first list (0BF03E58) contains 24-byte entries with object +8h. The second (0BF041D8) uses 16-byte entries with object +0. Both exclude object +334h mask 4. 028C7B53 increments +2B0h and 028C7B62 publishes the first 23 owner pointers at +160h. The first owner matching the bank in +A0h bits 25 through 31 and clear bits 23 and 24 wins. The CPU adds mesh counts to X at 06497942. Mask 8 at 06498276 enables further count adjustments.

At cull publication, retain final X values for the table in the frame receipt. A private cleared draw (001AE178) skips an absent span at 001AE1A2. Otherwise 001AE1D0 picks a segment, USER[10] is zero, and Vulkan records direct mesh dimensions [X,1,1]. Zero is a valid count. Match owner, span identity, segment, table, queue, device and frame before recording. Guest addresses stay on the CPU. Shared CS671 output remains GPU-resident and feeds indirect commands. Both paths retain the live selection and queue descriptors through retirement. See [world66v](boundary-coverage/world62.md#world66v-private-proxy-arguments).

Offline replay uses the ignored mounted_proxy_family test and optional SV_PROXY_CENSUS output. It enumerates passes containing both bit tests and exercises actual lowering, interface checks, links and descriptor remaps with deterministic stand-in semantic slots. It does not allocate Vulkan resources or certify device features. The verified unpacked PS5 shaders.rpf range 40000h plus E900DBFh bytes has SHA-256 e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9, identical to the mounted member. The SELF hash matches the [previous PS5 comparison](../history/ps5-comparison.md).

#### Xbox comparison

Read-only survey of E:/vodka b419376, build 1.0.2.1 b99f876b74d4a77f. The disabled foliage_mesh_common.hlsli lines 819–892 corroborate shift 29, flags 28/27, sentinel 7FFFh and queue-config offset 7F8h. Its AC0h and 640h offsets are twice this PS5 pass's 560h and 320h. Its own README reports broken packed geometry. The active ped_mesh_common.hlsli lines 243–265 independently support bit 28. No Xbox shader or packing implementation was imported.

The Xbox drawpacket_build hook at RVA 035A3B80 publishes 92 bytes through item+60h. The view_finish hook at 31890h consumes the key at +A0h, count at +20h and four LOD lists at +28h. The material upload hook at 04DA8BD0 does not record a pass-to-PSO key. Pipeline creation uses BLAKE3 of containers, ordered stages and state in crates/larp-gpu/src/pipeline/make.rs. The 1,970 warm-up keys cannot identify PS5 FXDB ordinals. Future live comparison should correlate passrec events with created-shaders.bin and drawn-pipelines.txt. No direct build identity or semantic match was established.

## Model visibility on job 70

[World66ht](boundary-coverage/world62.md#world66i-model-visibility) reached the implicit-instance fallback. The branch at 00300476 uses the aggregate meshlet producer. The proxy path uses a second level of indirection. Keep direct, single-list and proxy programs in separate cache entries.

| Producer | Native data and lifetime | Consumer |
|---|---|---|
| 00300B37, 00300B91 | A 24-byte record per 64 meshlets followed by one 48-byte origin-relative transform. Private storage array element 0 contains these bytes. Element 1 leases the exact placed meshlet view. | CS656 PCs 0034, 006C and 0284 |
| 063EEB00 | Relative group, transform and reverse offsets precede the camera matrices and vectors. Composition uses fused terms in order 1, 3, 0, 2. The projection row is selected separately by the current TLS lane. | USER[2]+10h and USER[2]+0 |
| 01319F00 | Shared phase bit 3 selects the complete pyramid from job 65, otherwise the engine black view. The pyramid receipt must match the recording generation, backing, image and range. | USER[2]+20h, red gathers |
| 0131ACFC | CS656 (0ae14dc0592b4a1b) tests visibility, atomically increments the argument X count at PC1078 and writes IDs into an R32_UINT queue at PC1088. One private row starts at (0,1,1). | Compute writes become visible to indirect commands and mesh sampling before rendering. |
| 00300D96, 00300E68 | USER[10] bit 28 selects the single list. The private bank has one entry and base zero. Argument and queue leases last through frame retirement. | VS6303 PCs 0080–00C4 fetch an ID, mask to 16 bits and feed the mesh body. |

The private row replaces lane allocation for the forward implicit-instance case. Reverse records, alternate transforms and phase 65 remain outside this route. Forward variation is 2 + 2 × (flags & 300h != 0) + (phase == 65). Variations 2 and 3 share CS656, while 4 and 5 use CS657. Phase 65 uses different camera product inputs. CS656 PCs D84–D94 compute a nonnegative integral mip in v17, with a coarser integral alternative at DF0. The four red gathers use the verified border sampler. Only matching code hashes enable the integral fetch path. The ignored `mounted_model_family` test reads `SKYLINEVICE_SHADERS_RPF` and optionally writes `SV_MODEL_CENSUS`. Each row records stage identity, reflected bindings, push fields and failures. Graphics coverage counts planning with synthetic slot IDs. Only live recording can verify actual views and lifetime.

### Job 70 prebuilt material and typed texture arrays

At 0009B4F9 the model path reads the prebuilt array from the binding set at +30h. A null array takes 000A83F9. The first list byte at 0009B52D selects either a constant path (FF), a compute path (high bit set) or a graphics scalar. Graphics subtracts the low storage base from the low trailing pointer at 0009B559 and adds the linked user base at 0009B576. The index selects a shadow at context +1E6A8h and is checked separately against the two linked stage limits. The epoch store at 0009B69B precedes the texture list. See the [named sites](boundary-coverage/world66l-names.tsv) and local partial pseudo-C in `target/pseudoc/00/0009B250.manual.c`.

For structure_lod_wetness pass 0, the linked base is 10 and the window contains two dwords. USER[10] selects the private CS656 visibility bank. USER[11] is a byte offset into storage at USER[2]+540h, shared across both stages. The native producer copies the engine record while the binding set is current, retains it across the guest callback and writes the frame epoch. The private upload starts at offset zero. The [model material binder](../../crates/skylinevice-arena-host/src/prim/native_geometry/model_material.rs) remaps only the consumed texture IDs. The title's memory and global heap keep the original IDs.

| Mounted reader | Shader PCs | Record dwords | Native view and count |
|---|---|---|---|
| VS6257, c86b681206be16fd | 418, 4C8, 6A0 | 3 | One sampled 1D view at local binding 6, count at 13 |
| PS5996, d5448b760be4ced1 | 1CC, 620, 7DC | 0, 1, 2, 4 | Four sampled 2D views at local binding 4, count at 19 |

Each runtime T32 load uses USER[0]+10h. The layout remaps local binding numbers after joining the stages. Mesh and pixel share binding 3 for the private storage record. A live heap entry must match its native view and image. If the packed dword is outside the heap, use the material's destination map and original handle. The direct handle already points to the auxiliary. The tagged path additionally identifies the texture through the reference table. Verify the packed dword against record +18h and require a live issued dictionary token, exact auxiliary, generation and any explicit texture identity. Validate the view type and subresource range for the shader. The packed dword loses bits, so independent out-of-heap records cannot be merged by that value. See [world66w](boundary-coverage/world62.md#world66w-material-texture-identity). The draw owns the upload and image leases through retirement. Validation of the live records, sampled contents and GPU execution requires the normal title path.
