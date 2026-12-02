# Row 180 archive and freelist consumers

The mode-two parent calls both stock routines after the geometry arena has committed at ELF `064D3B9D`. Keep the parent calls at `064D3CA6` and `064D3CAB` and the stock CPU state they produce. The mapped Vulkan buffer supplies coherent CPU pointers. The layout owner holds its arena through stock cleanup, and later GPU consumers must acquire the same allocation and obey its slot completion rules.

## Archive copy

`06996370` reads the archive object at `C16B430`, whose `+8` field is a u16 row count and whose `+0` field points to 32-byte rows. An empty object still performs the original catalogue cleanup and clears the root. The root itself is required by the original load. Each row supplies a data pointer at `+0`, key at `+10`, and u32 dimensions at `+14/+18`. Its payload occupies 48 bytes per instance.

The original locked byte reservation at `069963CE` uses u32 cursor `E639E9C` and capacity `E639E98`. Exceeding capacity takes the original `UD2` at `06996660`. On admission, `069963E6` adds the class-three second-bank append base `E639E90` and `06996400` derives a 48-byte instance index relative to slot zero at `E639D48`. The bridge at `06996412` verifies the full product, record phase, and committed destination slice, then runs the original copy. A zero-byte copy may retain its original null source. The hash-table publication and the original archive release remain stock.

## Freelist initializer

`0653BD90` visits 24 fixed key/stride pairs at `09E1F150/09E1F1B0`. It takes the real configured count, using one for an absent key or `-1`, and reserves one extra stride per row as in the earlier sizing pass `03DF10C0`. `0653BE1E` substitutes only the common mapped origin for the row alignment divide. The original guest global `E3BED90` remains intact. The ordinary rows start at `E639EB0` in the second bank. The final row starts at `E639E18` in the first bank and uses 48-byte records over `E639E20` bytes.

The original wrapper allocation failures publish null or preserve the allocator override. The original 0x1FFFF count cap at `0653BECC` and 0x5FFFFF byte cap at `0653C21D` determine whether links are written. The inner hooks after those checks bound actual writes before replaying the stock initialization. They read the exact sized callback reserve from the verified parent frame at `RBP-0x1528`, or the final first-bank byte capacity from `E639E20`. The first dword of every record holds the next index, with `0x1FFFF` at the last record. Even a declared count of zero writes a terminating dword at the selected head, so a missing mapped head follows a focused rejection. The original counter, semantic queries, callback tables, and final list publication remain in place.

The four checked hooks are installed by `attach_ps5_row180_arena_consumers.install_row180_arena_consumers`. Without a published native layout they replay the original paths, including the original arena-origin load. The footage-sweep PE matches all four byte windows and both untouched parent call sites. The later range-rows run confirms an extra first-bank size of `0xEA600` and callback budget `0xB7C140`. It stopped before either dependent call, so the first combined normal boot still needs to witness their original returns.

For the canonical retail IDA batch, the exact ELF anchors are `06996370` (copy archive region instance records), `069963CE` (reserve archive instance bytes), `06996412` (copy reserved records), `0653BD90` (initialize mode-two freelists), `0653BE1E` (load common relative alignment origin), and `0653BED5/0653C226` (initialize ordinary/final link heads). Preserve any existing names and attach the stock byte evidence and trace limit above.
