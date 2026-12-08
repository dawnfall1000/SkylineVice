# Cold `im` position-stream aggregate

The cold producer at ELF `0x02522500 → 0x02C20180` builds one immutable draw-input stream with seven `float2` records. The native object owns the 56 GPU-readable bytes and their logical view on the existing Vulkan device. The staged title has yet to reach the original call. An isolated run of the retail CPU producer and a separate Vulkan copy/readback establish the input bytes and native allocation. [Native module](../../crates/skylinevice-arena-host/src/post/startup_im_resources.rs) · [Earlier `im` call sequence](ps5-native-effect-registry.md)

## Producer and exact bytes

ELF `0x025221BC` bypasses construction when the aggregate slot `0x0E383CC8` holds an existing owner. The cold branch interns one dword `0x00000800` with ESI=1 and EDX=ECX=0 at `0x025221DD`, then stores the recipe identity at `0x0E383CD0`. The interner hashes the exact `4*count` bytes before probing its shared cache under the lock at `0x0E3B5180`. The native key preserves the verified zero-option path. Among the preceding nine calls, the first and eighth have the same three dwords and must share identity. The cold one-word position key is distinct. The earlier keys are available separately for interning by their actual owner. Their full native input/pipeline interpretation remains a separate dependency.

The stack layout at RDI in `0x02C1DE10` has 52 attribute slots. Only slot 0 is enabled, format byte `0x10`. The first dword retains the initial `0x60` prefix offset. The adjustment loop begins at the second dword. Format table entries `0x09E8DC7C=64` bits and `0x09E8D130=2` channels, together with the writer at `0x02C1A825..0x02C1A848`, establish two raw IEEE binary32 components and an 8-byte stride. The builder packs count and stride into `0x1C20`. Its slot-0 control gives the prefix word `0x00003042` at offset zero, with `0x00000200` at offset `0x5C` and other prefix bytes zero. The prefix is retail draw-fetch encoding. Its live logical data start is `0x60`.

| Record | Writer call ELF | Pair | Little-endian populated bytes |
|---:|---|---|---|
| 0 | `0x025223F1` | `(1,1)` | `00 00 80 3f 00 00 80 3f` |
| 1 | `0x0252241C` | `(1,0)` | `00 00 80 3f 00 00 00 00` |
| 2 | `0x02522444` | `(0,1)` | `00 00 00 00 00 00 80 3f` |
| 3 | `0x02522470` | `(0,0)` | `00 00 00 00 00 00 00 00` |
| 4 | `0x02522498` | `(0,2)` | `00 00 00 00 00 00 00 40` |
| 5 | `0x025224C7` | `(2,0)` | `00 00 00 40 00 00 00 00` |
| 6 | `0x025224EF` | `(-1,-1)` | `00 00 80 bf 00 00 80 bf` |

The memory-form VEX scalar load before the second call clears the upper lane. The CPU probe verifies the resulting zero Y independently of the earlier broadcast. The final stack scratch allocation rounds up to `0xA0` bytes. The initialized source and actual backing copy span are `0x98` bytes, including `0x60` prefix and 56 record bytes. The native buffer carries the record span from offset zero because format, stride, count and recipe travel in its typed logical view.

## Ownership and use

At `0x02522500`, EDI=7, RSI addresses the layout and RDX points to the fully populated source. The constructor allocates a `0x48`-byte CPU owner at `0x02C201E8`, then calls `0x02C1F370` with ESI=38 dwords, EDX=4, ECX=1, R9D=9 and a 152-byte CPU input span. This usage selects CPU initialization followed by a GPU-readable buffer view. The observed flag combination selects the backing allocator virtual at `0x02C1F5CB`, the real copy at `0x02C1F604`, and the ordinary read-view descriptor path ending at `0x02C1F761`. The shared helper also contains alternate calls to `0x01BCB3A0` and `0x01375740`; the proven argument combination does not select either. The constructor copies the layout into owned CPU storage at `0x02C202EF`. Backing failure follows the real cleanup branch from `0x02C20288`. The result pointer is published at `0x0252250C`. None of the writer operations submits a draw.

The verified direct non-teardown readers are both in ELF `0x0197B3A0`:

- `0x0197B3C9` loads the recipe and updates context `+0x121D0` on change.
- `0x0197B406` loads the aggregate. It obtains the first-dword offset from the owned layout, pairs it with stride 8, installs the object and binding in context `+0x122B0/+0x123C8`, and sets one active stream. The context owner update and dirty flags are conditional on change.
- `0x0197B4CE → 0x0006E830` eventually records an auto-index draw through `0x0006E9BB`. Its context sync at `0x0012A336..0x0012A37F` consumes the owner and offset/stride tuple to publish a fetch descriptor for backing base plus the prefix offset. The exact pass controls the draw's vertex IDs, state, target and shader. Keep its title producer guarded until that tuple and topology are established.

The direct callers of `0x0197B3A0` observed statically are `0x0197B164` and `0x062B1B55`. The source is written synchronously by the producer. There are no direct GPU write sites on the proved reader route. The two teardown regions at `0x06F670D9` and `0x06F68060` release the legacy owner via `0x002F20C0` before clearing the slot. The native owner is retained for every recording and actual submitted reader. Retire only after command cancellation or completion, and drop before destroying its renderer device. Do not equate any original timer record or one-shot flag with completion. The call's normal first-frame timing remains unobserved.

## Integration API and guards

- Register `startup_im_resources` in the integrating crate. On a verified cold path call `unsafe ImStartupResources::create(&Instance, PhysicalDevice, &Device)` with the actual renderer Vulkan device. It returns an `Arc<ImStartupResources>` after allocation, bind, host write and any noncoherent flush. It records no commands. Publication belongs after successful creation and recipe interning. The warm path reuses its retained owner.
- `position_stream()` returns the borrowed logical binding `{buffer, offset:0, size:56, count:7, stride:8, format:R32G32_SFLOAT, recipe}`. Storage is suitable for vertex fetch or shader-visible readonly pulling. The caller must select one from the translated pass and provide its synchronization. No VkBufferView, descriptor set or pipeline is needed for startup resource construction.
- `IM_POSITION_RECIPE` and `IM_PRECEDING_RECIPES` expose content-comparable keys for the verified zero-option cache sequence. Use equality when interning. Keep the corresponding guest pointer publications and downstream guards in the integration until the native context bind and teardown paths are ready.

The stock PE and original ELF agree at all 26 anchors in the [byte check](../../target/ps5-im-guard-bytes.txt). Addresses below are ELF and the pinned PE RVA is ELF (+0x10000).

| ELF VA | Verified bytes | Purpose |
|---|---|---|
| `0x025221BC` | `48 83 3d 04 1b e6 0b 00` | Warm-owner check |
| `0x025221DD` | `e8 ae 93 00 00` | Cold position recipe interning |
| `0x02522500` | `e8 7b dc 6f 00 48 8b 0d 9c 7a ec 07` | Constructor boundary |
| `0x0252250C` | `48 89 05 b5 17 e6 0b` | Guest pointer publication |
| `0x02C20281` | `e8 ea f0 ff ff 84 c0 0f 84 46 02 00 00` | Backing result and failure |
| `0x0197B3A0` | `55 48 89 e5 41 57 41 56 53 50` | Guard before legacy reader enters context |
| `0x0012A336` | `49 8b bc d1 b0 22 01 00` | Context consumption in descriptor recording |
| `0x06F670D9` | `48 8b 3d e8 cb 41 07` | First teardown load |
| `0x06F68060` | `48 8b 3d 61 bc 41 07` | Second teardown load |

## Repeat the isolated checks

The retail CPU probe copies the relevant original code and constants to a private Windows mapping. It observes the arguments to the interner and constructor without entering their allocated console resource paths. It executes the unmodified layout and record writers, verifies all 56 bytes, and then discards the mapping. The GPU test separately uses the same native allocation path, adds transfer-source usage for the test only, submits a copy, waits for its real fence and validates all records on an RTX 5080.

```powershell
clang -O2 -Wall -Wextra -Werror target/ps5-im-retail-payload-probe.c -o target/ps5-im-retail-payload-probe.exe
& target/ps5-im-retail-payload-probe.exe
py -3.12 target/ps5-verify-im-resources.py
$deps = 'target/arena-host/release/deps'
clippy-driver --edition 2024 --test -D warnings crates/skylinevice-arena-host/src/post/startup_im_resources.rs -L "dependency=$deps" --extern "ash=$deps/libash-1a73d902eb6b27d5.rlib" --extern "anyhow=$deps/libanyhow-f75d33db06c286de.rlib" -o target/ps5-im-resources-test.exe
& target/ps5-im-resources-test.exe --nocapture
```
