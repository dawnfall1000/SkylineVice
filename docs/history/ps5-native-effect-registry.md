# PS5 startup semantic registry and `im` handoff

The native cut should consume the verified mounted SGD5 catalog, then publish its semantic registry in original registration order. Common declarations come first, followed by materialized compute-stage extensions, then each effect's primary and optional inline secondary declarations. The retail registrar is CPU-side. It owns allocator-backed metadata and mutates shared renderer tables, so the native-owned path should reproduce its effects in a native registry. The subsequent `im` predecessor has distinct effect, context, recipe, and buffer ownership requirements.

## What the pinned captures establish

- The archive trace reached the actual mode-zero call with basename `sga_ps5_final_init`. The open resolved `platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb`, returned handle `0x0E3608D0`, and the bulk read returned the entire `0x1A433C` bytes. Its earlier guard stopped at ELF `0x085483E0`, with `RSI=0, EDX=0x2C8, ECX=0, R8D=1`. The common registration precedes that guard on this path. [Archive capture](../../target/ps5-native-archive-coordinator.log)
- The newer native catalog cut takes the opened buffer at original read return `0x085480CB`. It retains `0x1A4337` consumed bytes of the `0x1A433C` member, with six family counts `[334,565,0,0,0,42]`, 22 effects and extended stages disabled. This trace stops in the PE thunk at RVA `0x06F757EC` before original registration. It establishes mounted bytes and catalog ownership. No `im` publication, auxiliary allocation, or native shader execution is observed there. [Native catalog capture](../../target/ps5-native-fxdb-final-coordinator.log)
- The seed capture at that cut reads four zero counters at `0x0E392AE0`, four class limits `0x0730,0x0370,0,0x0198`, both empty numeric descriptor banks at `0x0E3A6AF8..0x0E3A6B77`, and the four empty rich primary descriptors at `0x0E392A60..0x0E392A9F`. It also reads `im\0` at `0x0E383D00`, null optional source at `0x0E769EE8` and ready zero at `0x0E3F2030`. The rich alias bank and name pool cursor were outside the read ranges. The title clears descriptor storage at `0x08504A4F..0x08504A67` and `0x08505154..0x0850516C`. The catalog cut's empty numeric seeds are supported by the capture and should be guarded. Other paths can inherit registrations from earlier effect loads. [Seed capture](../../target/ps5-semantic-seeds.log)
- Read-only decoding used the captured member `target/ps5-fxdb-mounted-input.bin`, SHA-256 `2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1`. The five unread bytes are `01 00 00 00 00`. Source-relative locations below refer to that member. [SGD5 record framing](ps5-native-effect-db.md)

## Registry producer and ABI

The leaf registration interface is effectively `void register_block(const void *block)` in the title's x86-64 System V ABI. `RDI` points to the block and its first u16 is dereferenced at `0x00FA3BA9`. A zero count returns. The caller must supply a nonnull, bounded, guest-readable block for any guest reuse. The routine accepts no byte length and has no recoverable Boolean status. The verified writes go to owned registry storage and rich records. The reader and its serializers copy from the input. Preserve the member until all native spans and any deferred copies have a live owner.

| Input field | Meaning in the registration path |
|---|---|
| Block `+0x00` u16, rows from `+0x08` | Row count and 24-byte row array |
| Row `+0x00` u16 | Class in bits 4–5. Other row bits feed rich normalization. |
| Row `+0x03` and `+0x0E` | Annotation count and u16 row-relative offset to 8-byte annotations |
| Row `+0x04` and `+0x06` | Nested count and u16 row-relative offset to nested 24-byte rows |
| Row `+0x05` | Selector in high two bits and rich merge flags in low six |
| Row `+0x08/+0x0A` u16 | Optional NUL-terminated strings relative to the row |
| Row `+0x0C` u16 | Rich scalar retained as the minimum on duplicate |
| Row `+0x10/+0x14` u32 | Primary and alternate hashes |

