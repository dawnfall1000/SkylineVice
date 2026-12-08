# Mode-one FXDB catalog publication

The normal retail job reached ELF `0x0654D2A0` with EDX=1. The original opened stream reported `0x0E900DBF` bytes before the older native hook refused mode one. The full-ready byte was zero and the caller took its original assertion at `0x0654D2C6`. The two mode-zero owners remain distinct. Neither contains `postfx_aces`. [Normal job capture](../../target/ps5-menu-regular-ui-curves-live.log#L800) · [Mounted stream handoff](ps5-full-fxdb-mounted-io.md)

## What the retail load merges

The mode-one argument selects a mapped file buffer at `0x0854807D..A8`. All six stage readers receive that base before use. Their stage ordinals are local to the load's six pointer arrays and the effects use those arrays via `0x0854926F`. The loader discards the temporary arrays after effect installation. At the end it clears pending mapped-source pointers from each family. Match those lifetimes by owning the read bytes independently of the stream and exposing source ranges under the retained full-member owner.

The global stock effect table stays in place. `0x085490F4..0x08549188` probes the incoming effect hash against existing entries and asserts on a hit. It reads and processes even that record after the diagnostic if resumed. On the verified normal input, all 912 full effect hashes are disjoint from the mounted 22 init effect hashes. The native transaction rejects a conflicting effect and retains the prior init owner. It does not rebuild or reorder any init stage, effect, pass or resource reference.

Side records share a global key table. On a hit `0x08548FBF..D7` compares the leading qword, keeps the old table entry, and frees the incoming duplicate. All three common side keys in the tested pair have wholly identical bytes. The native path requires that stronger equivalence for these two scoped catalogs and can use each catalog's immutable span. Eight vertex and eight pixel stage keys also occur across both members, with byte-identical wrapper bytes. Effect stage ordinals remain member-local. A shader cache can reuse equivalent transformed input only after comparing its actual program and interface.

The semantic merge starts with the published init registry. Retail walks full common declarations, materialized compute extensions, and then each effect's primary and optional inline secondary declarations. It reuses existing numeric IDs, preserves the first rich owner, and applies the verified alias reassignment and rich minimum/flag updates. The full candidate walks 1,144 distinct alternate occurrences and 5,043 annotated rows outside class 2. `0x00FA47C4` implements rich suppression after numeric registration, using the first matching masked annotation key `0x1C5754EC`. Nested names and typed payload extents are checked against the source table using the width table at `0x09E8D814`. The registry retains the row and its member identity. Generic consumers that need normalized nested or annotation payloads still require that lowering.

## Offline member check

The local `shaders.rpf` candidate at `0x40000` and the live reported length yield SHA-256 `e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9`. This was a file-only check. The runtime takes the actual selected, opened member through its existing read virtual and performs no archive offset substitution.

| Input or result | Verified value |
|---|---|
| Parsed bytes | `0x0E900DBA` followed by `01 00 00 00 00` |
| Six stage family counts | `[7024, 7113, 10, 0, 0, 3184]` |
| Effects and common rows | 912 and 500 |
| Extended-stage gate off | 62 intentionally skipped compute records, used by 75 pass selectors |
| Seeded semantic counters | `[1682, 759, 0, 316]` |
| `postfx_aces` ordinal | 223 |
| ACES class/hash to merged ID | `3/970B3B01 → 0215`, `0/8AF09953 → 0D35`, `1/ED585EC5 → 0579` |

The full parser validates every serialized record and indexed link. The existing strict init reflection schema rejects some other full-catalog stage types, including vertex type 4, family-2 type 6 and compute type 8. The full owner retains their checked raw inputs under member-local ordinals. A consumer requests its own typed pass readiness and returns an error if its interfaces or stages need an unimplemented path. The whole `postfx_aces` effect passed the existing typed reflection, stage-link and pass decoder. These checks do not realize Vulkan shader modules, texture state, or an ACES draw.

## Native cut

`skylinevice_load_full_effect_member(image, stream, opened, basename, length, expected_vtable)` is the SysV entry for the original size return at PE RVA `0x0855807D`. The byte-guarded detour owns stream closure once on both results and retains the successful terminal progress call. The native entry checks the real path and stream through the mounted I/O owner, retains its owned byte vector, and checks the full-ready and pending legacy shader-copy words before read and again before publication. It calls no legacy shader-copy path. A nonzero pending word refuses this cut, leaving the original conditional wait and unrelated work guarded.

The archive mutex is released for I/O and decoding. Publication reacquires it and checks the same immutable init owner and the still-cold full slot. On success the engine executes its ready stores and parent job completion normally. On failure it returns false to the caller's existing diagnostic. `startup_output::startup_full_effects::full_effects()` returns a retained owner. Its `contains_effect` distinguishes a lookup miss from a decoder failure, `prepare_effect` returns the original init Arc for init effects and a scoped full readiness Arc for other effects, and `semantics()` exposes the seeded numeric and rich metadata view. Any remaining consumers of guest relative offsets or console stage objects stay guarded.

| ELF VA | Original bytes | Pinned curves PE |
|---|---|---|
| `0654D2A0` | `e83bacff01` | Match |
| `0654D2C2` | `84c07502cd41b001` | Match |
| `0654D2CA` | `8805614dea0788055a4dea07` | Match |
| `08548077` | `ff90a0000000` | Match |
| `0854807D` | `8b9d14feffff` | `e9aed6a1fe90` |
| `08548274` | `e807b9a5f8` | `0f0b909090` |
| `08548BC6` | `8b058c77e805` | Match |
| `08548C3A` | `e8614175f9` | Match |
| `08548C46` | `ff15fcb4e305` | Match |
| `08549188` | `cd41` | Match |
| `064B0FB3` | `e858364efc` | Match |

The guards compare the retail ELF against `target/ps5-boot-native-menu-regular-ui-curves-live/retail.exe` at PE RVAs equal to ELF VA plus `0x10000`. The focused arena-host effect tests passed. The full-member results above came from the offline probe. Verification of this hook in another live title run belongs to the boot owner.
