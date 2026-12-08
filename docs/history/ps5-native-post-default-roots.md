# Native post-default renderer roots

The default tail returned normally and the native early `im` path resolved its two passes and seven semantics. The next live cut was ELF `0x065474D1`, before its original call to `0x03950510`. The process reached RVA `0x065574D1` at VA `0x069474D1`. All three legacy root slots, all four legacy callback slots, and weak slot `0x0A3E9D68` were zero. The full 320-byte CPU source at `0x0C036834` was zero. The snapshot also captured the initial value 1 at `0x0AB1FA00`, before the owner can revise it. The constructor and consumers below were traced statically. [Normal replay](../../target/ps5-native-default-tail-coordinator.log) · [Root input snapshot](../../target/ps5-default-tail-roots-coordinator.log)

## Original producer

The prefix at `0x03950510` has CPU table work and four callback publications. These publications can enable renderer consumers before the original root construction completes. The six CPU table clears and the later per-context and reflected-count work are covered by the worker rejoin trace. [CPU and callback continuation](ps5-post-defaults-worker-rejoin.md)

| Root slot | Cold check | Factory call | Elements × byte stride | Logical bytes per child | Cold data |
|---|---|---|---|---|---|
| `0x0C036980` | `0x039505EC` | `0x03950629` | 1 × `0x800` | `0x800` | Unspecified |
| `0x0C036988` | `0x0395062E` | `0x0395068C` | 1 × `0x140` | `0x140` | Exactly `0x140` zero bytes |
| `0x0C036990` | `0x03950691` | `0x039506CE` | 3 × `0xB4` | `0x21C` | Unspecified |

The checks are independent. If a root already exists, retail skips its constructor. The cold branch allocates a 0x40-byte shell, clears and publishes it, then calls `0x0394FF90`. Each call has ESI=0, EDX=count, ECX=stride, and R9D=0. Only the second supplies R8. Its record at `0x03950645..65D` contains the source qword, byte length `0x140` and zero at offsets `+0x10..+0x24`. `0x039505E7` clears the source again in the original prefix. Through the second call the pointer still names that source. `0x014C9C54..75` copies the exact requested length into each newly allocated backing. The null initializer on the first and third bypasses the memcpy. Shell clearing affects the CPU shell only.

`0x0394FF90` adds option bit 8 and forwards selector `0x2D` to `0x02F3FB60`. The nonnegative option path supplies the `0x05326140` factory to `0x08541E80`. With ESI=0, the calculation at `0x08541E91..AC` selects two independently allocated children. Calls at `0x08541EAD` and `0x08541ECC` receive the same initializer. Child qword `+0x10` stays zero. `0x05326157/6C` forwards stride and count to `0x014C9990`, which stores count at child `+8`, stride in the low 12 bits at `+0xC`, and multiplies them at `0x014C9BE7`. The selected path uses the 0x80-byte alignment branch and allocation sizes `0x800/0x180/0x280` through the allocator selected at `0x014C9C36` (slot `0x0E7911C0`). Those are retail allocation sizes. The backing ranges presented to the engine are `0x800/0x140/0x21C`.

At `0x014C9B44` the child retains the CPU payload pointer at `+0x18`. Its `+0x28` retains the view created through `0x014CA270`. This is a byte-addressed backing and a console shader-buffer descriptor. The cold producer establishes byte ranges and the initial data. Vulkan descriptor type and shader packing still depend on the translated consumer. At backing or descriptor failure the retail chain has allocator retry/failure and diagnostic paths. `0x08541EDB..1F8E` unwinds any initialized children when factory creation fails, and `0x0394FFB5..FFE3` checks the resulting status and TLS diagnostic condition. A failed Vulkan allocation, bind, map or flush therefore returns an error before publishing the native owner.

## CPU updates, binding and retirement

The early verified static binding sites are the three loads in the callback at `0x06549C04`, `0x06549D86` and `0x06549F23`. With the zero flags supplied by these constructors, the serial at `0x0E7C53BC`, or through the pointer at `0x0E7C53C8` when TLS byte `[-0xF0] & 6` is set, selects child `serial % 2`. A separate `0x01208295/84AE/8619` reader family also accesses the three roots. These xrefs establish bind paths. The current live guard precedes them.

| Root | Semantic and callback bind | Verified CPU input path after startup |
|---|---|---|
| First | `0x06549C67..9B` uses class-0 hash `6E8725E4`, via `0x0C036A94` (mounted ID `0248`). | `0x0131FD92..FDEC` maps the selected child through `0x0133E600` and publishes its writable address at `0x0C036978`. This is a mapping boundary and supplies no constructor bytes. |
| Second | `0x06549F15` requires a nonzero ID. `0x0654A007..3B` uses `0x0C036B28`, filled by the class-0 `291C28EC` lookup at `0x0654E1CB/1D9/1E5`. | `0x01333C28/64` maps the selected child and copies `0x140` bytes from `0x0C036834`. `0x01333ADC/E8` can refresh that CPU source from a live object at `+0x1D8`. |
| Third | `0x06549DE7..E2A` uses `0x0C042D1E`. On a zero cached ID, `0x06549F5E..FBF` looks up class-0 hash `9280A9BF` and the selected lookup result is cached at `0x0654A2BC`. | `0x01334099` maps the selected child before contiguous float and vector stores at `0x01334167..0x0133451C` cover all `0x21C` bytes, including the last eight bytes at offset `0x214`. |

