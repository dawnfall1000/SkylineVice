# Native startup effect catalog

`decode_mode_zero` builds an owned catalog of the loader-consumed SGD5 records. It accepts a caller-identified mounted member and `Arc<[u8]>`. It retains the bytes, stage identities and spans, ordered effect records, indexed stage references, and ordered semantic declarations for native realization. The tool is available as a standalone Rust module. Renderer readiness still requires verified mounted input, native semantic publication, and the `im` predecessor. [Decoder](../../crates/skylinevice-arena-host/src/effects/startup_effect_db.rs) · [Retail startup and pinned call guards](ps5-startup-effect-database.md)

## Mounted input

The mode-zero engine path normally opens `platform:/shaders/v2/fxdb/sga_ps5_init.fxdb`. A configured variant changes the basename to `sga_ps5_<variant>_init.fxdb`. At ELF `0x08547FCA` record the exact resolved path, device, open result and logical stream length. Supply the actual evaluated expected path and the opened path as `MountedMember.expected_path` and `opened_path`, with the exact logical length and the extended-stage gate from `[0x0E7C2180]`. The decoder checks path equality and length. The bridge must tie those values to the same opened stream and successful read. The parser needs no archive offset and performs no local file search. The latest reported normal-path capture remains at the cold app allocator at `0x06F65748`, before mounted FXDB open.

The local `$SKYLINEVICE_DUMP/shaders.rpf` contains two physical SGD5 candidates. A read-only structural walk found the following boundaries. The smaller database uniquely contains the `im` effect and startup families described below. The mounted stream still has to confirm its physical member identity and length. The bytes after the loader-consumed extent were outside the records read by the static loader path ending at `0x08548C3A`. `parsed_len` reports that boundary within the supplied member, including when the file has an unread tail.

| Candidate offset in archive | Six family counts | Effects | Loader-consumed bytes from SGD5 magic |
|---|---|---:|---:|
| `0x40000` | `7024, 7113, 10, 0, 0, 3184` | 912 | `0x0E900DBA` |
| `0x0E980000` | `334, 565, 0, 0, 0, 42` | 22 | `0x1A4337` |

## Loader-consumed framing

All counts and lengths are little-endian. The decoder bounds the counts and spans against the supplied bytes before reading or reserving storage. Offsets in its output are member-relative.

| Region | Serialization | Original ELF evidence |
|---|---|---|
| Header and side records | `SGD5`, two u32 header words, u32 count, then u32-sized records with lookup key at record `+0x10` | `0x085480E5..0x08548157`, `0x08548EB4..0x08548FD7` |
| Common metadata | u32 byte length, then shared semantic table and trailing data | `0x08548176..0x085481E3`, passed to `0x00FA3B80` at `0x08548274` |
| Six ordered stage families | Per family a u32 count, then each record has u8 name length, NUL-terminated name, u8 flags, u32 wrapper length and wrapper, u64 key, 0x90 metadata bytes, and u32-sized extension | `0x0854828B..0x08548B97`, first helper reads at `0x08505925/0x08505A54/0x08505A64/0x08505B14` |
| Effect header and stage refs | u32 effect count, then each counted name and u32 **retail trailing allocation budget**. The body starts with six u32-counted u32 arrays of **database-global** ordinals. Retail prepends null to each local stage array. | `0x08548C24`, `0x08549076..0x0854926F`, `0x0851E8E2/0x0851E936/0x0851EB25` |
| Effect state and techniques | 0x50 fixed bytes, followed by counted row arrays of strides `0x10,0x18,0x44,0x24,4,24,4` in order. The first stride-4 block contains technique words, the stride-24 block contains pass rows. | `0x0851EB42..0x0851EF11` |
| Effect variable tail | u32-sized secondary semantic block or tag `0x80000000` selecting the common block. Then a sized primary semantic block, another sized block, and a u32 with low 24 bits giving the number of side references. Each side item is sized inline or stores tag `0x80000000` and a u32 side key. A final sized string block stores technique names. | `0x0851EF41..0x0851F16E`, `0x0851F575..0x0851F5A7` |

The serialized stream position after an effect comes from its counted fields. The budget at `0x085491A4` is added to `0xD18` for the object allocation. Retail checks its reconstructed in-memory span at `0x0851F5B9`. Treating the budget as a serialized length would skip into another record. Likewise, the value written by `0x0854939A` into the retail effect table is the allocated object pointer minus `[0x0E67DAC0]`. The native table maps the verified name hash to its own catalog index. The engine's ASCII hash folds uppercase and backslash, confirmed against the table at `0x09EB82D0`. It gives `im` hash `0x42A48ED5`. The catalog also verifies normalized name equality and rejects duplicate or conflicting keys.

The stage predicate matches `0x085483A9..0x085483DD`. Low seven flag bits above `0x42` or a disabled extended-stage bit select a skipped record. Preserve its ordinal and raw wrapper. Materialized records validate `sgaProg\0`, header and code extents, the AGC header stamp/version, header size, code size and observed family/type pairs. Startup candidate materialization covers family 0 type 2, family 1 type 1, and family 5 type 0. No native shader module is created by parsing. The parser retains binary ranges so a later transformer can decode the actual reflection, bindings and instruction stream before use. The original code copies to legacy backing at `0x0850611E` and registers through `0x08506180`. Native integration should consume the verified input ranges before those effects. [Pinned header layout](../../external/AnyPS5/core/libs/SceShaders.hpp) · [Pinned shader creation](../../external/AnyPS5/core/libs/prx/libSceAgc/Shader/src/CreateShader.cpp)

