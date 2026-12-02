# Startup slot table GPU backing

The normal replay reached the descriptor-pool exhaustion diagnostic at ELF `0x014CA5DB`. The expanded frame-pointer capture establishes `0x05C5B5A7 → 0x02F3FB60 → 0x08541E80 → 0x05326140 → 0x014C9990 → 0x014CA270`. The assertion compares two descriptor pool counters at `0x014CA29D..2B0`. Both were zero. The child already had a nonzero backing pointer, so this is a failure to obtain a console view after allocation and initialization. The mode-2 `im` job entered on a separate thread in the same capture. Its two 128×72 texture groups have distinct owners. [Normal caller and child capture](../target/ps5-menu-regular-ui-job-im-callers.log)

## Producer and lifetime

The engine function at `0x05C5B460` acquires the mutex at `0x0B10CAF0`. It reads the requested slot count from the config object, saves it at `0x0B10CAC8`, grows its CPU bookkeeping as required, and initializes one 8-byte bookkeeping record per slot. The live count is 600, derived from the observed child count `0x4B000` and the stock count times 512 shift. The distinct canonical CPU source at `0x0B10CAD0` is allocated by `0x05C5B509` with alignment 16 and cleared by `0x05C5B53F`. The two allocations and the published count/history stay under the stock mutex.

The call at `0x05C5B5A7` uses rotating flags 3, byte count `0x4B000`, stride 1, selector 1, options 8, trailing byte arguments `0xFF` and `0x3E`, and the producer's initialized source record. Its initializer contains the source pointer and the exact byte count with the remaining supplied fields cleared. The child path rounds the byte count to 128-byte alignment, leaving this size unchanged, allocates a separate backing, and copies the source into each backing at `0x014C9C70`. It retains each CPU pointer at child `+0x18` and asks for its console view at `0x014C9BB4`. The observed descriptor exhaustion occurred on the first child. The stock flags select three independently allocated children on success. There is one rotating root at this producer.

The CPU source remains live after startup. When the type-3 path claims a slot, `0x05C6F08F` copies 512 bytes from the input object at `+0x200` to the canonical source at `slot << 9`. The peer release path at `0x05C5B6A1` clears the bookkeeping claim and the object's slot index. `0x05C74AD0` maps the selected GPU backing at `0x05C74B0D` and conditionally copies the entire canonical source at `0x05C74B2A`. Keep the stock CPU source and bookkeeping valid even when legacy root `0x0B10CAD8` stays cold.

The three view readers start at `0x0092B6CA`, `0x011E1B13` and `0x06405AA1`. The first lazily looks up metadata hash `0x642529E2` at `0x0092B7AF` and binds the selected child's view against its semantic. The mounted mode-zero catalog has the class-0 row at file offsets `0x1288..0x12A0`, with ID `0x0080` and no names in the row. The second reader also checks view tracking data before proceeding. The stock selector with flags 3 uses the packed base and threshold at shell `+0x20`, taking `(base + (threshold > selected_serial ? 2 : 0)) % 3` with unsigned comparison and wrapping addition. A native refresh must preserve that selection, wait for the selected slot's previous GPU uses and order the write before its next consumer. `0x060385BB` starts retirement under the stock mutex. It releases the children before freeing the canonical CPU arrays. Keep retirement guarded until the native owner can retire references and release its buffers under the renderer device lifetime.

## Cut

Intercept only `0x05C5B544` before the shell allocation. Pass the image, R15 source, R14D exact byte count and RBX exact initializer length to `skylinevice_prepare_startup_slot_buffer`. The native call checks the matched producer, the cold legacy root, the live count and source pointer, and the complete zero source. It uses the process renderer device and the existing host-visible `OwnedBuffer` allocation and full-write path. The three storage backings publish together. No console shell, descriptors or GPU commands are constructed.

| Result | Continuation |
|---|---|
| 1 | `0x05C5B5DE` releases the real mutex and runs the normal cookie/return. |
| 0 | `0x05C5B5B4` enters original checked allocation failure. It traps at `0x05C5B5DC` for a valid thread ID and reaches the unlock path for the -1 sentinel. |
| 2 | Diagnose the invalid producer, unsupported shape or other Vulkan failure before publishing. |

Both rejoin sites expect the unchanged stack from before `0x05C5B584`. Preserve the stock CPU registers. The failure ingress has already been relinked for TLS. For an admitted native owner, guard the map, the three view readers and the retirement cut using `skylinevice_startup_slot_buffer_is_native`. No later shader or refresh has been exercised by the standalone construction test.

| ELF VA | Retail | Pinned PE at ELF + `0x10000` |
|---|---|---|
| `05C5B544` | `bf40000000` | Match |
| `05C5B538` | `4c893d91154b05` | Match |
| `05C5B5A7` | `e8b4452efd` | Match |
| `05C5B5B4` | `64488b042500000000` | `e9d3bdd00990909090` |
| `05C5B5DE` | `488d3d0b154b05` | Match |
| `014CA5DB` | `cd41` | Match |
| `05C74B06` | `488b3dcb7f4905` | Match |
| `0092B6CA` | `488b1d07147e0a` | Match |
| `011E1B13` | `488b1dbeaff209` | Match |
| `06405AA1` | `4c8b353070d004` | Match |
| `060385BB` | `488b1d16450d05` | Match |

The byte checks use the retail ELF and the `ps5-boot-native-menu-regular-ui-job-im-callers` PE from the captured run. The isolated Windows Vulkan test allocated and initialized three distinct buffers and rejected a short source.
