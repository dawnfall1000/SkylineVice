# PS5 retail startup state defaults

The first depth-only pinned Windows boot reached the retail renderer through normal title entry, published eight native depth-only presets on its existing worker, and stopped at the first stencil-enabled recipe, ELF VA `0x08543DD8` (PE RVA `0x08553DD8`). The remaining state families, CPU-default bridge, original C++ suffix, AMPR owner, six configuration lookups, and camera owner were cold. The renderer submitted no title GPU work in this interval. See the captures at `target/ps5-depth-only-defaults.log` and `target/ps5-depth-only-defaults-coordinator.log`.


## Current cut at the camera call

Normal pinned retail reaches the camera predecessor at ELF VA `0x0854448F` (PE RVA `0x0855448F`). Rust publishes stencil, raster, color-mask and alpha-only defaults, then the default sampler and twelve blend presets on the same renderer worker as the original eight depth-only presets. Typed CPU defaults and the stock title suffix run before the real process streaming owner returns EAX=0. The worker then interns six unique native configuration keys and encounters the resident UD2 before invoking the camera owner. This sequence constructs logical render state. Shader realization, sampler creation, the camera constructor and GPU submission remain downstream.

### Logical defaults

- **Stencil.** `0x08543E03` enables depth test/write with LESS and compares stencil NOT_EQUAL, with front read/write masks FF/FF. `0x08543E25` changes the depth compare to GREATER_OR_EQUAL and masks to FF/00. `0x08543E64` tests and writes depth with ALWAYS and uses stencil ALWAYS with FF/FF. `0x08543E8D` disables depth and retains stencil ALWAYS, FF/FF. Both faces inherit the front compare/masks. Fail and depth-fail keep; pass replaces with the live context reference. The zero write mask leaves stencil untouched on the second preset. The clear producers obtain the dynamic reference separately from the pending record. [Stencil recipes and readers](ps5-startup-stencil-defaults.md)
- **Raster.** The five calls produce FILL/BACK, FILL/NONE, FILL/NONE with depth clamp, LINE/NONE and LINE/BACK. The packet builder at `0x02F35A50..0x02F35B91` puts culling in bits 0–1, winding in bit 2 and polygon mode in both fields at bits 5–10. All five are counterclockwise in the native coordinate convention, have zero depth bias, use first provoking vertex and zero-to-one clip depth. Byte +0xC drives depth clamp, so the third preset needs that Vulkan feature when materialized. A later pass must supply compatible line width and polygon support for either line preset.
- **Color.** The input payload carries the individual RGBA/zero channel requests recovered in the table above. The interner additionally tests key byte +1 at `0x0135D75D/7A1`, which is zero for all startup keys in this interval. At `0x0135D7AA` it therefore selects record zero for every hardware slot. The channel nibble from `0x0135D7DA` is reused across the packed mask stored at object +0x5C by `0x0135D92E`. Native entries retain both the eight logical input requests and the shared-slot write mask to avoid conflating the requested slots with the packed hardware mask or the shader's output coverage. In particular, mask 1 requests slot 0, and the packed write mask is RGBA on each slot to which there is a matching export. A real clear must account for both live attachments and shader export coverage. The alpha-only prewarm has shared A writes and blending disabled.
- **Sampler.** The sole auto default uses normalized coordinates, LINEAR min/mag/mipmap, REPEAT on all axes, no anisotropy, zero bias, NEVER compare field, and encoded LOD range 0..4095/256. Whether compare is enabled follows the later shader operation. The authored tail float 12.0 remains part of engine identity and has no effect on the encoded LOD range. The fixed startup owner publishes a stable logical recipe without constructing the console descriptor or a Vulkan sampler. The original CPU record IDs at `0x01491298` and `0x0374D5EC/6A7` still belong to future consumers. [Sampler producer and readers](ps5-startup-sampler-default.md)
- **Blend.** Each late preset enables blending, requests RGBA writes and uses the same slot-zero equations on each exported slot. The source/destination factor tables at `0x09E8CF1C`, `0x09E8CE4C`, `0x09E8CF54` and alpha-destination dispatch at `0x0135D8F3` recover independent RGB and alpha factors. The operation tables at `0x09E8CE34` and `0x09E8CF88` select ADD, SUBTRACT, REVERSE_SUBTRACT, MIN or MAX. In call order the RGB/alpha pairs are additive, source-alpha over, subtract, min, max, premultiplied over, source-alpha add, source-alpha reverse subtract, RGB replace with alpha add, source-alpha over with destination-alpha accumulation, premultiplied over with destination-alpha accumulation, and source-alpha add with alpha preserved. In the two accumulation presets alpha is `srcAlpha*(1-dstAlpha)+dstAlpha`. The presets retain distinct color and alpha equations, including factors that are inert under MIN and MAX.