The smaller candidate has `im\0` at member-relative `+0x17C3BC`, with the counted record starting at `+0x17C3BB`, a budget of `0x62A8`, and body range `+0x17C3C3..+0x181C9B`. Its family reference lengths are `81,78,0,0,0,42`, including all 42 compute ordinals. The first compute name is `im:CS_Texture2DArrayMipmap1_R_d8363ba9_Wrapped`. Retail pass rows use bytes 0–4 for graphics local stage selectors and byte 5 for compute. A nonzero compute selector takes the compute branch at `0x0851F933`, while the graphics selectors are read at `0x0851FC05..0x0851FC66`. The decoder validates ordinals and selectors and requires that the startup `im` references resolve to available stages. It checks technique name offsets using the low 15 bits at `0x0851F5EA`. The remaining pass, state, reflection and permutation fields stay in their verified byte spans for consumer-specific lowering.

## Semantics and publication order

Original semantic registration is part of the CPU load. `0x08548274 → 0x00FA3B80` processes the common table before the stage families. For each completed effect, `0x0851F805` processes its primary block and `0x0851F825` processes its inline secondary block when present. The secondary common-reference tag reuses the already registered block. Each semantic table has a u16 count followed by rows from `+8` with stride 24. Class comes from bits 4–5 of the row word, and primary/alternate hashes are at `+0x10/+0x14`. Class 2 branches separately at `0x00FA3BF4`. For the ordinary class-0/class-3 registration miss, the writer at `0x00FA3DE3/0x00FA3E29` increments the class counter and stores the assigned u16 built from that counter and the row's selector bits. Existing registrations and fallback aliases affect the result. `0x0299ADE0` checks the class tables at `0x0E3A6AF8` then `0x0E3A6B38`, returning zero when lookup misses both.

Every immediate semantic lookup has a matching declaration in the smaller SGD5 candidate. The same key can appear again in later effects. Replay registration order on the native registry and resolve the actual result by key. Raw hashes or catalog ordinals cannot stand in for assigned IDs.

| Consumer | Key and class | First matching declaration in candidate |
|---|---|---|
| `im` predecessor | `0x212469A4, 0` | `im` primary `+0x17E7F7` |
| Auxiliary first lookup | `0x1D970B17, 0` | `im` primary `+0x17E80F` |
| Auxiliary second lookup | `0x07487391, 3` | `im` primary `+0x17F397` |
| Auxiliary third lookup | `0x63D679FF, 0` | Common table `+0x1CF0` |
| Auxiliary fourth lookup | `0x0AFC9DFB, 3` | `im` primary `+0x17F3AF` |

Publish the verified catalog and a populated renderer semantic registry before accepting the loader's result at `0x06547399`. Keep stage storage alive across the closed stream and any deferred binding. Hold the renderer success flag at `0x0654739F` when the required native inputs are incomplete. Next, `0x0252AEF0` consumes the resolved `im` identity, and `0x0252AE50` consumes the semantic ID plus the separately owned context resource. Honor its optional binding, dirty-state changes, default recipe and aggregate publications before `0x065473D7`. The auxiliary producer independently consumes the four semantic results and renderer capabilities. Those consumers and native shader realization remain integration work.

The cold allocation at `0x06542BCC` precedes mount setup and publishes the 400 MiB retail backing at `0x0E3BD420`. The stage reader's legacy retained copies use the adjacent allocator object at `0x0E3BD400`, with reference accounting at `0x0E3BD440`. The catalog owns its bytes and has no dependency on those console allocations. The separate app allocator, other cold owner uses, and legacy teardown remain guarded by their integrating owners.

## Verification

`rustc --edition 2024 --test startup_effect_db.rs` passed the synthetic fixtures for complete catalog and case-folded lookup, every truncation of the consumed stream, invalid and skipped required programs, invalid references, and mismatched opened path. A private read-only harness also decoded the smaller local candidate through all 22 effects and matched the five declaration offsets above. The harness treated that range as analyst evidence. Normal production integration requires the mounted-member gate.

The following guards match the original ELF and the stock pinned PE at RVA `ELF VA + 0x10000`. [Image hashes and earlier path guards](ps5-startup-effect-database.md#binary-guards)

| ELF VA | Matching bytes | Operation |
|---|---|---|
| `0x08548274` | `e8 07 b9 a5 f8` | Register common semantic block |
| `0x08548C24` | `e8 a7 6d 75 f9` | Read effect count |
| `0x0854926F` | `e8 bc 55 fd ff` | Parse effect body with global families |
| `0x0854939A` | `44 89 64 c8 04` | Store the effect-relative owner value |
| `0x0851E936` | `e8 95 10 78 f9` | Read global stage ordinal |
| `0x0851F805` | `e8 76 43 a8 f8` | Register primary effect semantic block |
| `0x0851F825` | `e8 56 43 a8 f8` | Register inline secondary effect semantic block |
| `0x00FA3E29` | `66 44 89 64 c8 04` | Store assigned semantic ID |
| `0x0299ADE0` | `53 c1 e6 04 85 ff` | Query classed semantic registry |
