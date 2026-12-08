# Default textures to auxiliary attachment device gate

The normal replay at ELF `0x01BC47A5` saw all 13 preceding native sampled textures published and the copied adapter index, boot mode and secondary-enable byte all zero. The guard stopped before the adapter table lookup. There is no live capability value or sample-mode witness in that replay. The static stock constructor explicitly seeds the tested field to `0xF` on its display-adapter entry. Mode 3 follows if the startup selects that entry with the field unchanged. [Normal default-texture replay](../../target/ps5-native-default-textures.log)

## Selected adapter and actual capability producer

1. The renderer copies `0x1DA` bytes to `0x0E7BB970` at `0x085434F1`. Its display-adapter index is dword `+0x170 = 0x0E7BBAE0`, independently of the adjacent display mode/index at `+0x174`. Earlier stock renderer setup checks the same adapter bank and count at `0x08543634..47`. It changes an out-of-range copied adapter index to zero at `0x08543667..84` and validates the display mode separately against `caps+0x14C` at `0x085436C2`. The cold branches within that earlier setup call `0x0417BF80`, including `0x08544949`. A later display-settings path can change the copied adapter index at `0x03F73D53` subject to its own bounds and configuration lock. The auxiliary consumer still needs its live selected identity.
2. At `0x01BC47A5` retail reads the copied adapter index before storing the preceding texture return at `0x01BC47AC → 0x0E3D1CA8`. The current native sampled-default path owns that last texture and suppresses its legacy pointer store. At `0x01BC47B3 → 0x03A41C00`, a nonzero guard byte at `0x0E3BD470` returns immediately. On a zero byte the guard helper at `0x03A41C17` arbitrates initialization. Its elected branch calls `0x03A41D60` at `0x03A41C20` and releases the guard afterward. That initializer sets the table's leading vptr, bank byte zero and both bank counts zero. It calls `0x0417BF80` at `0x03A41D84`, selects bank 1 when AL is nonzero and asserts at `0x03A41DB0` if the resulting bank count is nonpositive.
3. `0x0417BF80` resets the bank-1 count at `0x0E3BD46C`, allocates a `0x520`-byte adapter owner at `0x0417BF95` and clears `0x4C8` bytes starting at object `+8`. **`0x0417BFD2` seeds `u32(object+0x4CC)=0x0000000F`.** The call `0x0417BFEA → 0x0417C020` opens VideoOut temporarily, probes status and optional HDR luminance, builds display settings and closes the handle. VideoOut open failure skips that probe body. Status failure selects fallback display dimensions. A scan of this direct probe path found no write to `object+0x4CC`, and the tested dword is explicitly seeded before VideoOut executes. Treat it as a title capability field used by the threshold below. Its value has no established mapping to an SDL display mode or a Vulkan maximum sample count. [Retail import inventory](../../evidence/ps5-library-sites.tsv)
4. `0x0417C000/05` publishes the entry at `[0x0E3BD448 + 0x18 + 8*old_count]` and increments the bank-1 count. On the observed static allocation-failure branch `0x0417C015` the same publication sequence can count a null pointer. An in-range index and positive count alone are insufficient. At the consumer, with `base=0x0E3BD448` and `bank=u8[0x0E3BD450]`, the lookup tests `u32(base+0x20+4*bank) > index` and loads `p=[base+0x10+8*bank+8*index]` when in range. The effective capability base at `0x01BC4818` is `p+8` for nonnull p and zero otherwise. The compare at `0x01BC481C` reads `caps+0x4C4`, which is `object+0x4CC`. Stock has no valid default for a missing bank, out-of-range index or null entry. The subsequent load dereferences the null capability base. Fail before that load in a guarded native path.

## Pair construction, selection and ownership

`0x01BC481C → 0x01BC483D/40` produces mode `2 | (capability >= 8)` using an unsigned comparison. It stores the same byte at both description offsets `+9`. Mode 2 is 4× and mode 3 is 8× in the base sample tables. Both attachment constructors and both view builders follow the choice on the straight-line path. Boot mode zero and secondary disabled do not skip creation. The later worker's auxiliary once pass is independently mode-gated, and a mode-zero worker skips that pass even if the pair exists. The two attachment formats and matching coverage are required for an admitted pair. [Base coverage and resource layout](ps5-startup-target-resources.md) · [Worker mode gate](ps5-first-primary-output.md)

