# Row 180 native record upload and binning bindings

The windowed startup factory at ELF `063EF72D` creates the 1,024 × 24-byte record table. The CPU producer and its frame upload are separate from that factory. This note follows the pinned retail ELF identified in [the resource-family trace](../../target/ps5-63ef5e0-resource-family.md). ELF addresses below use the original image, with `0x10000` added for the staged PE.

## Record upload and lifetime

- `064D4449` ensures an initial 1,024-record CPU reserve via `03F92680`. That function allocates `count * 24` at alignment 4, carries forward the existing live records, frees the old allocation and publishes the pointer at `BDB6A38` and capacity at `BDB6A30`. The branch at `06403759` grows the same reserve.
- `03232893` resets the live count at `BDB6A34`. `06403418` checks the reserve before the append at `0640344B–064034E0`, which writes the first four dwords as two pairs and writes a packed dword at each of offsets 16 and 20. The native transfer preserves all 24 bytes per record as authored.
- `03235AE8/03235AF8` require a nonnull GPU table and nonzero count. At `03235B67` the destination in RSI has kind 0, current `[BDB05B0]` at +8, zero offset at +0x10, and -1 at +0x18. RDX is a kind-1 CPU source with `[BDB6A38]` at +8, exactly `24 * [BDB6A34]` at +0x10, and zero at +0x18. RDI identifies the current stock recorder. The buffer arm in `0026AE76` reserves aligned command-owned data and copies the CPU bytes at `0026AF27`. Its command preparation follows that copy.
- The tracking operation before the upload is **99** at `032359E4`. The operation after the upload, including the stock zero-count rejoin, is **83** at `03235BA7`. Both have the original root/tag checks and call `0023F890`. A separate consumer-tracking call is at `06405963/82`. Vulkan dependency scopes come from the selected producer and consumer.
- `00925736/009258BC` publish the inline view to the two context variants under class 0 hash `11934694` (full semantic registry ID 1536). The semantic is also recovered at the existing BVH skinning declaration. Frame recording retains an Arc through completion or abort. Stock family teardown occurs at `04179D88`; a native draw or dispatch using the root must retain its own frame lease. The final GPU reader remains selected per frame.

## Typed and relative bindings

`06414250` has direct callers at `036B2375`, `06309389`, `06313E31`, `06319BA8`, `06337B64`, and `06337ED4`. Its R12 fallback at `06414376` runs only for a null incoming view. The replacement view is one texel of `R32_UINT` at `BDB05E8`, and the engine binds it under class 0 hash `0C0C53C3` (registry ID 2413) when that semantic is active. The native API resolves the view and leaves the original explicit-view branch to its existing owner.

`06414507/45` select `BDB7E88` and `BDB7E90` in that order. Their one-element structured ranges are 4 and 16 bytes. The engine copies the caller's 0x50-byte constants, overwrites +0x38 and +0x3c with descriptor indices, writes the scalar bits from `D79B164` at +0x40, and uploads under class 3 hash `3806A41F` (registry ID 321) if present. The native API updates exactly those three fields using descriptor indices returned by the selected frame descriptor writer. It retains both roots. The writer must publish both ranges in the table indexed by the lowered shader and retain that table through the frame.

The mounted `shader_binning_utils` effect declares both semantics. Its technique `ShaderBinningUtils` (hash `9ADA5704`, ordinal 0) has these compute stages in pass order:

| FXDB stage (family 5) | Mounted shader |
|---:|---|
| 1386 | `CS_ClearShaderBins` |
| 1387 | `CS_GenerateShaderBinOffsets` |
| 1388 | `CS_ClearShaderBinCoordCounts` |
| 1389 | `CS_GenerateShaderBins` |
| 1390 | `CS_GenerateShaderBins_Tiled` |

The same two semantic declarations occur in other mounted effects, including `indirect_diffuse_lighting`, `hair_bvh_resolve` and `sr_tracing`. The selected dispatch and its actual descriptor readers are still required to assign a descriptor namespace, descriptor type, and first/last GPU accesses. The three small inline buffers retire at `04179E67/7C/91`.

## Handoff and next observation

`startup_row180_record_operations` exposes `record_table_update` with the exact source prefix and established preceding and following Vulkan access scopes, `table_binding` for the table view, `uint_fallback` for the null typed operand, and `binning_constants` for the two real descriptor indices. These use the root owner's `acquire` and `retain_for_recording`. Focused Rust testing verified empty, mismatched and over-capacity rejection and acceptance of the full 24,576-byte prefix.

Keep the root owner's first-use guards. For the next selected upload, the bounded observations are at PE `032459A9` (before first stock tracking access) and `03245B67` (pre-call), with the latter requiring native frame mapping for the RDI recorder plus the RSI/RDX records. Once the relative binding is reached, capture the caller return address at PE `06424250` to distinguish the six caller paths, then observe the actual dispatched lowered stage, the descriptor references for constants +0x38/+0x3c, and their read/write use. At PE `06424376`, the stopped branch has a null R12 by construction. None of these frame operations was invoked by this worker during title startup.
