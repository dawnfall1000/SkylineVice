# PS5 frame context semantic inputs

The scheduler replay reached ELF `0x0318CAC5` after a real native begin and the original scheduler clock store. The focused replay reached the same cut with guest TLS primary and alternate pointers and both selector bytes zero. It captured fifteen dirty-mask dwords at `0x0C036A00`, each `0x1FFF`. The legacy semantic slots and legacy roots were zero. The CPU source dump contains nonzero values for bits 0, 2, 11 and 3. Use those actual sources with the typed early `im` lookup results. The legacy slot values alone cannot establish a mounted catalog miss. [Scheduler replay](../../target/ps5-native-frame-scheduler-coordinator.log) · [Focused CPU source capture](../../target/ps5-native-frame-context-input-coordinator.log) · [Early im inputs](ps5-native-default-tail.md)

## Three late semantics resolve to zero on the mounted member

The producer in the broader initializer starting at `0x0654D070` asks the original resolver `0x0299ADE0` for each immediate class/hash and stores AX. The resolver searches the requested class's primary table, then its corresponding alias table. Its miss is zero. An uninitialized legacy table can also return zero, so the static call operands and the real catalog are both necessary evidence.

| Dirty bit | Legacy slot | Class and hash | Lookup / store ELF VA | Mounted result |
|---|---|---|---|---|
| 8 | `0x0C036B26` | `0, 8E78E380` | `0x0654E1C6 / 0x0654E1D2` | Miss, 0 |
| 12 | `0x0C036B2A` | `0, 6F5BF8AB` | `0x0654E1EC / 0x0654E1F8` | Miss, 0 |
| 5 | `0x0C036B24` | `3, A6D779F9` | `0x0654E1B3 / 0x0654E1BF` | Miss, 0 |

I reparsed the genuine mode-zero `platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb` mounted member, 1,721,148 bytes, SHA-256 `2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1`. The independent harness ran the existing native registration and searched primary and alternate hashes across common, materialized compute extensions and both effect declaration tables. Each of the three exact keys returned `None` with no raw matching declaration. The same run found the three neighboring root-binding keys below. This establishes the result for this mounted owner generation. Other later registrations require their own lookup. [Mounted membership and parsing evidence](ps5-native-effect-db.md)

## CPU source packing and consumption

Each selected bit first tests the native context and the looked-up semantic. A zero ID jumps around source address formation, retirement and binding publication. It still reaches the original per-index clear. Preserve the existing binding for a miss, and consume only that index's selected bit. The verified source below is an engine range. The documented sizes are the amounts published by the original consumer for a hit. They do not establish native shader layout on a different catalog.

| Bit | Source layout | Original consumer on a hit | Zero-ID consumption |
|---|---|---|---|
| 8 | `0x0C036100 + 0xC*i`, `0xC` bytes | `0x0318D293..2F3`. Retire with `0x0092E0D0`, then publish pointer/length at context `+0x40/+0x6200` and set `1<<(id&3)` at `+0x20`. | `0x0318D33E` |
| 12 | `0x0C0366E0 + 0x44*i`, `0x44` bytes | `0x0318D493..4F8`. Same retirement and ordinary pointer/length slots. | `0x0318D543` |
| 5 | `0x0C035430 + 0x290*i`, `0x290` bytes | `0x0318D5AD..612`. Retire through `0x009308D0`, then publish alternate pointer/length at `+0x5540/+0x7080` and set `0x1000<<(id&3)`. | `0x0318D65D` |

For each publication, pointer stride is 8, length stride is 2, and the slot is `id >> 2`. The bit test and clear use the effective guest selector sum. The focused snapshot establishes index 0 for this call.