### Byte and live validation

| PE span, end exclusive | Result |
|---|---|
| `[0x08553DD8,0x085540A3)` | Stock SHA-256 `16d0e800c51ad33d6d88b62d10e33d8ec6885f058eefa792f508c9fb8e614304`. Calls the fixed-state publication and tests AL before reaching the sampler. |
| `[0x085540A3,0x085542D8)` | Stock SHA-256 `8b1aedc4c65781357fb44c05211f7a50bb6a32ccf3e8d20db8aba544e39ee1c8`. Calls the sampler/blend publication and tests AL before reaching typed CPU defaults. |
| `[0x08554336,0x0855437F)`, `[0x08554A6B,0x08554A90)` | Original CPU suffix, C++ cold path, and AMPR duplicate check byte-identical. At suffix RCX=0. At AMPR, qwords `73F00000, 0F600000, 0C800000, 05000000` and `06400000, 04000000, 00800000, 04000000` are published as intended, with the expected zeros, 0x100000 and both guard bytes at 1. |
| `[0x085543C8,0x085543CE)` | Original `85 c0 74 02 cd 41` preserved. The post-AMPR bridge also checks full EAX before entering its Rust producer to guard a debugger-resumed failure. |
| `[0x085543CE,0x0855448F)` | Stock SHA-256 `e394eb84d6645a17a0cba5dac05453f82bcce1d122c756cf88f4a9d60db4eb38`. Validates the live format against the committed primary and queries the selected Vulkan physical device for optimal attachment support. The device enables depth clamp when supported, and configuration publication refuses its absence. Cache publication is atomic on the renderer worker and maintains stable native slots for exact duplicate keys. |
| `0x0855448F` | Replaces the original camera call `e8 0c a7 ff ff` with resident UD2 and padding. No native handle or substitute ID goes into the console fields. |

The ordered cache keys retain the ordinary Clear shader identity, mask 1's logical and shared components, disabled depth/stencil, the third raster preset, and triangle list. The resolved `0x1C`, `0x1D` and `0x1A` map to RGBA8 UNORM, RGBA8 sRGB and B10G11R11 unsigned float, then repeat with D32_SFLOAT present. The packed float mapping combines the original table's format ID 0x24 and channel routing with pinned AnyPS5's Vulkan format table. sRGB image format remains independent of the presentation colorspace. The records contain the key required to build the actual native pipeline at a later draw producer. [Post-AMPR key construction](ps5-post-ampr-default-lookups.md)

Normal evidence is in `target/ps5-native-clear-cache.log` and `target/ps5-native-clear-cache-coordinator.log`. Both runs publish six ordered distinct keys and trap at the camera call. The intermediate `target/ps5-native-ampr.log` shows the stock suffix and owner creation without entering the cache. The coordinator's duplicate AMPR test returns EAX=1 and takes the original `int 0x41`. The changed-format test changes 0x1C to 0x1D after commitment, obtains AL=0 and traps at PE 0x085543E5 before publication. The separate sRGB diagnostic commits 0x1D before the device stage and reuses duplicate slots in order `[0,0,1,2,2,3]`. These diagnostic runs exercise rejection and deduplication separately from the normal boot.

### Current recheck

Use the PowerShell recipe in the historical recheck below with stage `target/ps5-boot-native-clear-cache-recheck`, verifier `target/ps5-verify-native-clear-cache.py`, and log `target/ps5-native-clear-cache-recheck.log`. Verify the same stock pin. Current patched PE SHA-256 is `89edd32e83677d5c2f1ed2e114303f2fc231353e07631ebe7ee8290040e2df8e`. All 15 release tests, strict Clippy and the PE verifier passed. For the terminal failure recheck use `target/ps5-native-clear-cache-format-changed.cdb` with the same executable.

The next exact producer is the camera call at ELF `0x0854448F`. The pre-call capture records 3840×2160 in both dimension pairs, an existing guest allocator object, empty camera slots, null guest renderer TLS and a real Rust owner. It proves the selected allocator input, while the allocator backend, constructor effects and first rollover still need verification. The atlas uploader stays beyond the text owner and its actual descriptor/source/channel checks. [Camera and text boundaries](ps5-post-ampr-context-producers.md)
## Original interval