| ELF cut | Real input or publication |
|---|---|
| `0x01BC4897 → 0x01BC7E10` | Color key `0xAD8DF9F665B4D922`, 1×1×1 RGBA8 UNORM `0x1C`, flags `0x28`, one mip/layer, four binary32 ones. Backing stored at `0x01BC48BC → 0x0E3D1C98`. |
| `0x01BC48D6 → 0x01BC7E10` | Depth key `0x0521E36B36FFACF9`, 1×1×1 D32 `0x14`, flags `0x48`, one mip/layer, zero depth and zero second dword. Backing stored at `0x01BC48F0 → 0x0E3D1CA0`. |
| `0x01BC491D/493A` | Construct or update the color and depth views using the backing plus the prior view pointer. Store views at `0x01BC4933 → 0x0E3D1CD8` and `0x01BC497D → 0x0E3D1CE0`. They cover mip 0/layer 0 of their own attachment. |

Both constructor calls have EDX=1, ECX=2, R8=0, automatic layout `0xFF`, option word 1 and option byte 0. The clear pointer is at caller `[RSP+8]`. The selector at `[RSP]` and reuse/extra locals at `[RSP+0x10/+0x18]` are zero. The stock calls publish and dereference without a local success predicate for the complete pair. Validate the matching native mode and both real allocations/views. Treat backing or view failure as terminal for normal startup before publishing the pair or executing its following consumers. Stage the pair under the same worker renderer and preserve backing across its views and in-flight work.

The existing `AuxiliaryTargets::create` maps the logical attachments to `R8G8B8A8_UNORM` and `D32_SFLOAT`, validates matching `TYPE_4` or `TYPE_8` and queries the exact format/type/tiling/usage tuples on the selected renderer's physical device. These Vulkan queries establish support for carrying out a selected operation. They cannot establish which field the retail title read. Keep two facts in the receipt, the logical mode with its source and the actual Vulkan support result. If using the stock seed prediction as a guarded input, identify it as a prediction and gate unsupported adapter cases. If PC configuration defines a different deliberate sample policy, record that policy as native behavior. A standalone device limit, missing guest adapter state or support of the lower count cannot provide a live retail mode or justify a silent fallback. The pair operation here is attachment construction. Clear execution belongs to the later verified worker branch. [Native attachment constructor](ps5-startup-target-constructor.md)

## Exact guarded continuation

1. The first capture cut is `0x01BC47A5` (PE RVA `0x01BD47A5`), before the sample producer. Record the 13-resource completion, worker/device identity, copied adapter index and distinct boot/secondary flags. With a valid original producer, capture guard and bank at `0x01BC47B3/47B8`, then index/count at `0x01BC47CB` and validated nonnull pointer plus capability dword immediately before `0x01BC481C`. Do not continue the latter with a missing entry. At a native replacement, capture logical mode source and real device support instead. At the two owner calls record the descriptor mode bytes, attachment identities and outcome. Require the exact supported modes 2 or 3 before reusing the original descriptor suffix. If passing the mode through AL into that suffix, comparison `cmp al,3` at the original 7-byte compare window makes the original `setae; or al,2` preserve both modes. Keep the CPU descriptor assembly at `0x01BC47E2` and avoid re-executing the legacy table lookup. Other inputs or a changed stock window should terminate at the guard.
2. On native pair success, first CPU rejoin is **`0x01BC493F`** (PE RVA `0x01BD493F`). A bridge for the two backing calls can bypass the guest view-building window `[0x01BC48DB,0x01BC493F)`. Preserve RBP, RSP, cookie, RBX pointing to the existing clear scratch, R13=0 from `0x01BC4249` and R12B=1 from `0x01BC4815`. The last sampled-default legacy store `0x01BC47AC` and pair legacy stores `0x01BC48BC/48F0/4933/497D` belong to their native owners. The depth-view store at `0x01BC497D` is interleaved into the next resource's CPU preamble. Suppress that store alone while retaining neighboring prep instructions. There is no need to retain either legacy backing or either legacy view in the typed replacement.
3. The first retained writes after the interleaved store are `0x01BC4984` (width/height descriptor word), `0x01BC498E` (two `80 80 FF FF` source texels) and `0x01BC4996/9C` (zeroed payload words). `0x01BC49AD` uses R12B for the descriptor's mip byte. The stack descriptors and payload setup are CPU work for the next sampled default. The first next resource stop is `0x01BC4A6B` (PE RVA `0x01BD4A6B`) before it can create a guest texture. The sampled-texture report owns those resources and the later CPU suffix. Do not jump directly to `0x01BC4984` from the attachment bridge unless the preparatory registers and SIMD state from `0x01BC493F..497C` are already established.

