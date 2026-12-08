# Native default texture tail and early `im` publication

The normal pinned run now completes the last sampled upload at ELF `0x01BC4D90` after the native 8× auxiliary pair. It reports sampled default 20, a one-layer 1D RGBA8 sRGB image with a 1,024-byte upload and a completed renderer fence. The run stops at PE RVA `0x01BD4D9C` with console texture globals still zero. The tail below is validated from retail code, matched PE bytes and the mounted FXDB. The capture has yet to execute this registration or record a title draw or clear. [Normal run](../../target/ps5-native-default-aux-final.log) · [Texture construction contracts](ps5-startup-default-textures.md)

## Integration boundary

At `0x01BC4D9C`, require the same renderer generation that owns the ready FXDB, resolved semantic registry, cold `im` resources, completed sampled uploads and the auxiliary attachment pair. The native texture owner supplies the seven view inputs by constructing `PublishedDefaultTextures::from_owner`. Verify each requested backing identity, shape, format and transfer completion. The returned generic values may be owning native views or stable handles into a retained owner of that generation. Keep the owner alive through submission completion.

| Backing ELF global | Consumer ELF global | Native view |
|---|---|---|
| `0E3D1CB0` | `0E3D1CD0` | RGBA8 sRGB 1D, width 256 |
| `0E769EE8` | `0E3D1CB8` | RGBA8 UNORM 2D white |
| `0E769EF8` | `0E3D1CBC` | RGBA8 UNORM 2D transparent white |
| `0E769EF0` | `0E3D1CC0` | RGBA8 UNORM 2D opaque black |
| `0E77D1F8` | `0E3D1CC4` | RGBA8 UNORM 2D transparent black |
| `0E3D1C68` | `0E3D1CC8` | RGBA8 UNORM 2D array, six layers |
| `0E5401E0` | `0E3D1CCC` | RGBA8 UNORM 2D, texel `80 80 FF FF` |

Retail first borrows the 1D sampled view, then stores six 32-byte console descriptor heap indices. The native structure preserves the order and resolves each logical destination through `view(consumer_global)`. Carry those bindings in native descriptor state. Reuse requires the same stable identity, including where a later consumer uses an index. The stock pointer and heap-index readers and console teardown remain guarded.

Prepare with `DefaultTail::prepare(&readiness, &semantics, textures)`. The caller retains both owners from the same mounted stream. The module checks the observed final member path, the semantic owner's `im` ordinal, the four exact technique/pass and stage relationships, three required declarations and the optional nested row shape. Missing views and mismatched or unsupported inputs fail before returning an owner. There is no condition on the later frame mode byte in this tail. Keep mode-dependent render admission at the frame producer.

Replay the six `registrations()` in order through the renderer's native state caches and retain the result. Vertex recipe identity compares exact words, count and the two zero options with earlier `im` entries. The retained color operation uses the renderer's color cache and publishes no returned ID. Verify all inputs and commit publications as one renderer operation. Failure must keep consumers closed. The isolated module supplies the typed inputs. It does not write guest globals or invoke an allocator, Vulkan, or the stock owner. [Implementation](../../crates/skylinevice-arena-host/src/effects/startup_default_tail.rs)

After replacing `0x01BC4D9C..0x01BC4E5F`, the first stock instruction eligible for rejoin is the canary check at `0x01BC4E60` with the original frame and callee-saved registers preserved. Its return at `0x01BC4E81` reaches `0x065473DC`. Admit the early `im` publication at `0x065473E5` only after the return and through the same retained native owner. Rejoin into a new guard at `0x065474D1`. Its independent `0x03950510` initializer seeds callbacks and CPU storage, can allocate three owned records, updates TLS context through `0x03954E50`, and performs a class-3 rich lookup at `0x03950961`. Establish those prerequisites before running it. It is outside this module's cut.

## Mipmap owner and its consumers