The caller instructions in ELF `[0x08543BD1,0x085442D8)` and the stock PE `[0x08553BD1,0x085542D8)` match for all 1,799 bytes. SHA-256 is `53e28fc79f022ab04c06ad25d9161d114387b0b37fc4875125a78365c5b767e6`. The original entry falls through from the last clear-shader publication at `0x08543BCA`. The original predecessor before range allocation sets R13=0 and BL=1 at `0x085439C8/CB`, and the old final shader path loads YMM0 by broadcasting the qword at `0x09C93CE0`. The live native predecessor has RBX=RBP−0x130 and R13=0xFF00000000. Its volatile registers and vectors cannot supply the original locals.

The only decoded direct branch into the body is the internal unsigned-borrow loop at `0x08544041 → 0x08543F6C`. The apparent external byte pattern from `0x085436CD` is part of the decoded dword store at `0x085436CB`. The short-branch candidates are instruction-interior bytes. This check covers relative branches in the executable load segment. Indirect ingress is unproven.

The offline disassembly walk in `target/ps5-audit-state-defaults.py` enumerates complete input keys and all 276 caller-level external stores in `target/ps5-state-defaults-keys.tsv`. Tags in that file associate each captured key with its stores and have no title or native cache identity. Local stack writes construct the 24-byte depth key at RBP−0x248, 16-byte raster key at RBP−0x258, 68-byte color key at RBP−0x130, and 36-byte independent key at RBP−0x230. The walk executes no stock code or allocator and independently asserts every per-slot write mask of all 256 loop iterations.

| Family and ordered calls | External publications |
|---|---|
| Depth-only, `0x08543CA6, 3CCF, 3CF8, 3D1F, 3D48, 3D64, 3D90, 3DBB`, all to `0x02F34470` | u16 `0x08543CBB → 0x0E6B6664`, `3CE4 → 0x0E392A4C`, `3D0B → 0x0E7691C4`, `3D34 → 0x0E392A52`, `3D79 → 0x0E392A50`, `3DA7 → 0x0E7BB7C0`, `3DD0 → 0x0E392A4E`. The return at `3D48` is discarded. |
| Stencil-enabled depth, `0x08543E03, 3E25, 3E64, 3E8D`, to the same interner | u16 `0x08543E51 → 0x0E7691C0`, `3E77 → 0x0E7693E0`, `3EA0 → 0x0E392A54`. The return at `3E03` is discarded. |
| Raster, `0x08543EB7, 3EE0, 3F07, 3F34, 3F52`, to `0x02F35760` | u8 `0x08543ECC → 0x0E7691C2`, `3EF3 → 0x0E7691C6`, `3F21 → 0x0E7693E2`. The last two returns are discarded. |
| Color-mask loop, 256 calls from `0x08544028 → 0x0135D4B0` | u16 `0x08544038 → 0x0E7691E0+2*mask`, masks 255 through 0. u16 `0x08544080 → 0x0E392A56` receives mask-0 ID and `0x08544087 → 0x0E7693F0` receives mask-255 ID. A set mask bit means all RGBA channels writable in that attachment slot. A clear bit means zero. |
| Color alpha-only prewarm `0x08544096` | Return discarded, with all eight channel masks at 8. |
| Independent 36-byte key `0x085440CC → 0x0394CFE0` | u32 `0x085440E6 → 0x0E392A58`. The key is `000101010000000001011500000000000000000000000000000000000000000000004041`. |
| Twelve late blend recipes, `0x08544104, 4138, 416E, 4193, 41B8, 41E7, 4216, 423B, 425F, 4283, 42A7, 42CB` | u16 `0x0854411C → 0x0E769E06`, `4152 → 0x0E7691C8`, `41D0 → 0x0E392A5C`, `41FF → 0x0E392A5E`. The other eight returns are discarded. |

## Serialization and consumers

There are 287 interner invocations including the loop. Each runs between `0x1050/0x1000` on the same recursive title lock at `0x0E392A20`, with ID writes outside the lock. Acquire checks thread identity using TLS or `scePthreadSelf` and an atomic owner/count update. Release decrements recursion and can wake waiters at `0x00C0CED0`. Depth/raster/color interner hits increment cache refcounts at `0x02F345E2`, `0x02F35883`, and `0x0135D5B6`. A discarded return can still grow or retain a cache entry.

Depth/raster/color misses can allocate through title allocators at `0x02F34732 / 0x02F35A13 / 0x0135D721`. The depth and raster failure paths can diagnose under `0x0E0EDBF0` and hit `int 0x41` at `0x02F349A6 / 0x02F35C65`. The null paths are not safe misses. The color null branch at `0x0135D940` flows back to object initialization if resumed. The separate key interner can grow its table at `0x0394D37E`, writes a copied internal record at `0x0394D32C/338`, and has a trap at `0x0394D3B5`. The full semantics of that record and its pass consumers remain open.

