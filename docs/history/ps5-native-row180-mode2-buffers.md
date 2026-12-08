# Row 180 mode-two buffer group

The mode-two path calls `0252BD20` at `064D3CC4` and returns to `064D3CC9`. The first five independent backing allocations all have `RDX=1`, null input in `RCX`, zero in `R9D` and a zero previous-root argument. `025D58D0` and `014C9990` therefore take their owned allocation branches without a source copy. This producer is separate from row 180's 576-byte initialized default buffer.

| Factory call | ELF slot | Count × stride | Flags, format arguments | Native binding |
|---|---|---|---|---|
| `0252C0B0 → 025D58D0` | `0D6FF308` | `0x180 × 8` | `88, 2D/0` | Structured buffer, `0xC00` bytes |
| `0252C0E2 → 0135DB40` | `0B9AAB88` | Full range of `0D6FF308` | View recipe `{0, UINT_MAX, 0}` | Separate view reference over the first backing |
| `0252C11C → 014C9990` | `0D6FF2E8` | `0x401 × 4` | `108, FF/24` | Inline `R16G16_UINT` view |
| `0252C160 → 014C9990` | `0B9AAB20` | `12 × 4` | `108, FF/2A` | Inline `R32_UINT` view |
| `0252C19A → 014C9990` | `0B9AAB28` | `12 × 4` | `108, FF/2A` | Independent inline `R32_UINT` view |
| `0252C1CE → 014C9990` | `0D6FF310` | `0xF8 × 0x200` | `108, 2D/0` | Structured buffer, `0x1F000` bytes |

The original buffer-view decoder dispatches selector `24` through `013430EB`, yielding AGC format `1B` with RG routing `22C`. Selector `2A` reaches `01343306`, yielding AGC format `14` with routing `204`. The two structured roots bind a full storage-buffer byte range. The typed members use real Vulkan buffer views in addition to the backing handle.

The stock CPU code records context state for later GPU use. At `0092B243–0092B259`, the inline views for `0D6FF310` and `0D6FF308` are passed together to `0092E5C0`. The explicit view of the first backing has three direct consumers, `02E3A5FD`, `02E3A70B` and `062F898E`. The three typed roots are used together in the sequence beginning `062F7B99`. The following command records at `062F7C60`, `062F7CD4` and `062F7D48` use the three distinct roots and feed `0026A900`. Later descriptor binds for the small uint roots include `062FCE7C` and `062F8D46`. The recovered direct CPU references do not establish an initial payload write. The GPU access direction, barriers and first writes still require the consuming recorder. The fragment guards the direct reads until that recorder can acquire the correct lease.

Cleanup removes the explicit view at `063D289A` before the aliased root at `063D28F8`. The remaining roots are then removed at `063D2914/2930/294C/2968`. Each hook executes before the stock test, so nullable guest slots still retire native resources. The original guest releases remain in place. The owner exposes `startup_row180_mode2_buffers::acquire(image, slot_elf)` and `retain_for_recording`. A later stock recreation gets a distinct backing, while previously acquired recordings can retain their old backing through the submission fence.

`attach_ps5_row180_mode2_buffers.install_row180_mode2_buffers` checks the stock entry and call/store windows and rejoins every factory at `call+5`. Out-of-scope callers and preexisting stock roots take original calls. Genuine nullable native allocation failure uses the original null store, and an explicit view's missing-root path replays the original `0135E038` diagnosis. Unsupported native descriptor construction guards the producer.

## Straight-line continuation

The [footage-sweep reconciliation](../../target/ps5-row180-footage-sweep-reconciliation.md) identifies the rest of the same constructor. All seven roots pass `RDX=1` and `R9D=0`. The first three pass zero as the previous-root argument. The four remaining factories pass their specific previous-root slot. Each explicit view uses `{0, UINT_MAX, 0}`, with its existing view slot as the third argument.

| Factory call | Root slot | Count × stride | Flags, format arguments | Explicit view call and slot |
|---|---|---|---|---|
| `0252C202` | `0B9AAEB8` | `0xF8 × 8` | `88, 2D/0` | `0252C234`, `0B9AAEC0` |
| `0252C264` | `0B9AAEC8` | `0x1F0 × 8` | `108, FF/0A` | Inline `R16G16B16A16_SFLOAT` |
| `0252C298` | `0BF6DFB0` | `0x1E0 × 4` | `90, 27/0` | `0252C2BC`, `0B9AABC8`, full raw range as `R8_UINT` |
| `0252C326` | `0B9AAD60` | `13 × 4` | `98, FF/2A` | `0252C35B`, `0B9AAD68`, `R32_UINT` |
| `0252C393` | `0B9AAD70` | `13 × 4` | `98, FF/2A` | `0252C3B7`, `0B9AAD78`, `R32_UINT` |
| `0252C3F1` | `0B9AAD40` | `0x180 × 8` | `88, 2D/0` | `0252C419`, `0B9AAD50` |
| `0252C44D` | `0B9AAD20` | `0x180 × 8` | `88, 2D/0` | `0252C479`, `0B9AAD30` |

Only `0252C326` has initial bytes. After the preceding view call, `0252C2CC/2D2` clear all `0x34` bytes starting at `RBP-0x70`. `0252C2E2/2E5` write that pointer and byte count to the new recipe at `RBP-0x98`. The native owner checks the recipe and copies its exact contents to host-visible Vulkan memory. `0252C393` uses the same dimensions and format with a null source and a fresh backing. The stock `FF/0A` dispatcher at `0134317E` yields AGC format `47` and `FAC` routing. The raw `27` branch at `0135E262–0135E387` defines the byte-addressable view over the entire backing. No GPU operation is submitted during the constructor.

The explicit views retire at original loads `063D2984/2A1A/2A94/11C0/1489/15F1`, before their respective roots at `063D29E2/2A78/2AF2/121E/14F7/165F`. The half-float root retires independently at `063D29FE`. Genuine frame-held leases outlive these slot removals until the recording fence completes. When a pair's stock slots are already populated, the original constructor and cleanup retain that pair. The alternate indexed stock recreation calls near `041FF328/34F/771/798` retain their stock behavior for unrelated indices and guard a conflicting recreation of an active native member.

The raw view is bound at sites including `036A78E2`, the half-float root is used by the context around `063D306B`, and the two small uint views reach conditional selection at `063D459B`. The two last structured pairs also appear in indexed bind tables. Those guards check the index or final pointer actually selected by stock code, so alternate slots still reach the original reads. GPU access transitions and payload use remain with the future recorder.

The expanded installer rejoins the last view at `0252C47E` and leaves the following stock CPU initialization and calls at `0252C4D3/4DF/4E4` in place. The normal sequencer reports the actual retained counts at the last native view. The isolated check verified all 139 patch bytes against the footage-sweep PE and the release-profile arena host checked successfully. The sole integrator owns live verification.
