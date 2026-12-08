# Mounted startup FXDB through native IOCP

> **Retired in r152.** The native bank, its lanes and reads described here were removed; the title's AppApr bank, streaming allocator and reads run stock over the native libSceAmpr provider. See [AMPR memory](../engine/ps5-ampr-memory.md#native-ampr-provider-r152). Kept as history.


The pinned retail startup selects `platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb`, opens it through the mounted device, allocates the title CPU destination, and requests `0x1A433C` bytes. The raw mounted reader supplies the physical range dynamically. For this dump the backing resolves to APR file ID 11 and offset `0x0E980000` in the local `shaders.rpf`. The bridge requires the captured stream, device, member handle, requested length, and destination to match. It accepts the extracted launch stage only when the pinned APR resolver returns the same backing ID and length for the staged file. [Raw path trace](../../target/ps5-fxdb-physical-pass11.log)

The engine owns a bounded queue and charges the destination allocation through FIFO retirement. It selects runnable work by descending priority and earliest first-use deadline, and holds dependents until their producer is terminal. IOCP retains the archive handle and destination until the platform reaps the request. The startup worker waits for the receipt, copies complete bytes into the original CPU destination and returns through the mounted reader's original cursor update. The original buffered-read return validates the extent again and publishes the parsed catalog on a second bank receipt. Refusals before admission dispatch to the original helper. Terminal native errors return through the helper's failure edge.

The normal replay reported the full IOCP read at serial 2 and catalog publication at serial 3. The `0x1A433C` bytes captured from the title destination had SHA-256 `2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1`, equal to the earlier stock read. The loader returned AL=1, executed its original ready store, and the focused run stopped at the next `im` call with the ready byte set. [Native IOCP trace](../../target/ps5-native-streaming-fxdb-final.log)

## Retail address evidence

| ELF VA | Role and evidence |
|---|---|
| `0x085480C8` | `read_mounted_effect_database` dispatch. Mode-zero FXDB read passes the selected device, live member handle and original CPU allocation. |
| `0x01CA5AD0` | Mounted member read. The uncompressed path clamps the logical range before calling `0x02D483E0`, then updates the stream cursor at `0x01CA5F38`. |
| `0x02D483E0` | Mounted positional read router. The raw branch computes the backing range before selecting the downstream file device. |
| `0x02D484A8` | Raw backing dispatch. The live arguments are app device, resolved file object, physical offset, original CPU destination and clamped length. The selected `+0x68` target is `0x083FA4A0`. |
| `0x083FA4A0` | App-device positional read. Loads backing length from `file+0x10`, clamps, and uses the file ID at `file+0`. |
| `0x083FA4D0` | Native attachment site, PE RVA `0x0840A4D0`. Stock bytes `E8 1B F2 FF FF` call `0x083F96F0` with `(id, destination, physical offset, length)`. The helper's boolean controls the signed return at `0x083FA4DF`. |
| `0x085480CB` | Buffered FXDB result. The original title consumption and catalog receipt require the same member and exact returned extent. |

## World streaming handoff

The renderer device enables the supported decoder route in EXT, NV, compute, CPU preference order and constructs upload staging lazily. `with_stream_upload` uses the renderer's device and queue. A world producer still needs to supply the mounted file identity, physical range, codec and layout, the owned destination, and the first consumer's Vulkan access and lifetime. The startup control ends in the CPU FXDB catalog. [World capture plan](../engine/ps5-world-streaming-evidence.md)