## Binary verification

Verified the original ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` and the stock PE `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4` at AnyPS5 pin `184c5100c16702818cf09639a47ff1b17024943a`. Original text uses ELF file offset VA plus `0x4000`. PE RVA is VA plus `0x10000`, resolved via the PE section table. The staged default-texture diagnostic replaces `0x01BC47A5` with `UD2` and also changes predecessor calls and stores. Recheck the exact staged image before enabling a continuation.

| ELF VA | Matching original and stock PE bytes |
|---|---|
| `0x085434F1` | `e8 4a 43 a2 00` |
| `0x08544949` | `e8 32 76 c3 fb` |
| `0x01BC47A5` | `44 8b 35 34 73 bf 0c 48 89 05 f5 d4 80 0c e8 48 d4 e7 01` |
| `0x03A41C20` | `e8 3b 01 00 00` |
| `0x0417BFD2` | `c7 83 cc 04 00 00 0f 00 00 00` |
| `0x0417BFEA` | `e8 31 00 00 00` |
| `0x0417C000` | `48 89 5c ca 18 89 05 61 14 24 0a` |
| `0x01BC4815` | `41 b4 01 48 0f 44 c8 83 b9 c4 04 00 00 08` |
| `0x01BC4897` | `e8 74 35 00 00` |
| `0x01BC48BC` | `48 89 05 d5 d3 80 0c` |
| `0x01BC48D6` | `e8 35 35 00 00` |
| `0x01BC48F0` | `48 89 05 a9 d3 80 0c` |
| `0x01BC491D` | `e8 9e 28 00 00` |
| `0x01BC4933` | `48 89 05 9e d3 80 0c e8 11 59 00 00` |
| `0x01BC493F` | `4c 8d b5 2e f8 ff ff` |
| `0x01BC497D` | `48 89 05 5c d3 80 0c` |
| `0x01BC4984` | `41 89 0e 48 8d 8d 50 ff ff ff 48 89 16` |
| `0x01BC4A6B` | `e8 a0 33 00 00` |

The stock window `[0x01BC47A5,0x01BC47E2)` hashes to `83da07ff95eaeede4ed3398cc882c6894836d3a224052fcbdea6333ed22954c6`. The staged replay images preserve the CPU ranges `[0x01BC493F,0x01BC497D)` and `[0x01BC4984,0x01BC4A6B)`, whose matching digests are `3787c7012d78c9c7030c1561684fecacba118579e434dcf0bf83407ae92cce09` and `c30b0e4fc7f8725facbf05cb3338c6d00398a723082025b134627afc7d87d449`. The verified original and staged windows provide cut points. A normal continuation selecting the live capability and constructing both native attachments still requires witnessed execution.

## Native continuation replay

The newer staged run mapped copied adapter index zero to the renderer's NVIDIA GeForce RTX 5080. The native policy chooses 8× when both exact Vulkan attachment formats support it, then 4× when both support that count. The observed common counts were 1×, 2×, 4× and 8×, so the bridge supplied mode 3 to the original descriptor preparation. Both 1×1 images and their views were published by the Rust renderer owner. The four original backing and view slots were zero at the CPU rejoin. The title proceeded to the six-face sampled cube constructor at ELF `0x01BC4A6B`, where it stopped before allocation. [Normal replay](../../target/ps5-native-default-aux-coordinator.log)

The diagnostic replay changed the copied adapter index to 1. The native capability bridge rejected the index before allocating either attachment, and the staged failure site executed `int 41h`. The normal run establishes construction. The clear recorder's separate per-sample test establishes the native result when coverage is complete. [Adapter rejection trace](../../target/ps5-default-aux-bad-adapter-coordinator.log) · [Per-sample clear verification](ps5-native-aux-msaa-clear-verification.md)