- **Bit 8.** Startup writes 32 zero bytes at `0x0C036100` and another 32 at `0x0C03611C` from `0x039505D2/DA`. The overlap clears exactly five contiguous 12-byte rows. Later CPU setters prove three dwords in each row. `0x0260F00E` stores a binary32 at `+0`, `0x026011BB` stores EDI at `+4`, and `0x02601567` stores a packed dword at `+8`. The last path applies lane-wise `fma(input,255,0.5)`, clamps to [0,255], truncates, and selects byte indices 0, 4, 8, 12 into the little-endian dword. It tests equality before publishing a change. The focused startup row is exactly 12 zero bytes.
- **Bit 12.** The range is zero-filled at ELF load, in the writable segment's memory-only tail. The reset stores beginning at `0x0652BB01` also clear selected portions of the rows. For example, row 0 gets 32-byte zero stores at offsets 0 and `0x10`. Those two stores alone cover 48 of its 68 bytes. The two packing loops in `0x06511AC0` fill the actual 68-byte record as four groups of binary32 lanes and a final scalar dword. `0x065122EA/EF` stores the 32-byte packed vector followed by its 16-byte vector at `+0x20`. `0x06512492..4A6` writes five four-byte fields at `+0x30/+0x34/+0x38/+0x3C/+0x40` from XMM1, XMM2, XMM0, XMM3 and the low dword of XMM4, respectively. These are computed engine values, including scaled extent and ratio inputs, on the selected producer branch. The focused startup row is exactly 68 zero bytes.
- **Bit 5.** The original startup clear at `0x039505AF..BD` zeroes `0xCD0` bytes, exactly five `0x290)-byte rows. The frame helper forwards the row verbatim, separate from ordinary pointer/length bindings. Later producers write the same record fieldwise. For example, `0x06511D7E..DE` packs a selected 16-byte owner field into row `+0x170` and marks bit 5 at `0x06511E8B` on its per-index branch. The focused startup row is exactly `0x290` zero bytes. Nothing in that zero snapshot permits replacing a future row with zeroes.

## Rotating root publication and first byte demand

`0x0318D557` calls `0x01209740`. It processes **three independent dirty bits** in order. All three are set in the live `0x1FFF`. The mounted catalog gives genuine identities in these cases.

| Bit | Root and selected size | Mounted class-0 key and ID | Catalog common row | Binding store |
|---|---|---|---|---|
| 4 | `0x0C036980`, `0x800` bytes | `6E8725E4 → 0248` via `0x0C036A94` | `[0x1D38,0x1D50)` | `0x01209831` |
| 9 | `0x0C036990`, `0x21C` bytes | `9280A9BF → 0250`, lazy cache at `0x0C042D1E` | `[0x1D68,0x1D80)` | `0x01209AF5` |
| 10 | `0x0C036988`, `0x140` bytes | `291C28EC → 024C` via `0x0C036B28` | `[0x1D50,0x1D68)` | `0x01209C58` |

On the cold constructor flags, each branch selects one of its two children by engine serial parity. A changed view uses the child's `+0x28` for a descriptor identity, marks the semantic class dirty, retires the previous resolved entry and writes length zero. The helper does not read payload bytes at child `+0x18` or issue a shader command. It clears bits 4, 9 and 10 at `0x012098A2/9B67/9CC5`, respectively. Keep the initialized second-root contents and allow deferred native binding identities for first and third while carrying their missing-byte state. A pending binding is a semantic, stable owner and selected slot. It conveys no initialized GPU range. Guard shader commands that resolve such bindings until the byte producer and dependencies have completed. [Root construction and lifetime](ps5-native-post-default-roots.md)

The concrete first-root CPU producer starts at `0x0131FD30`. Its direct call at `0x06F68538` belongs to a different enclosing frame caller from the startup call at `0x06F64C50`. That later caller itself runs `0x0318C870` at `0x06F684EA` before mapping or writing the bytes. The producer uses the existing selected child via `0x0131FDAA → 0x0133E600`. It publishes the selected pointer at `0x0131FDE9 → 0x0C036978` and sets write-active byte `0x0C0369C0`. It writes live per-frame CPU fields, e.g. the table copy at `0x0131FF0F..3D` stores 100 bytes at offsets `0xCC..0x12F`, and `0x01333A61/68` stores the last shown derived scalar at `+0x68C`. Many intervening field producers use the active mapping. The final publication sets bit 4 through `0x01333A2B..52` on its common mask path, then selects the child for retirement tracking and clears the active pointer and flag at `0x01333ABA/C5`. The third-root full CPU write follows in the same producer at `0x01334099..0x0133451C`. Preserve the real selected mapping, field writes, dirty publication and retirement when admitting this later producer. The traced first-root writes establish their provenance. A complete native byte recipe for all later shader consumers remains to be verified.

The initial startup helper needs first- and third-root **identity** at the binding stage, with no byte read on that stage. The first dynamic shader reader of these roots has not been witnessed. The captured compute queue count is zero. If the startup worker's primary prepare selects the verified full RGBA8 UNORM attachment clear, that equivalent operation depends on the selected attachment, coverage and clear value. It has no FXDB buffer inputs and can proceed with first/third bytes still pending. Any admitted different draw, dispatch, or deferred work needs its actual dependency set. This leaves the later writer guard independent of the primary attachment operation. [Primary producer and branch guards](ps5-first-primary-output.md) · [Verified resource-free clear shader](ps5-default-clear-pipelines.md)

## ELF and PE guards

Original ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Both scheduler PE paths used for these guard checks have SHA-256 `88abea29d2fbf48e240616b906eb040254a2355a29e9f3039ee4c63208b52734`. The focused capture loaded `target/ps5-boot-native-frame-scheduler-final/retail.exe`. ELF text offsets are VA plus `0x4000`. PE uses RVA equal to ELF VA plus `0x10000`, mapped through the section table.

| ELF VA | Original bytes | Pinned live PE |
|---|---|---|
| `0318CAC5` | `64 48 8b 04 25 00 00 00 00` | `0f 0b 90 90 90 90 90 90 90` |
| `0654E1B3 / E1BF` | `e8 28 cc 44 fc` / `66 89 05 5e 89 ae 05` | Match |
| `0654E1C6 / E1D2` | `e8 15 cc 44 fc` / `66 89 05 4d 89 ae 05` | Match |
| `0654E1EC / E1F8` | `e8 ef cb 44 fc` / `66 89 05 2b 89 ae 05` | Match |
| `0318D293` | `0f b7 05 8c 98 ea 08` | Match |
| `0318D493` | `0f b7 05 90 96 ea 08` | Match |
| `0318D5AD` | `0f b7 05 70 95 ea 08` | Match |
| `0318D557` | `e8 e4 c1 07 fe` | Match |
| `01209797 / 98E9 / 9BAF` | `43 f6 04 b7 10` / `43 f6 44 b7 01 02` / `43 f6 44 b7 01 04` | Match |
| `0131FDAA` | `e8 51 e8 01 00` | `0f 0b 90 90 90` |
| `0131FDE9` | `48 89 05 88 6b d1 0a` | Match |
| `06F68538` | `e8 f3 77 3b fa` | Match |

The focused byte dumps independently verify the index-zero sources for all three misses. The SHA-256 values are `15ec7bf0b50732b49f8228e07d24365338f9e3ab994b00af08e5a3bffe55fd8b` (bit 8), `1751ac12e70e15b4f76c16775cd329ae55973b612521dab2de828a5cdb6c8ab3` (bit 12) and `e06e79cdfedfc6d6107b945613e65b2de3a209e40115b9b00ab048d2b91cd7d5` (bit 5). Byte ranges were verified from complete CDB output.