The mapped path `0x0133E655..6C1` uses the same serial selection, computes size from child count and stride, and returns the actual child CPU pointer for this backing type. At each bind, a nonzero semantic identifies the context slot at `+0x40 + 8*(id >> 2)`. A changed view updates that slot and marks the corresponding low-two-bit semantic class dirty. The semantic hashes above were confirmed in the mounted catalog. The stock callbacks also perform other state and lifetime effects. Keep their entry and the weak alternatives guarded until the native consumer preserves those effects. A zero optional ID cannot be substituted with a fake descriptor.

Retail teardown at `0x06F67EBF/7F24/7F89` releases each present child, finalizes and frees the shell, then clears its global. The stock writer family checks the selected child tracking word `+0x12` against a live bound and can call `0x0023F890` on the context. Give the native writer exclusive access and wait for every GPU use of that slot to retire before reusing it. The parity calculation by itself provides no ordering or ownership. Preserve the active root generation until both canceled recordings and completed submissions release it.

## Native cut

`PostDefaultRoots::create(&Instance, PhysicalDevice, &Device)` constructs all six independent backings and returns an `Arc<PostDefaultRoots>`. It uses the renderer's device, host-visible memory for the verified CPU writes, coherent memory when available, and flushes whole mapped allocations when required. Vulkan memory requirements supply the allocation size and alignment. The binding range excludes padding. The buffer supports both uniform and storage usage for the eventual descriptor lowering, with both range limits checked. Construction creates no views, descriptors, command buffers or submissions.

For the known cold branch, check the exact outer guard, the active renderer generation and early `im` owner, zero legacy roots and callbacks, and zero initializer source before admitting this cut. Publish the completed Arc to the renderer under the native owner's synchronization. Keep legacy slots and callbacks cold. A noncold branch requires a separately verified existing owner policy. `binding(root, engine_serial)` returns a typed range and selected slot once its backing is initialized. Initially only the second root can bind. `write_full` rejects a length mismatch, writes exactly one selected backing, and requires the caller to prove retirement and order the host update before the GPU read. The first and third still need their translated CPU producers before any shader binding. The renderer must retain the Arc through submission completion and keep the Vulkan device alive through the final drop.

The independent CPU tail from `0x039506D3` includes the call at `0x03950952` and the rich class-3 lookup of `0x0AFC9DFB` at `0x03950961`. Preserve the real context transforms, corresponding dirty state and verified optional branches. The lookup publishes `u16(record+0xC) >> 4` on a hit and preserves the existing count on a miss. Root construction alone does not establish that result. Once those CPU effects have completed, `0x065474D6` is the original caller cookie and return rejoin. [Order, optional calls and safe follow-on stops](ps5-post-defaults-worker-rejoin.md)

## Byte guards and isolated test

ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Live `target/ps5-boot-native-default-tail/retail.exe` SHA-256 `33bcc341ae42fd8b03ba109bbb2e193e735dcf4cadc6e18accd74b5eb84f8882`. ELF file offsets use VA plus `0x4000` for these spans. PE checks use RVA equal to ELF VA plus `0x10000`, resolved through the section table.

| ELF VA | Retail bytes | Live PE |
|---|---|---|
| `065474D1` | `e8 3a 90 40 fd` | `0f 0b 90 90 90` |
| `03950510` | `55 48 89 e5 41 57 41 56` | Match |
| `039505E7` | `e8 44 72 61 05` | Match |
| `039505EC` | `48 83 3d 8c 63 6e 08 00` | Match |
| `0395061A / 629` | `48 89 05 5f 63 6e 08` / `e8 62 f9 ff ff` | Match |
| `03950645 / 648` | `49 89 1e` / `49 c7 46 08 40 01 00 00` | Match |
| `03950680 / 68C` | `48 89 05 01 63 6e 08` / `e8 ff f8 ff ff` | Match |
| `039506BF / 6CE` | `48 89 05 ca 62 6e 08` / `e8 bd f8 ff ff` | Match |
| `039506D3` | `c5 fa 10 05 35 63 6e 08` | Match |
| `0394FFAC` | `e8 af fb 5e ff` | Match |
| `08541EAD / ECC` | `ff d1` / `41 ff d6` | Match |
| `014C9C42 / C70` | `ff 10` / `e8 cb db a9 07` | Match |
| `06549C04` | `4c 8b 35 75 cd ae 05` | Match |
| `06549D86` | `4c 8b 35 03 cc ae 05` | Match |
| `06549F23` | `4c 8b 35 5e ca ae 05` | Match |
| `01333C64` | `e8 d7 3b c3 07` | Match |
| `01334099 / 3451C` | `e8 62 a5 00 00` / `c5 f8 13 88 14 02 00 00` | Match |
| `0654E1D9 / 1E5` | `e8 02 cc 44 fc` / `66 89 05 3c 89 ae 05` | Match |
| `03950952 / 961` | `e8 f9 44 00 00` / `e8 aa 01 00 00` | Match |
| `065474D6` | `48 8b 05 cb 2a ea 03` | Match |

A standalone Vulkan harness on NVIDIA GeForce RTX 5080 used queue copies, a host visibility barrier and a fence to compare both 320-byte zero backings and patterned full writes to the other two ranges. It verified that the two second-root handles differ, serial parity selects the correct slot, the first and third start unavailable, a short write fails, and writing one slot leaves its peer unavailable. The harness and strict Clippy passed. This exercises the native Vulkan memory contract. The title replay above reaches the cold entry guard.
