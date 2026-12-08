# Row 179 nested display bank

ELF addresses here refer to PS5 retail `eboot.elf` (SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`). All factory-to-store and destructor-to-clear windows listed below match the stock bytes in `target/ps5-boot-native-menu-regular-ui-ordered-ranges/retail.exe` at PE RVA `ELF + 0x10000`.

## Stock branch and ownership

`03FCFED0` calls `03864D90` at `03FCFF27` (`E8 64 4E 89 FF`). `EDI` and `ESI` are the original width and height in `R14D` and `R15D`. `RDX` is the renderer configuration pointer copied from the original `RCX` into `RBX`. The call returns to `03FCFF2C`, starting with `44 89 F0`. The outer direct factories resume there.

`03864D90` initializes the cached TLS identity at `fs:-0x10` if needed. If the identity differs from `-1`, `03864DF3` first calls cleanup `03865290` with byte `0E3BDD41`, then calls the nested sequencer `03868C30` at `03864E2E`. The sequencer receives width and height in `EDI` and `ESI`. Its four register roots are `0BF0E2D0`, `0BF0E1D0`, `0BF03728` and `0BF0D488` in `RDX`, `RCX`, `R8` and `R9`. The caller supplies `0BF0D930`, `0C57D720`, `0`, and the mode byte in its four stack arguments. The identity `-1` branch obtains its own dimensions through `0386D1F0` and `0386D140`, supplies temporary stack banks and flags `(1,0)` at `038651DA`, and destroys their resources as it unwinds. Keep both branches and their cleanups at the original call sites.

The sequencer invokes `062B7200` at `03868CF9` only when `029934D0` returns at most one. The receiver byte at `+0x28E` chooses its first allocation site, `062B7290` for zero and `062B7488` otherwise. `03868DC0` then sets up renderer dimensions and scalars for both capability paths. It passes the result of `TLS identity == -1` to `03868EC0` and `0386B8E0`. The first creates the eight-mip packed target at `03868F2D`, after releasing a prior wrapper when the stock predicate requires it. `0386B8E0` begins with the target of `0386B97B` in its normal factory arm. The next sequencer steps are the full-size producer `03868D10`, the independent multiresolution bank `01BC5CB0`, the conditional alias setup `03868AF0` (both control bytes zero), the one-eighth-size producer `03868F70`, and the tail into `025D6AE0`. The later section records the dimension-family native owners. Keep both low-capability allocator guards. The temporary-bank arm has no native publication for the four receiver-specific roots below. The multiresolution and alias calls are `03868CA8` and `03868CC6`, owned separately.

The tail owns stock storage fields `0C57D770` and `0C57D768` and view `0C57D778`. Its independent native buffer owner is described below.

The separate `064B16EE → 03868AA0` view setup uses roots `0BF0F080` and `0BF0F088`. `0386B1E0` creates those at `0386B28A` and `0386B2F8`. The outer bank calls that producer at `03FD0CF9`.

## Implemented native factories and bridge contract

The new owner uses the renderer's existing Vulkan device and attachment allocator. Each image has one mip, array layer and sample, with color-attachment and sampled usage. The stock `0x28` usage has no storage companion here. Positive zero on all four channels is pass metadata, consumed only when the real pass selects it. No clear, transition, draw, or dispatch is submitted at publication. The formats agree with the existing renderer's interface and attachment mappings. Each registered pass interval uses the actual stock wrapper’s `+8` backing and the shared planner. The planner verifies that the backing is a registered `0x0981` node. The two independent RGBA8 owners have no registered interval.

| Factory ELF | Stock bytes from call through store | First instruction after store | ELF slot | Extent and Vulkan format |
| --- | --- | --- | --- | --- |
| `03868D90` | `E8 FB 18 00 00 48 83 C4 20 48 89 03` | `03868D9C` | `0BF0E1D0` | Full extent. Selector `0` gives `A2B10G10R10_UNORM_PACK32`, selector `1` gives `B10G11R11_UFLOAT_PACK32`. Passes `A3–B9`. |
| `0386900A` | `E8 81 16 00 00 48 83 C4 20 4C 8D 75 A4 66 41 BA 01 00 40 B6 01 48 89 83 48 03 00 00` | `03869026` | `0BF0DC78` | One-eighth extent, `B8G8R8A8_UNORM`. Passes `89–99`. |
| `03869081` | `E8 0A 16 00 00 48 83 C4 20 48 89 83 50 03 00 00` | `03869091` | `0BF0DC80` | One-eighth extent, `R8G8B8A8_UNORM`. |
| `038690BD` | `E8 CE 15 00 00 48 83 C4 20 48 8B 0D DB 0E B8 06 48 89 83 58 03 00 00` | `038690D4` | `0BF0DC88` | One-eighth extent, `R8G8B8A8_UNORM`. |

All target calls are `0386A690`. `EDI` holds the packed interval or zero, `RSI` the original prior wrapper, `RDX` the logical 14-byte descriptor, `RCX` the 16-byte clear, `R8D=1` and `R9D=0`. At the call, the first three stack arguments are `(0x28,0,0)`. `RBX` holds `0BF0E1D0` for the full-size target and `0BF0D930` for all three smaller targets. The original signed division and descriptor stores provide the extent.

1. The installer invokes `skylinevice_check_nested_display_create(image, factory_elf: u32, receiver: RBX, prior: RSI) -> bool` before either interval `CALL`. A false result guards that factory. The original volatile arguments and stack inputs pass into the stock CPU-registration call, with the original return address.
2. The interval post-call cuts replay the original instructions through the wrapper store and pass that wrapper to `skylinevice_publish_nested_display_attachment(image, factory_elf: u32, receiver: RBX, wrapper, description, clear) -> bool`. The original descriptors and clears are still available in the caller's frame. The bridge verifies zero physical address and the bidirectional planner interval. A genuine null store allocates nothing. A stock nonnull result with an unsupported shape, selector, or native allocation failure guards before any consumer. The stock post-store register state is restored on true.
3. Before the two standalone RGBA8 calls, the installer invokes `skylinevice_create_nested_display_standalone(image, factory_elf: u32, receiver: RBX, prior: RSI, description: RDX, clear: RCX) -> bool`. The zero-interval stock branch reaches `01BC7E10 → 01BCC4E0`, which can allocate actual storage and write its address at `01BCC70B`. The Vulkan sidecar replaces that operation at the engine call. A true result rejoins `call+5` with `RAX=0` and executes the original nullable store. Empty extent or native allocation failure creates no sidecar. A false result guards unexpected input, mode, or prior ownership. `0383B296` and `0383B300` index the two slots from the real engine's current and alternate index. The installer guards both loads until those render binds use `acquire_nontransient(image, factory_elf, 0)` with the matching frame lease.
4. Interval releases invoke `skylinevice_retire_nested_display_attachment(image, factory_elf: u32, wrapper: RDI) -> bool` before replaying the stock destructor, slot clear and branch. The standalone releases use the same export after the original RIP-relative slot load and before either null test, so their native ownership retires even with a null stock slot. All consuming frames must retain their `Arc` through the corresponding fence.

| Slot | Cleanup call and five stock bytes | Global-shutdown call and five stock bytes |
| --- | --- | --- |
| `0BF0E1D0` | `038652D2 E8 79 9A 16 00` | `064B3C48 E8 03 B1 51 FD` |
| `0BF0DC78` | `0386527E E8 CD 9A 16 00` | `064B32F7 E8 54 BA 51 FD` |
| `0BF0DC80` | `0386525A E8 F1 9A 16 00` | `064B3313 E8 38 BA 51 FD` |
| `0BF0DC88` | `0386526C E8 DF 9A 16 00` | `064B332F E8 1C BA 51 FD` |

`03865230` tears down the small targets in slot order `DC80`, `DC88`, `DC78`. The recorded global shutdown branch uses `DC78`, `DC80`, `DC88`. Its calls and the full-size destructor each rejoin at `call+5`, where stock clears the slot. The full-size stock resource is read into an output tuple at `018E5117/018E5131` and by further render code at `0384A1D3`, `0384CC11`, `0384CF63` and `03852ACC`. `0383AE0A` reads the small BGRA backing's geometry and additional bind readers occur at `0383AF7C`, `0383B6EB` and `0383B9F6`. Direct slot xrefs for the two RGBA roots reached destruction. Indirect reads and last GPU use need consumer verification before admitting those binds or enabling transient mode for them.

The standalone retire-load cuts are `03865234` and `064B3307` for `03869081`, and `03865240` and `064B3323` for `038690BD`. The importable module is `attach_ps5_nested_display_attachments.py`, which exposes `EXPORTS` and `install_nested_display_attachments(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes)`. The later dimension fragment owns its separate sites. The shared attacher retains the caps guards at PE `062C7290` and `062C7488`. An in-memory test decoded all 18 dimension and 16 attachment cuts against the pinned ELF and trail-geometry PE and verified that the patch spans are disjoint, with the original stock call returns and rejoins. The four-root fragment has no live run of its own.

The first packed-dimensions run stopped in the registered TLS cleanup chain `03864DF3 → 03865290 → 038652C2 → 03865234`. This is the first cold load of standalone slot `0BF0DC80`, the original zero-initialized first RGBA slot. The failure PE loads the slot correctly, then moves the loaded wrapper into `RCX` at PE `0FF2E317`. Rust's third SysV argument is `RDX`. The failure trace shows stale `RDX=0x18C0` and the factory witness `ESI=0x03869081`. All eight attachment retirement cuts were checked in both staged PEs. The corrected cuts use `48 89 FA` to pass the real wrapper in `RDX`, and retain the original slot comparison and native owner mismatch checks. Stock cleanup still examines `DC80`, `DC88`, then `DC78`, and calls the original destructor and clears each nonnull slot. The corrected normal run passed this cleanup, published dimension IDs `26–28`, and reached both `03868F39` and `0386BA5A`. [Original stop](../../target/ps5-menu-regular-ui-packed-dimensions.log#L1365) [Corrected run](../../target/ps5-menu-regular-ui-packed-retire.log#L1365)

## Witnessed dimension setup and native owners

The trail-geometry stage reached `03868F2D` on its normal registered TLS path with a null previous wrapper, interval `94–95`, one sample and layer, eight mips, positive zero clear, and engine format `1A`. The descriptor width and height were `320×180`. `03868DC0` computes dimensions from the engine's scale before publishing them at `0BF0E788/8C`. All three factories consume those published dimensions. The two guards at `062B7290` and `062B7488` were still installed in that stage, so the observed run did not enter the low-capability allocation branch. Its exact quality value above one remains unmeasured. [Trail-geometry stop](../../target/ps5-menu-regular-ui-trail-geometry.log#L1382)

Fresh `03868800` enters `040D4180` via `0386894B` (`E8 30 B8 86 00`, rejoins `03868950`). The allocator at `040D42E4` reserves a CPU backing record. `040D479B` allocates its descriptor index and bookkeeping, `040D4462` writes CPU resource metadata, and `040D44A8..040D4508` installs the original planner node. The GPU address field at backing `+18` starts zero and remains zero on the fresh mode-zero registration path. `040D4638` writes whole-chain view metadata and `03868A1D → 01BC6FD0` creates child references. `01BC70DF` builds the per-mip attachment records and `01BC712A → 01BC84A0` builds writable metadata for the same backing. `01BCADB0` skips hardware-addressed descriptor writing at `01BCAEC0` while the backing address is zero. The same normal run had already passed the `A9–AA` fresh registrations through `040D4180`, including `A8` resources. Retain the stock CPU path and null behavior, and guard nonzero previous wrappers and mode-one creation. [A9–AA interval producer](ps5-native-transient-a9-aa.md)

| Factory ELF | Stock bytes through store | Rejoin | ELF slot and native backing |
| --- | --- | --- | --- |
| `03868F2D` | `E8 CE F8 FF FF 48 89 05 0F 58 6A 08` | `03868F39` | `0BF0E748`. Engine `1A`, AGC `24`, Vulkan `B10G11R11_UFLOAT_PACK32`. One image with eight sampled, writable and attachment mip views plus the whole sampled chain. Interval `94–95`. |
| `0386B97B` | `E8 10 ED FF FF 48 83 C4 20 48 89 05 DD 2D 6A 08` | `0386B98B` | `0BF0E768`. Independent one-mip `B10G11R11_UFLOAT_PACK32` color and sampled root. Usage `28`, options byte `03`, interval `94–A4`. |
| `0386B9E1` | `E8 AA EC FF FF 48 83 C4 20 48 89 05 5F 2D 6A 08` | `0386B9F1` | `0BF0E750`. Engine `2A`, AGC `14`, Vulkan `R32_UINT`. One mip, sampled, storage and attachment usage. Usage `A8`, options byte `13`, interval `94–95`. |
| `0386B9FB` | `E8 00 DD 35 FE C5 F8 10 05 58 52 24 06 48 89 05 49 2D 6A 08` | `0386BA0F` | `0BF0E758`. Stock sampled alias of `0BF0E750`. |
| `0386BA47` | `E8 44 EA 35 FE 48 8B 0D 55 E5 B7 06 48 89 05 06 2D 6A 08` | `0386BA5A` | `0BF0E760`. Stock writable alias of `0BF0E750`. |

`skylinevice_check_nested_dimensions_create(base, factory_elf: u32, prior: RSI) -> bool` runs before each root call. Save the original `RDX` descriptor and `RCX` clear pointers, replay the stock call and store, and run `skylinevice_publish_nested_dimensions_root(base, factory_elf: u32, stored_rax, description, clear) -> bool` before the rejoin. Both one-mip calls enter `0386A690` with `R8D=1`, `R9D=0` and the original stack flags, and `03868F2D` enters `03868800` with `R8D=0`. The latter derives effective usage `A8` from option byte `10`. Replay every RIP-relative operand from the table at its relocated target. Preserve all original live registers, flags and XMM state at the rejoin. On true continue, and on false guard. A null original result remains null. In particular, the `2A` root's later stock `0386BAE5` null trap stays in place. Validate the original backing ID and bidirectional planner interval before publishing. The bridge records zero clear metadata only and leaves the contents undefined up to the actual writer.

Use `skylinevice_publish_nested_dimensions_alias(base, alias_factory_elf: u32, stored_rax) -> bool` after each alias store. The uint root is published to the planner after the second alias store, with the views justified by the nonnull aliases. The stock sampled and writable handles retain separate identities over one Vulkan backing. The typed whole-chain owner is available through `acquire_display_mips(base, wrapper)`, alongside the shared pass-interval lookup. Frame recording must retain the lease through its actual fence and track layouts and hazards for each mip. The modes and first-consumer guards should stay intact until those bindings are translated.

| Root or alias factory | Recreate release | Common retirement through `03865610` |
| --- | --- | --- |
| `03868F2D` | `03868F53 E8 C8 72 CD 04` | `03865673 E8 A8 AB CD 04` |
| `0386B97B` | `0386BA7C E8 CF 32 16 00` | `03865685 E8 C6 96 16 00` |
| `0386B9E1` | `0386BAC8 E8 83 32 16 00` | `038656B3 E8 98 96 16 00` |
| `0386B9FB` | `0386BABB E8 40 E4 35 FE` | `038656A9 E8 52 48 36 FE` |
| `0386BA47` | `0386BA98 E8 C3 24 36 FE` | `03865697 E8 C4 88 36 FE` |

Call `skylinevice_retire_nested_dimensions(base, factory_elf: u32, original_rdi) -> bool` before each release and replay the destructor rejoining at call+5 on true. The native planner lookup is withdrawn at alias release, and the uint resource root is retired after both aliases. In-flight native references continue to retain their owner. `06297700` initializes the zero globals in its early CPU initializer.

The packed chain has verified geometry and view readers at `062AAFA3`, `062AB2A7`, `062AE42E`, `062AEA36` and `062AF5F9`. `062AEA88` and `062AF63E` fetch its backing's embedded view for later binding. The one-mip packed root participates as the second lens-flares target in the format declaration around `038495C1` and enters render state at `062AE926`, `062AEBC8` and later paths. The uint root enters render state at `062AE0D5`, with the sampled alias at `062AE241` and writable alias at `062AEB73`. The correct emitted pass and last actual GPU use remain guarded. The `1A` rendering path uses the same Vulkan format as the existing scene mip chain and has independent storage from that chain and the separate title format `56` guard.

The locked release check passed. All listed windows matched the pinned ELF and trail-geometry PE, allowing for the four expected `UD2` patches at `03868F2D`, `0386B97B`, `062B7290` and `062B7488`. No additional title run was made. An optional CDB capture during the integrator's next normal test can report exceptions to the witnessed capability branch without forcing it. At PE RVA `03878C73`, report `EAX` only if it is at most one. At PE RVA `03878CF9`, which is reached only in that arm, report `RDI`, `ESI`, `EDX`, `byte[RDI+28E]`, `qword[RDI+40]` and `qword[RDI+50]` before continuing to the existing guards. The two data-producing shapes and their complete consumer graph are pending if that path is selected.

## Float4 buffer tail

The normal shell is `0C57D720`, passed by `03868CEB` into `025D6AE0`. Both calls to `025D58D0` request two 16-byte elements and the same `0x88,0,0xff,2` options. `025D5A1F–025D5A5C` selects fallback format 2, and the typed-buffer decoder `014CA531–014CA558` reaches `01342F90` and its case at `01343160`, returning format `0x4D` with component routing `0xFAC`. The two roots each have a 32-byte `R32G32B32A32_SFLOAT` range and an inline full view. The separately owned full view on the first root references that same allocation.

| Producer ELF | Stock input | Original rejoin and publication |
|---|---|---|
| `025D6B24` | `RCX=null`. The factory takes its allocation path without copying or initializing the bytes. | `025D6B29`, then store at `0C57D770`. |
| `025D6B50` | `{0, UINT_MAX, 0}` full-range view recipe over the first root. | `025D6B55`, then store at `0C57D778`. |
| `025D6CAC` | `025D6B6D` tail-calls `025D6B80`. Stock arithmetic using shell `+0x20..+0x38` writes eight floats at `RBP-0x40`. `RCX=RBP-0x68` supplies that address and `0x20` byte count. The factory copies them at `025D5B9F`. | `025D6CB1`, then store at `0C57D768`. |

`0384A816` takes the first root's inline view at `+0x28` and calls `012DE5A0` with semantic `F1C91AE3`. The explicit view is selected at `0384787C`, `03847957` and `03847B32`. One bind resolves `E9AD7A01` and publishes that view in the context. The descriptor notifications at `03847919`, `038479B5`, `03847B8A` and `012DE672` are unresolved native GPU bindings. The direct cross-references of the initialized `0C57D768` root found initial clearing and retirement. An indirect GPU binding and the first writer of the uninitialized work buffer still need to be established.

`attach_ps5_nested_display_buffers.install_nested_display_buffers` installs the three producer calls, the four first-read guards and cleanup. The global shell's cold slots stay nullable and its actual backing and view identities live in the Rust owner. A native backing allocation failure returns null. The first root's null takes the genuine `0135E038` diagnosis when the caller tries the explicit view. A nullable view or second root follows its original null store. Stock temporary shells and a preexisting stock global bank replay their original calls. The owner performs no GPU submission during initialization.

The cleanup loads at `038653A4/BB/D2` release the native explicit view, first root and second root in stock order, including when their guest slots are null. The original slot checks, calls at `038653EB/F2/F9` and clears execute for stock resources. Native frame recording can acquire the exact view from `startup_nested_display_buffers::acquire` and retain it with `retain_for_recording`. If already acquired, the view and backing live through that recording's submission fence even after removal from the bank. The four first-read guards remain active for native resources until their corresponding recording paths consume the real leases.

## Structured display-grid buffers

The packed-retire boot reaches `025D4FA8 → 025D58D0` with the original sequencer return `03868C82`. It requests `0x3C0` four-byte elements before trapping in the inline legacy descriptor allocator at `014CA5DB`. The two four-byte roots use the product of the stock dimensions at `0B3CF664/668` times 64. The five 48-byte roots use the product at `0B3CF658/65C` times 341. The native producer checks both the arithmetic and the arguments reaching the original calls. All seven have `RCX=null` and no initialized bytes. Their flags are `0x88` and their format is `0x2D`, which selects the stride/count path at `014CA34E–014CA42C`. Vulkan represents these as full-range structured storage-buffer bindings.

| Root call | Root slot | Full view call | View slot | First recovered direct view read |
|---|---|---|---|---|
| `025D4FA8` | `0B3CF6B8` | `025D5204` | `0B3CF738` | `062ADA77` |
| `025D4FDE` | `0B3CF6C0` | `025D5228` | `0B3CF740` | `062ABF14` |
| `025D5013` | `0B3CF698` | `025D524C` | `0B3CF718` | `062AC29B` |
| `025D5048` | `0B3CF6A0` | `025D5270` | `0B3CF720` | `062AC703` |
| `025D507D` | `0B3CF6C8` | `025D52B8` | `0B3CF748` | `062ADDEB` |
| `025D50B2` | `0B3CF6D0` | `025D52DC` | `0B3CF750` | `062ADE4F` |
| `025D50E7` | `0B3CF6D8` | `025D5300` | `0B3CF758` | `062ADEB3` |

The explicit views have the original full-range recipe `{0, UINT_MAX, 0}` and acquire independent references to their roots. All factory hooks rejoin at `call+5`, where the original instructions store a nullable result. A failed Vulkan backing allocation returns null and a following null-root view request takes the stock `0135E038` diagnosis. Any preexisting stock root or view leaves that member on the original route. The TLS arm that omits separate views retains its original branch.

`0386561F` calls cleanup at `038656C0`. The native hooks run on each original slot load, retiring the explicit views before their roots and letting the stock nullable tests, destroy calls and clears continue. The first-read cuts lead to descriptor binds through `0023B620`; the last root also reaches a direct context notification at `062AE5FD` via `062AE5BA`. The fragment guards these reads until the pass recorder uses `startup_nested_display_grid_buffers::acquire(image, root_elf, explicit)` and retains the returned lease through its recording fence. The first writer, descriptor access direction and GPU barriers remain to be verified at those passes.

The display-grid boot returned from `025D4FA8` and then stopped in the fixed-size root's explicit view at `025D5150 → 0135DB40 → 0135E150`. The latter traps at `0135E49C` when the stock descriptor pool is exhausted. This group uses format arguments `FF/2A`, flags `0x90`, and null initial data. At `0135E271–0135E293`, the full-view path selects the format-table arm `01343306`, giving AGC format `0x14` and component routing `0x204`. The fixed-size roots retain storage buffers and their explicit views retain full-range Vulkan `R32_UINT` buffer views. Each recorded bind keeps its own lease. The first direct root reads include `062AA78C`; explicit reads begin at `062ABA82` in the same display pass family. Recorder bindings remain guarded.

| Fixed-size root call | Root slot | Full view call | View slot | Elements of 4 bytes |
|---|---|---|---|---|
| `025D4DAC` | `0B3CF680` | `025D5198` | `0B3CF700` | 8 |
| `025D4DE4` | `0B3CF678` | `025D51BC` | `0B3CF6F8` | 8 |
| `025D4E1C` | `0B3CF688` | `025D5174` | `0B3CF708` | 8 |
| `025D4E54` | `0B3CF690` | `025D5150` | `0B3CF710` | 8 |
| `025D4E8C` | `0B3CF6B0` | `025D51E0` | `0B3CF730` | 8 |
| `025D4EC4` | `0B3CF6A8` | `025D5294` | `0B3CF728` | 5 |
| `025D4EFC` | `0B3CF6E0` | `025D536D` | `0B3CF760` | 5 |
| `025D4F34` | `0B3CF6E8` | `025D5324` | `0B3CF768` | 5 |
| `025D4F6C` | `0B3CF6F0` | `025D5348` | `0B3CF770` | 5 |

The original branch order interleaves views from the two groups. Each admitted group reports the actual number of native roots and explicit views retained when it reaches its last explicit-view call, at `025D5300` for `2D` and `025D536D` for `FF/2A`. These counts distinguish a retained lease from a real null outcome in the original guest store.

The normal [display-views boot](../../target/ps5-menu-regular-ui-display-views.log) reports 7/7 structured roots and views and 9/9 fixed-size roots and views, then returns to the original sequencer at `03868C82`. The stock CPU paths manipulate wrapper identity and descriptors. For example, `062AC93F` passes the `0B3CF678` root to `062A9C40`, which selects the program and passes the root to the context at `062A9DAB → 00923CB0`. The explicit view of that root is selected at `062ABA82` through semantic `6B0D6D36` and bound at `062ABA8C → 0023B620`. The root and view references in the supplied fixed-grid trace show no CPU payload initialization. The boot receipts establish resource preparation through the constructor return. They do not establish that the consuming GPU commands or teardown ran.
