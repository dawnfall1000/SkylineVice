# Deferred graph CPU record lanes

The [authored-geometry boot](../../target/ps5-menu-regular-ui-authored-geometry.log) reaches the `deferred_tiled` lookup at `0394BF58` under `03949A5B`. Its diagnostic stops before the later record growth. The growth contract below comes from the original PE instructions and their consumers.

| Caller | Record header | Predicate | Original return |
|---|---|---|---|
| `0394C674 → 025D7700` | `0B3EFB60` | Capacity at most `0x1F3F` | `0394C679`, then `0394C54C` |
| `0394C6A0 → 025D7700` | `0B3EFB70` | Capacity at most `0x1F3F` | `0394C6A5`, then `0394C628` |

Both calls pass `ESI=0x1F40` and the selected header in `RDI`. The two independent headers have capacity at `+0`, live count at `+4` and a CPU record pointer at `+8`. At `025D771A` the title allocates 8000 × 16 bytes with four-byte alignment through `005D0100`. It copies only the live prefix at `025D7751` and frees the previous allocation through `003A4CA0` at `025D775E` before storing the new pointer and capacity. The live count and unused bytes are preserved as in stock. No image, GPU allocation or view is constructed at these sites.

The first original caller resumes CPU setup of the next separate array at `0394C54C`. The second reaches the stock cookie check and the independent CPU tail operation at `0394C64D → 03F957E0`, with header `0B3EFB90`. The indexed graph-building code at `00E3CCBF` resets a record lane's live count. The later upload takes the selected count at `062FA0DA`, computes its byte size, and copies the record prefix into the separate upload range at `062FA1E4`. No upload or descriptor change is performed by the grow. The old CPU allocation can be released at the grow once that instance's live records have been copied under the title's existing ordering. Final graph shutdown of the active record headers was not observed. The pair stays in the original heap, with no second owner or separate teardown requirement introduced.

`attach_ps5_deferred_graph_records.install_deferred_graph_records` checks both original callers and hooks `025D771F` after the genuine allocator returns. The new Rust producer checks the exact two caller/owner identities, their common parent, capacity and extents before taking over a successful allocation. It copies the live records, releases the old allocation through the matched title free and publishes the pointer and capacity. Success rejoins the original epilogue at `025D7738` with the actual allocator result in `RAX`. A null allocation, different caller or unsupported header continues at `025D7726` after replaying the original instructions exactly once. The dispatcher, original allocation failure behavior and all other callers retain stock execution.
