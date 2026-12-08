# Startup slot table GPU backing

The normal replay reached the descriptor-pool exhaustion diagnostic at ELF `0x014CA5DB`. The expanded frame-pointer capture establishes `0x05C5B5A7 → 0x02F3FB60 → 0x08541E80 → 0x05326140 → 0x014C9990 → 0x014CA270`. The assertion compares two descriptor pool counters at `0x014CA29D..2B0`. Both were zero. The child already had a nonzero backing pointer, so this is a failure to obtain a console view after allocation and initialization. The mode-2 `im` job entered on a separate thread in the same capture. Its two 128×72 texture groups have distinct owners. [Normal caller and child capture](../../target/ps5-menu-regular-ui-job-im-callers.log)

## Producer and lifetime

The engine function at `0x05C5B460` acquires the mutex at `0x0B10CAF0`. It reads the requested slot count from the config object, saves it at `0x0B10CAC8`, grows its CPU bookkeeping as required, and initializes one 8-byte bookkeeping record per slot. The live count is 600, derived from the observed child count `0x4B000` and the stock count times 512 shift. The distinct canonical CPU source at `0x0B10CAD0` is allocated by `0x05C5B509` with alignment 16 and cleared by `0x05C5B53F`. The two allocations and the published count/history stay under the stock mutex.

The call at `0x05C5B5A7` uses rotating flags 3, byte count `0x4B000`, stride 1, selector 1, options 8, trailing byte arguments `0xFF` and `0x3E`, and the producer's initialized source record. Its initializer contains the source pointer and the exact byte count with the remaining supplied fields cleared. The child path rounds the byte count to 128-byte alignment, leaving this size unchanged, allocates a separate backing, and copies the source into each backing at `0x014C9C70`. It retains each CPU pointer at child `+0x18` and asks for its console view at `0x014C9BB4`. The observed descriptor exhaustion occurred on the first child. The stock flags select three independently allocated children on success. There is one rotating root at this producer.

The CPU source remains live after startup. When the type-3 path claims a slot, `0x05C6F08F` copies 512 bytes from the input object at `+0x200` to the canonical source at `slot << 9`. The peer release path at `0x05C5B6A1` clears the bookkeeping claim and the object's slot index. `0x05C74AD0` maps the selected GPU backing at `0x05C74B0D` and conditionally copies the entire canonical source at `0x05C74B2A`. Keep the stock CPU source and bookkeeping valid even when legacy root `0x0B10CAD8` stays cold.

The three view readers start at `0x0092B6CA`, `0x011E1B13` and `0x06405AA1`. The first lazily looks up metadata hash `0x642529E2` at `0x0092B7AF` and binds the selected child's view against its semantic. The mounted mode-zero catalog has the class-0 row at file offsets `0x1288..0x12A0`, with ID `0x0080` and no names in the row. The second reader also checks view tracking data before proceeding. The stock selector with flags 3 uses the packed base and threshold at shell `+0x20`, taking `(base + (threshold > selected_serial ? 2 : 0)) % 3` with unsigned comparison and wrapping addition. A native refresh must preserve that selection, wait for the selected slot's previous GPU uses and order the write before its next consumer. `0x060385BB` starts retirement under the stock mutex. It releases the children before freeing the canonical CPU arrays. Keep retirement guarded until the native owner can retire references and release its buffers under the renderer device lifetime.

## Ownership (r199)

There is no dedicated owner. The title's own producer, refresh, readers and retirement run stock; the console half is served by the shared primitives:

| ELF VA | Now |
|---|---|
| `05C5B544` / `05C5B5A7` | Stock: allocates the 0x40-byte shell, publishes it at `0B10CAD8`, calls `02F3FB60` (mode 3, count `0x4B000`, stride 1, kind 1, flags 8, tag `0xFF`, alt `0x3E`). The shared `02F3FC79` cut replays stock for this caller (its return `05C5B5AC` is not the cut's key). Flags bit 7 clear selects `05326140 -> 014C9990`; each lane's console view is the native `startup_prim_misc` record taken at the `014C9BB4` cut (keyed by aux `[lane+0x28]`, initial content = the zeroed CPU source, `aux+0x18` null). |
| `05C74B06` / `05C74B0D` | Stock shell load and `0133E600` lane lock. |
| `05C74B2A` | Stock `memcpy(lane+0x18, source, count << 9)`, then `skylinevice_prim_misc_refresh_backing(image, [rbp-0x20] lane, [rbp-0x50] destination)` re-uploads the lane's whole CPU backing into its native root (the root is a separate HOST_VISIBLE buffer, not a mapping of `+0x18`). 0 = no native root (stock lane), 1 = mirrored, 2 = trap. Installed by `attach_ps5_prim_misc`. |
| `0092B6CA`, `011E1B13`, `06405AA1` | Stock readers. |
| `060385BB` | Stock retire: `00C95770` per lane (vtable `0A3DB2F0`, slot 1 = `002F0BE0`, inlined destroy) -> `002F2630` -> `002F272C`, where `skylinevice_prim_misc_retire` drops the native view and root. |