1. Common block registration is `0x08548274 → 0x00FA3B80`. Family 5 calls the same routine at `0x08513216` only when the stage is materialized and its extension pointer is nonnull. It does so before shader creation. Use the wrapper's separate extension bytes and original skip rule. The other five family readers have no direct call to this registrar. Both sources precede the effect-loop lock.
2. The effect loop holds `0x0E3F2010` from `0x08548C0D` until `0x08548E94`. Each completed effect registers its primary block at `0x0851F805`, then looks at its secondary pointer and registers at `0x0851F825` only when the pointer is nonnull and differs from the common block. A secondary shared-reference tag therefore preserves the existing publication. Keep the primary-before-secondary order even though serialized secondary bytes come first.
3. There is no registry-wide acquisition in `0x00FA3B80`, and the retail query at `0x0299ADE0` takes no lookup-side lock. The allocator failure-reporting lock at `0x0E0EDBF0` is separate. Allocation failure can dispatch the allocator's report virtual at `+0x30` and assert at `0x00FA5154` or `0x00FA6632`. A native implementation should perform source-ordered construction under exclusive owner access, then publish a complete snapshot before readers. A guest reuse would need natural caller serialization and the original guest TLS current CPU allocator at `FS:-0x140`, with fallback at `0x0E7911A8`, matching allocator virtuals for allocation, ownership tests, freeing and reporting. It also needs the correct relinked TLS rewrite, owned guest registry/name-pool state and valid stack and import ABI. Verify those prerequisites before calling any lifted guest entry. There is no AGC import in the verified registrar path. Calling the enclosing stage reader or effect parser would reach console shader and state preparation. [Retail import inventory](../../evidence/ps5-library-sites.tsv)

## Insertion, reuse and metadata

- The numeric primary descriptor is `0x0E3A6AF8 + 0x10*class`, containing u32 capacity, u32 occupied count and pointer at `+8`. Entries are 8 bytes with u32 key and u16 ID at `+4`. Capacity is a power of two. The helper uses the Murmur3 finalizer constants `0x85EBCA6B` and `0xC2B2AE35`, masks by `capacity-1`, probes linearly and grows/rehashes using CPU allocation. Native hashing may use a different container while preserving key equality and insertion order where it affects IDs. Zero is the table's empty key.
- Top-level class 2 branches directly to the next row at `0x00FA3BF4 → 0x00FA460B`, before numeric or rich work. For classes 0, 1 and 3, a numeric hit keeps its prior ID and does not advance the count. On miss, increment the u16 class counter at `0x0E392AE0 + 2*class`. Verify the incremented value is strictly below the corresponding limit at `0x09C95AB0`. The assigned ID is `(counter << 2) | (row[5] >> 6)`. Retail stores it at `0x00FA3E29`. Class-limit exhaustion asserts at `0x00FA5351` after the increment. Native publication should fail transactionally before exposing partial results.
- On an existing primary, a distinct nonzero alternate is probed in that same class map and inherits the primary ID only on alternate miss at `0x00FA4904..0x00FA4926`. On a newly assigned primary, `0x00FA510A..0x00FA512C` interns a distinct nonzero alternate and writes the new ID even when that alternate already exists. The equal or zero alternate path needs no numeric entry. A query at `0x0299ADE0` probes the primary class descriptor first, then the separate fallback descriptor at `0x0E3A6B38 + 0x10*class`. Miss in both yields zero. The numeric aliases added by this registrar are written to the primary bank. A general producer for the separate fallback bank remains unverified.
- A new numeric identity also records an owned name in the pool at `0x0E392AF0 + [0x0E3A6AF0]` and updates the cursor at `0x00FA3EE4`. Retail uses the row's first name or formats a fallback name, with pointers indexed by class and ordinal from `0x0E3A6B78`. Keep name storage lifetime attached to the registry.
- Rich metadata is separate. The primary descriptor base is `0x0E392A60` and alternate base `0x0E392AA0`, both with stride `0x10`. Slots are 16 bytes with hash at `+0` and owner pointer at `+8`. Before the rich lookup, `0x00FA47C4` scans annotations if present. An annotation key equal to `0x1C5754EC` with low tag bits zero and nonzero payload suppresses rich publication for this row. The same key family with nonzero low tag bits or zero payload takes the ordinary rich path. Numeric registration has already happened.
- Rich hit keeps the original object and nested data. It writes `min(old_u16, incoming row+0x0C)` at owner `+0x14` and ORs the incoming low-six flags into owner `+0x0D` at `0x00FA478D..0x00FA4798`. Rich miss creates a scratch builder, processes nested records in source order at `0x00FA4751 → 0x00FA2F00`, then appends the normalized parent row. At `0x00FA3FCE`, the retained row bits are `row_word & 0x2FCF` ORed with the subtype mapping from `0x09E8D2FE`, with fallback `0x30`. The packed allocation at `0x00FA4188` receives the builder output from `0x00FA41A7 → 0x00FA3500`. Its first eight bytes contain four u16s for main-row count, nested-row count, auxiliary 8-byte-row count and packed byte extent. It then owns the 24-byte main rows, 24-byte nested rows, auxiliary rows, and its self-relative string and payload storage. Rich readers at `0x03950B10` return the first row at owner `+8`. A nonzero alternate, including an equal hash, publishes the same owner pointer into the alternate rich map at `0x00FA4606`.
- Nested rows are a typed metadata input to the scratch builder, with kind at byte 0, count at `+2`, two optional strings at row-relative offsets `+6/+8`, and optional typed payload at row-relative `+0x0A`. Other fields at `+4,+0x0E,+0x10,+0x14` feed its representation and lookup keys. An optional parent string is passed separately. The builder interns names and deduplicates/remaps its own records, so input traversal counts do not equal emitted counts. For nonnull payload, `0x00FA330D` copies `max(count,1) * width[kind]` bytes using the verified table at `0x09E8D814` for kinds through 14. Do bounds checks against the containing serialized block before making the pointer or copying. No stage resource or Vulkan format meaning is inferred from these metadata bytes alone.