At `0x01BC4E56 → 0x01BC3BD0` retail fetches mode-zero `im` and stores it at `0x0E3D1CE8`. A null result skips the remainder. The following caller lookup at `0x065473E5` dereferences `im`, so the native mounted path requires a valid owner. Retail writes `FF` for a missing technique. The bounded final-member validator requires the confirmed technique identities, then links the existing stage IDs and exact pass spans without introducing a second effect object.

| Technique | Retail hash | Technique / pass | Pass row, member offset | VS / PS global ordinals |
|---|---|---|---|---|
| `mipMap` | `733A6EF3` | 57 / 57 | `17CF2F..17CF47` | 24 / 49 |
| `mipMapArray` | `B8AB625D` | 58 / 58 | `17CF47..17CF5F` | 24 / 50 |

Retail publishes the technique bytes at `0x0AB1FA04/05`. Both graphics passes use `VS_screenTransformT_8d1a9635_Wrapped`; the pixel shaders are `PS_mipMap_8d1a9635_Wrapped` and `PS_mipMapArray_4fe82065_Wrapped`. The effect's primary declaration table at `im+0xC88` supplies these three original source rows. The mounted IDs below come from the complete registry replay, including prior registrations.

| Consumer global | Class and hash | Mounted ID | Declaration span |
|---|---|---|---|
| `0E3D1CF0` | 0 / `0359E565` | `0481` | `17E89F..17E8B7` |
| `0E3D1CF2` | 0 / `D0A69B08` | `0485` | `17E8B7..17E8CF` |
| `0E3D1CF4` | 3 / `7E6FE9B6` | `003D` | `17F3DF..17F3F7` |

The class-3 parent declares nine nested rows, starting at parent plus `0x60`. Both the primary and alternate key of the first nested row are `BC63A397`. Its span is `17F43F..17F457`; retail stores its pointer at `0x0E3D1CF8` or null if absent, and publishes the parent's `+0xC` value `0x0060` at `0x0E3D1D00`. The consumer reads the parent value at `0x085403C9` to size its stack block. At `0x085403EE..0471` it reads the optional nested row, checks the product of type width and effective element count, and writes a float4 into the selected offset only when the size is 16. The mounted row is type `0x0C`, count zero (effective one), offset zero. On the observed shape the computed values are the reciprocal of each source mip dimension, clamped to at least one before the division, followed by two `-1.0` components. Keep the original bounds check and the independent source-texture and mip selection when lowering this consumer.

The later code at `0x08540AA8..0AC0` selects a technique byte, `0x08540584..05E8` uses that effect/pass and binds the source by the real semantic ID, and `0x085409FC` installs the vertex recipe. Guard the original mipmap producer until the binding, parameter block, target transitions and shader pass are translated. These CPU registrations perform no mipmap render.

## Vertex and color registration

The vertex interner at `0x0252B590` hashes the exact word span and arguments, probes under `0x0E3B5180` and reuses an existing match or constructs an entry with engine-owned memory. The calls here pass EDX=ECX=0. The keys below are in original order, with the color call between the first and second. Decode kind at bits 0–2, semantic index at bits 3–6, format at bits 7–12, byte offset at bits 13–19 and stream at bits 20–23. The occupied stream ends below come from the same width and offset computations as `0x0252B9E2..BA17`. All use stream zero. The draw producer supplies the actual stride and any shader-side attribute usage.

| Destination | Dwords | Minimum occupied bytes |
|---|---|---:|
| `0E3D1D08` | `00000300 70018807` | 20 |
| `0E7BB878` | `00000300 60018E06 70020807` | 24 |
| `0E3F5198` | `00000300 60018106 70038807` | 36 |
| `0E3F51A0` | `00000300 10018301 60030E06 70038807` | 36 |
| `0E3F5200` | `00000300 10018301 60030106 70050807` | 48 |

The first, second and fourth keys equal previous `im` entries. The second is read at `0x08C845AC` for the untextured rectangle's 24-byte stream. Formats 2, 6, 16 and 28 correspond to RGBA32 float, RGB32 float, RG32 float and RGBA8 UNORM. [Retail rectangle binding](ps5-im-untextured-program.md) · [Pinned format map](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/TextureFormat.cpp)