Verified downstream reads include the depth preset selector at `0x0198A16A..0x0198A1A9` and `0x022EDD43..0x022EDD7E`; the no-depth producer at `0x0198A0B6`; the indexed color table reader at `0x022EDFC5`; the preset/configuration and raster reads at `0x0252D245` and `0x0252D371..0x0252D37D`; and the post-AMPR key construction at `0x085443CE..0x085443FD`. The separate u32 is read at `0x01491298` and copied to a record at `0x014912A5` when both tested flags are set. Blend and raster references also occur in ordinary setup paths outside the startup function. The conservative RIP candidate inventory is in `target/ps5-state-defaults-rip.txt`. A candidate is only an address to decode; a direct RIP sweep also cannot enumerate indirect consumers once a table base has been passed onward.

The store at `0x08543DD0` publishes depth prefix `01 01 08 00` to `0x0E392A4E` (test/write enabled, always compare, stencil off). The read-only LESS prefix `01 00 02 00` is an earlier prewarm whose ID is discarded at `0x08543D48`. Use the caller bytes and keys here for this global when comparing the depth list in the clear-family report.

## Historical depth-only cut

The eight verified depth-only presets preserve the stock order, boolean test/write choices and Vulkan comparison operations. The comparator bits are formed at `0x02F3476D..0x02F3478F`; encoding 2, 4, 7 and 8 produces register compare values 1, 3, 6 and 7. Pinned AnyPS5's decoder independently maps bits 4..6 to the corresponding Vulkan compare enum and identifies depth test, write, and bounds bits. The prefix clears bounds and leaves stencil disabled. The native representation stores a fixed array on the same thread-local startup owner after its clear recipes and rejects missing prerequisites or duplicate publication. The operation has no heap allocation or inter-thread access, and leaves original cache allocation, refs, and u16 IDs untouched. Any later translated consumer must resolve the typed presets from the renderer owner rather than treating this array's indices as guest IDs.

The altered PE prefix spans `[0x08553BD1,0x08553DD8)`. Its stock digest is `c399c5f1f1ddc0a0928e09278d48793e1c0bc4a3729d58bb5625cb5d90c8d7d1`. Its new SysV call returns AL at `0x08553BD7` with the title stack frame and nonvolatile registers intact. Missing prerequisites take `int 0x41` at `0x08553BDB` followed by UD2. Success jumps to UD2 at `0x08553DD8` before the first stencil key changes. The stock original at that guard is `41 88 47 02`. The remainder `[0x08553DDC,0x085542D8)` is byte-identical. No legacy stack scratch constructed in the replaced span is assumed live across the UD2. Advancing to the next producer requires explicitly reconstructing or eliminating those scratch dependencies.

At this historical cut the next predecessor was the stencil key mutation at `0x08543DD8`, ahead of the first stencil interner call at `0x08543E03`. Fully establish stencil front/back tests, ops, refs/read/write masks and broader context consumers, then raster, color/blend and the independent 36-byte key. Keep all unported readers behind the current stop. The verified typed CPU and AMPR bridges stay dormant until those required semantics can run. After genuine AMPR success, the six full-key cache lookups require stable, owner-scoped logical entries and compatible resolved render formats before the camera call at `0x0854448F`. The font atlas owner has a separate Vulkan uploader available, with title descriptor/source/channel validation required before integration. See [CPU defaults and TLS](ps5-renderer-tls-owner.md), [post-AMPR cache](ps5-post-ampr-default-lookups.md), and [camera and text owners](ps5-post-ampr-context-producers.md).

## Historical depth-only recheck

The AnyPS5 pin is `184c5100c16702818cf09639a47ff1b17024943a`. Stock PE SHA-256 is `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. The verified patched PE SHA-256 is `827967a6d3c9240e97b6c5e88b6e37b75401964ab90ae2e90d1ba3179d9d5ae0`. Release tests passed 14/14, including refusal before recipe publication and duplicate refusal. Strict Clippy passed. The two independent CDB runs confirmed the AL=1 edge, real worker ownership, zero console IDs in the dumped slots, existing mode byte 1, null guest TLS context and the actual illegal instruction at the stencil boundary.

```powershell
git -C external/AnyPS5 rev-parse HEAD
cargo test --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
cargo clippy --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host --all-targets -- -D warnings
cargo build --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
$stage = Join-Path (Get-Location) 'target/ps5-boot-depth-only-recheck'
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null
}
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 target/ps5-verify-depth-only-defaults.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 tools/title-startup/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe (Join-Path $stage 'ps5-boundary-guards.cdb')
$script = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
& $cdb -cf $script .\retail.exe *> ../ps5-depth-only-defaults-recheck.log
Pop-Location
```