The mounted input has 299 common rows, 179 materialized compute-extension rows and 557 primary effect rows. Inline secondary contributes zero rows. The class totals are `[435,151,280,169]`. There are zero distinct nonzero alternates and zero annotation-bearing rows on the walked registration path. With the observed empty seeds, registration walks give 495 rich primary inserts and 260 rich duplicate merges. New rich rows walk 261 nested rows and duplicate merge paths skip 133 nested rows. Of those 261 walked, both nested string offsets are always zero. The two nonzero typed payload offsets belong to `im` primary parent `+0x17F3F7`, nested kind-9 rows `+0x17F94F/+0x17F967`. Both counts are zero, so the kind-9 width of 4 selects exactly four bytes at `+0x17FDD6/+0x17FDDA`, LE values `0x3AD1B717/0x3F75C28F`. Retain the typed payload plus source offset. Leave consumers that require further metadata interpretation guarded.

## `im` and the auxiliary producer

The result gate is `0x06547399`. False reaches `int 0x41` before the ready byte store at `0x0654739F`. Then `0x065473D2 → 0x0252AEE0` resolves `im` via mode-zero `0x03948FC0` with the title name at `0x0E383D00`. Hash `0x42A48ED5` resolves the catalog effect at member-relative `+0x17C3BB`. In retail, the effect table contains a dword relative to `[0x0E67DAC0]`. The retained owner is written at `0x0252AEF5 → 0x0E383D80`, and null asserts at `0x0252B1C2`. A miss can take a separate effect stream and stage path. A native catalog hit should supply the validated effect, local stage ownership and its real technique identities. The classed semantic query and the effect lookup are different registries.

| Consumer | Key, class | Source row | ID from replay of captured zero seeds | Retail output |
|---|---|---|---:|---|
| `0x0252AF0C` | `0x212469A4, 0` | `im` primary `+0x17E7F7` | `0x0465` | `0x0E383DD0` |
| `0x01BC414B` | `0x1D970B17, 0` | `im` primary `+0x17E80F` | `0x0469` | `0x0E3D1D10` |
| `0x01BC4161` | `0x07487391, 3` | `im` primary `+0x17F397` | `0x0045` | `0x0E3D1D12` |
| `0x01BC4174` | `0x63D679FF, 0` | Common `+0x1CF0` | `0x023C` | `0x0E63A808` |
| `0x01BC418A` | `0x0AFC9DFB, 3` | `im` primary `+0x17F3AF` | `0x0049` | `0x0E3D03E8` |

These are replay outputs, and the captured run stopped before retail assigned them. The replay's final counters are `[373,53,0,69]`. The ordered data path and seed guard determine the IDs. Values are unsuitable as constants on other members or when prior registrations exist.

`0x0252AE50` receives the optional resource from `0x0E769EE8`, which was zero at the catalog stop. The first verified nonzero writer is `0x01BC4487`, the returned image from `0x01BC4461 → 0x01BC7E10` in the *following* producer. Preserve the cold null binding and the warm option. Retail always places the resource pointer in TLS `-0xA68`. Semantic zero stops there. Otherwise it takes the context at TLS `-0x28`, selects index `id >> 2` and compares its slot at `+0x40+8*index` against resource `+0x28` or null. A changed value updates the slot, ORs `1 << (id&3)` at context `+0x20`, clears the previous tracked binding via `0x0092E0D0(context,index,0)` and zeros the word at `+0x6200+2*index`. The tracking helper decrements the prior record at `+0xE780+8*index` and can enqueue retirement at `+0x12180/+0x12188` and enter `0x011F7180` rollover via `0x0092E208`. The native context should use its actual binding and retirement state. That helper crosses the console command-owner boundary on a reachable warm route.

The predecessor interns the following guarded default recipes. Each call to `0x0252B590` uses the listed dword count and zero EDX/ECX. The interner hashes exactly that many words and publishes through a lock at `0x0E3B5180`. The raw words define recipe identity. Their complete native vertex/format mapping remains open.

