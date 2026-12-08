# Row 180 authored geometry

`064D3CB5 → 02C22F40` calls the four retail CPU builders in their original order. Each builds both streams before calling `02C1EA40` with primitive `4`, vertex layout `2`, and a separate `UINT16` index stream. Layout `2` gives a 24-byte vertex record via the stock table at `09C947E8`. The producer later publishes the returned CPU shell in the original slot. Addresses are ELF virtual addresses. PE RVAs add `0x10000`.

| Builder | `02C1EA40` call and return | Original store and slot | Vertex count × stride | Index count × stride | Direct consumer |
| --- | --- | --- | --- | --- | --- | --- |
| `02C235B0` | `02C23C0C → 02C23C11` | `02C22F49 → BF00F28` | `256 × 24` | `1440 × 2` | `01986BF4` and `036B8675` |
| `02C22F80` | `02C231C8 → 02C231CD` | `02C22F55 → BF00F30` | `24 × 24` | `36 × 2` | `036B82F5` |
| `02C231F0` | `02C2357A → 02C2357F` | `02C22F61 → BF00F38` | `32 × 24` | `180 × 2` | `036B8751` |
| `02C23C40` | `02C2452E → 02C24533` | `02C22F6D → BF00F40` | `130 × 24` | `768 × 2` | `036B8569` |

`02C1EA40` keeps its lazy CPU layout setup. `02C1EBE5` and `02C1EBFD` call `0252B590` on the original packed declaration with original selectors `1` and `2`, publishing `E3D1EC0` and `E3D1ED0`. It allocates its original `0x90`-byte CPU shell, initializes both embedded wrapper headers, and publishes primitive/layout/index-count fields at `+8/+9/+0A` after the two uploads. `01987310` and the inline draw path at `036B82F5` read the second layout, shell, vertex stride and index count for indexed drawing. The installer guards all five verified first wrapper loads when the matching native mesh has been selected. Translated recording can obtain `row180_geometry(image, selector)` and retain both native buffers through its frame fence.

## Checked upload and retirement ABI

The installer qualifies the original row return `064D3CBA`, the selected builder, and its intermediate return into `02C22F40`. All other callers execute the original `02C1F370` with its exact return address and stack arguments. The selected bridge receives `(image, original_rbp, stream, stride:count, original_r14_shell, original_r8_descriptor)` in `RDI`, `RSI`, `EDX`, `RCX`, `R8` and `R9`. The engine descriptor yields the source pointer and byte count, then 21 zero bytes. Its initialized source is copied byte-for-byte into one host-visible Vulkan vertex or index buffer. There is no guest descriptor publication or GPU command submission at this boundary.

| Cut | Pinned bytes | Rejoin |
| --- | --- | --- |
| `02C1EB1A` | `E8 51 08 00 00` | `02C1EB1F`, original index setup |
| `02C1EB5D` | `E8 0E 08 00 00` | `02C1EB62`, original CPU shell metadata |
| `064DE3DF` | `4C 8B 35 42 2B A2 05` | `064DE3E6`, original shutdown |

A failed stock CPU shell allocation follows the original upload behavior. For native allocation exhaustion, the hook reads the stock allocator failure-policy byte at `+18`. The ordinary failure returns zero, and the fatal policy issues the stock `INT 41h` diagnostic. A malformed native contract stops at the checked upload cut. Retirement verifies all four original shell identities before withdrawing lookup leases. Stock still destroys each index wrapper before its vertex wrapper, then frees the CPU shell. Since stock leaves these slot values present, the next scoped creation accepts only the captured retired identities or cold null slots. Frame-held references survive retirement until GPU completion.

## Validation and integration

The CPU-only validation ran a local copy of each original builder, using capture sinks for the two streams and the host C runtime for `sinf`/`cosf`. It verified the four count/stride pairs above, finite vertex lanes, and maximum indices `255`, `23`, `31`, and `129`. Production checks all four deterministic index fingerprints and the literal second mesh's vertex fingerprint. It records exact live vertex fingerprints for the three math-generated arrays without imposing the host CRT diagnostic's rounding on the title. No authored mesh data is stored in this source. [Validation script](../../target/row180-four-geometry-verify-worker.py) [CPU results](../../target/row180-four-geometry-verify-worker.log)

The installer validates all eight emitted cuts and eleven additional unchanged parent, builder, and layout call windows against the original ELF. Those windows matched the weathering-buffer PE. Decoding the generated thunks verified both six-register SysV setups, original-call replay, and return and fatal branches. The locked whole-workspace release check passed with the final fingerprint and retired-identity checks. The boot owner received the isolated `attach_ps5_row180_geometry.py` installer. Live publication and draw recording remain with the designated integration and frame owners.
