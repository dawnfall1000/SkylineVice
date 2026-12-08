# Retail indirect-lighting startup

The scene producer calls three owners in order. The original capability byte at ELF `0x0E7C2180` selects the name passed in RDI for each owner. Denoising always uses its own fixed effect. The mounted mode-one FXDB at `platform:/shaders/v2/fxdb/sga_ps5_final.fxdb` confirms all seven names and the selector ordinals.

| Scene call → owner | Mounted effect ordinals, base / BVH8 | Stock selector slots and mounted values |
|---|---|---|
| `0x064D5B79 → 0x02998320` | `indirect_light_probes` 115 / 116 | `0x0B3F2360` = 0 for hash `C7CC7DAF` |
| `0x064D5B7E → 0x062FE5C0` | `indirect_diffuse_lighting` 113 / 114 | `0x0B3F0438–39` = 1, 0 for `5541FF88`, `04A973A7` |
| `0x064D5B83 → 0x06325480` | `sr_tracing` 753 / 754 and `sr_denoising` 755 | `0x0B3F4658–59` = 0, 0 for `7E204E39`, `147FE5A7` |

## Checked CPU cuts

Register `startup_indirect_lighting.rs` and `startup_indirect_lighting_resources.rs` beneath `startup_output`. The isolated attacher passes the PE image base and the stock-selected RDI to `skylinevice_prepare_indirect_lighting_selectors`. EAX 0 replays the original required lookup with the original arguments. EAX 1 means the mounted catalog resolved both requested SR rows or the selected indirect-lighting row and published the stock selector bytes. EAX 2 stops. [Isolated installer](../../tools/title-startup/installers/post/attach_ps5_indirect_lighting.py)

Addresses below are ELF VAs. The corresponding PE RVAs are ELF + `0x10000`. The start-inclusive, end-exclusive cut bytes matched the original ELF and the stock converted PE.

| Cut and rejoin | Stock replacement span SHA-256 | Live state on the admitted route | First resource call |
|---|---|---|---|
| `0x02998362..0x029983A7` | `b40995b04d2b9b224cf154ee4953a880db6845479b37e13d05edfe1337af35be` | Replay `4889e04c8d7318` for RAX and R14. R12D is zeroed before the cut and is callee-saved. | `0x029983F2`, bytes `e8796f2800` |
| `0x062FE681..0x062FE6EA` | `9f18e24dbf658f8443d2011b17ea433689ab3773fa47acf22a1d2e56371496ee` | Replay `4889e04c8d4318c5f857c0` for RAX, R8 and XMM0 before the rejoin. | `0x062FE732`, bytes `e8390c92fc` |
| `0x0632554D..0x063255E2` | `64eee7bfc8e2c0a179fd6619dd44851cc0cd2e37e407dbd415fe6f3fb382516f` | Replay `4889e04c8d4360c5f857c0` for RAX, R8 and XMM0 before the rejoin. | `0x0632562A`, bytes `e8419d8ffc` |

## Resource preparation and lifetime

The three embedded calls use `0x02C1F370` with flags `0x104`, stride 16 and the stock counts below. The adjacent probes call at `0x0299844A → 0x014C9990` uses stride 128, count 28, flags `0x108` and explicit raw/structured format `0x2D`. The latter factory publishes its full-range structured view at object `+0x28`. All four pass a 32-byte-aligned stack reservation in the source record. The original copies at `0x02C1F604` and `0x014C9C70` consume exactly the source record's byte count. The callers set the descriptor fields without populating the reservation in this intervening setup. The native producer reads those exact bytes before the stack unwinds and retains each range as an independent Vulkan storage buffer. It uses host-visible memory for the initial copy and transfer-destination usage for subsequent whole-range uploads. It does not initialize the reservation to a fabricated value.

| Factory | Logical slot, range | Binding and later update evidence | Retirement |
|---|---|---|---|
| `0x029983F2` | `0x0B3F2D08`, 35 × 16 | `0x036A2880` caches the root under semantic `0x0B3F2D48`. `0x0315D438` submits a `0x230`-byte CPU source into the original upload recorder. | `0x0630E985` |
| `0x062FE732` | `0x0B3F0440`, 34 × 16 | `0x036A3399` caches the root under semantic `0x0B3F0480`. `0x06304DEC` submits a `0x220`-byte upload. | `0x06301DF5` |
| `0x0632562A` | `0x0B3F4668`, 52 × 16 | `0x0092AFB9` caches the root in the same context bank. `0x0632D282` submits a `0x340`-byte upload. | `0x063296D5` |
| `0x0299844A` | `0x0B3F2D50`, 28 × 128 | `0x00928FF0` loads the heap root and `0x00928FFC` reads its full-range view. `0x036A0F4D` begins a conditional transition. | `0x0630E9B3` |

The original backing failures return false at `0x02C1F63A` and null via `0x014C9CBA`. The native factory preserves those return values on recoverable Vulkan allocation failure. On a successful adjacent preparation, the native owner retains the real binding and leaves the stock heap pointer empty. The installer guards the recovered stock binding, transition and upload uses for native owners. It preserves stock behavior when the selectors take the stock path. Retirement detaches the sidecar. A native recording can acquire its range and retain the lease through abort or GPU completion. The native consuming recorder, live first binding and exact timing of retirement still require verification. The stock class/hash semantic queries remain at `0x0299ADE0`. [Rust owner](../../crates/skylinevice-arena-host/src/post/startup_indirect_lighting_resources.rs)