The color interner at `0x01BC3DCB → 0x0135D4B0` takes a 68-byte key under `0x0E392A20`, retains or inserts an entry, and the caller discards its returned ID. The key starts with four zero bytes, followed by target 0 `01 08 07 01 08 07 01 0F` and seven repetitions of `00 02 01 01 02 01 01 0F`. Both equations for target 0 are ADD with source factor ONE_MINUS_DST_ALPHA and destination factor DST_ALPHA. The original source tables and alpha-destination jump case 7 at `0x0135DA43` identify the distinction from the untextured rectangle's other preset. All eight targets request RGBA writes, and slots 1–7 disable blending. Carry that logical state to the color interner and retain the entry without fabricating a guest ID. [Retail color cache behavior](ps5-startup-state-defaults.md) · [Pinned factor map](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/State.cpp)

## Early next use of `im`

`DefaultTail.early_im` holds the output for `0x065473E5..0x065474D0`. It reuses `im` ordinal 1, with `default_pos_cpv` and `default_pos_cpv_tex` (hashes `B15BFE22/0E5DF1B0`). Technique ordinals 90/91 select passes 91/92 using global stage pairs `0/7 + 1/14` and `0/3 + 1/74`. These are the typed equivalents of `0x0E7BB868/870` and `0x0E3F5190`. The seven subsequent class-0 lookups occur in the following order. A miss returns zero in retail, represented as `None` in the native output.

| Hash | ELF destination | Mounted ID |
|---|---|---|
| `4FA5D763` | `0E3F5192` | `04CD` |
| `6E8725E4` | `0C036A94` | `0248` |
| `0048742C` | `0C036A96` | `0240` |
| `E688861E` | `0C036A98` | `046D` |
| `3D717C13` | `0C036A9A` | `0471` |
| `A96F368C` | `0C036A9C` | `0475` |
| `314B8C17` | `0C036A9E` | `0479` |

Replace this publication with the typed result before admitting downstream pass users. The CPU texture and recipe registrations do not make those passes executable. A later renderer producer still owns lazy module/pipeline realization and its failure.

## Verification

Compared the original retail ELF and the loaded `target/ps5-boot-native-default-aux-final/retail.exe` (PE SHA-256 `dd5020e52d09c73804e78c29e700914945495c94a266b388cb0686264202c422`). For the sampled code the PE RVA equals the ELF address plus `0x10000`.

| ELF address | Retail bytes | Matched PE |
|---|---|---|
| `01BC4D9C` | `48 8b 0d 45 51 ba 0c` | `0f 0b 90 90 90 90 90` |
| `01BC4DA3` | `48 8b 40 28` | `0f 0b 90 90` |
| `01BC4E56` | `e8 75 ed ff ff` | `0f 0b 90 90 90` |
| `01BC4E5B` | `e8 e0 63 96 00` | `0f 0b 90 90 90` |
| `01BC4E60` | `48 8b 05 41 51 82 08` | Match |
| `01BC4E81` | `c3` | Match |
| `065473E5` | `e8 d6 1b 40 fd` | `0f 0b 90 90 90` |
| `065474D1` | `e8 3a 90 40 fd` | Match |
| `08540584` | `48 8b 3d 5d 17 e9 05` | Match |
| `08C845AC` | `48 8b 05 c5 72 b3 05` | Match |

The temporary harness ran 11 tests against the mounted capture and the existing catalog/semantic tests. It checked the mounted IDs and spans, ordered vertex lookups and all 68 color bytes against ELF constants, optional absent metadata, and rejection of a missing resource, a different mounted variant, a changed mipmap stage identity and an unsupported nested parameter type. It uses test fixture handles for the owner lookup. The live title capture supplies independent evidence for real textures before the guard. The tail itself has no runtime integration claim.