| Call site | Recipe dwords | Retail result slot |
|---|---|---|
| `0x0252B225` | `00000300 60018E06 70020807` | `0x0E383EB0` |
| `0x0252B0E9` | `00000300` | `0x0E383D90` |
| `0x0252B105` | `00000300 10018301` | `0x0E383D98` |
| `0x0252B121` | `00000300 60018E06` | `0x0E383DA0` |
| `0x0252B13D` | `00000300 10018301 60030E06` | `0x0E383DA8` |
| `0x0252B159` | `00000300 70018807` | `0x0E383DB0` |
| `0x0252B175` | `00000300 10018301 70030807` | `0x0E383DB8` |
| `0x0252B191` | `00000300 60018E06 70020807` | `0x0E383DC0` |
| `0x0252B1AD` | `00000300 10018301 60030E06 70038807` | `0x0E383DC8` |

First and eighth calls have the same key. Retain the same native identity if both are reached. The tail `0x02522190` reuses a nonnull aggregate at `0x0E383CC8` or builds cold state with seven input records. It also interns `00000800` at `0x025221DD` and publishes that recipe at `0x0E383CD0`. The cold aggregate producer at `0x02522500 → 0x02C20180` allocates its object, calls `0x02C1F370` to prepare backing and view state, and then publishes at `0x0252250C`. The inner path reaches `0x01BCB3A0`, allocator virtuals and `0x01375740` before storing the view at object `+0x28`. Preserve the cold producer as its own native buffer gate. CPU registration success, or interning the raw recipe keys, cannot stand in for its backing.

The first operations inside `0x065473D7 → 0x01BC4120` are the four semantic lookups above. Real resource work follows, including creation of the default image that fills `0x0E769EE8` and the later pair with backing and views. Guard at the caller until the renderer has the semantic results, retained `im` identity, required context/recipe state and aggregate. The subsequent lookup at `0x065473E5` dereferences `im+0xCF8/+0xC80`. It selects the effect's `default_pos_cpv` and `default_pos_cpv_tex` by hashes `0xB15BFE22/0x0E5DF1B0`, verified as ordinals 90 and 91 in the mounted member. The selected ordinals are published at `0x0E7BB870/0x0E3F5190`, with `0xFF` on a technique miss. Keep this continuation behind native technique and semantic ownership. [Auxiliary image and view inputs](ps5-startup-target-resources.md)

The same continuation performs seven class-0 lookups at `0x0654743E..0x065474C5`. The keys in call order are `0x4FA5D763,0x6E8725E4,0x0048742C,0xE688861E,0x3D717C13,0xA96F368C,0x314B8C17`. The first ID is stored at `0x0E3F5192` and the other six at consecutive u16 slots from `0x0C036A94`.

## Original ELF guards

These are read from the original ELF load segments. For a relinked guard, map to the actual captured image and check the staged bytes. The local PE RVA convention is ELF VA `+0x10000`. [Image identity and original FXDB guards](ps5-startup-effect-database.md#binary-guards)

| ELF VA | Original bytes | Operation |
|---|---|---|
| `0x00FA3B80` | `55 48 89 e5 41 57 41` | Registration entry |
| `0x00FA3BF1` | `80 fa 02 0f 84 11 0a 00 00` | Class-2 skip |
| `0x00FA4751` | `e8 aa e7 ff ff` | Nested metadata builder |
| `0x00FA478D` | `66 89 50 14 41 8a 4b 05 80 e1 3f 08 48 0d` | Rich merge |
| `0x00FA4926` | `66 44 89 74 c8 04` | Existing-primary, new-alternate write |
| `0x08548274` | `e8 07 b9 a5 f8` | Common registration |
| `0x08513216` | `e8 65 09 a9 f8` | Compute-stage extension registration |
| `0x0851F805` | `e8 76 43 a8 f8` | Primary effect registration |
| `0x0851F825` | `e8 56 43 a8 f8` | Inline secondary registration |
| `0x0654739B` | `75 02 cd 41 c6 05 8a ac ea 07 01` | Result guard and ready store |
| `0x065473D2` | `e8 09 3b fe fb e8 44 cd 67 fb` | `im`, then auxiliary |
| `0x0252AEF0` | `e8 cb e0 41 01 48 89 05 84 8e e5 0b` | Lookup and retain `im` |
| `0x0252AEC4` | `e8 07 32 40 fe` | Clear tracked context binding |
| `0x0092E208` | `e8 73 8f 8c 00` | Conditional context rollover |
| `0x02522500` | `e8 7b dc 6f 00 48 8b 0d 9c 7a ec 07` | Cold buffer aggregate producer |
| `0x01BC414B` | `e8 90 6c dd 00` | First auxiliary semantic query |
| `0x01BC4487` | `48 89 05 5a 5a ba 0c` | Publish default image |
| `0x065473E5` | `e8 d6 1b 40 fd` | Immediate later `im` technique query |
