# Retail mode-15 regular UI prepass

The regular callback rebinds its independent offscreen color and depth at `0x0113CF1E/37`, then selects and draws the mounted `im/CS_BLIT_COLOUR` effect before entering the next UI output setup at `0x0113D113`. This is a rectangle draw to the selected regular color view. The acquired swapchain image is separate. The latest pinned boot reached the rebind and stopped at `0x0113CF44`, so the draw contract below comes from the retail ELF, the mounted catalog, and the pinned rectangle reference. [Latest pinned regular callback](../../target/ps5-menu-scheduler-regular-frame.md)

## Producers and inputs

| Operation | Verified contract |
|---|---|
| Constants | `0x0113CF60–6D` zeros 96 bytes at caller `RBP-0x90`. `0x0113CFC7–D5` supplies that pointer in RDI, mode 15 in ESI, null in RDX. Mode 15 goes through the first resource lookup and then jump-table entry 13 at `0x09D2FA18` directly to `0x011ECC39`. The latter path leaves the block contents unchanged. |
| Null resource semantic | `0x03946366` resolves class 0 hash `0x212469A4`, stored at `0x03946375 → 0x0BF1B132`. The mounted catalog resolves `0x0465`. `0x011ECA02–5E` skips ID zero or an unchanged slot. Otherwise it binds the caller's null source to slot `id >> 2` and invalidates the appropriate lane and per-slot cache. Neither linked shader samples a resource. |
| Constant semantic | `0x0394637C` resolves class 3 hash `0x7E6FE9B6`, stored at `0x03946388 → 0x0BF1B130`. The mounted catalog resolves `0x003D`. For a nonzero ID, `0x011ECC76` copies the caller's 96 bytes and `0x011ECC84` binds the resulting range to slot `id >> 2`. For a zero ID the title skips the update. A live draw on that branch would need the prior resolved binding. |
| Pass and side | `0x011ECCD1 → 0x011DE090` selects owner `[0x0BF1B100]`, technique byte `[0x0BF1B11F]` and variation 0. Mounted technique 38, pass **`0x26`** (38 decimal) links VS family 0 ordinal 4 and PS family 1 ordinal 33. At mounted `+0x17CD67`, pass byte 0xA has no state-override bits and the side selectors at +0x12 are `FF 09 FF FF`. Inline side record #9 occupies `+0x180147..0x180167`. Its constant entry ends with `B6 E9 6F 7E 00 04 00 00` and associates the selected class-3 semantic with the shader's constant binding. |
| Geometry | At `0x0113D022` the caller sets topology `0x11` (RECT_LIST), then allocates 3 × 24 bytes at `0x0113D097`. `0x0113D0A3–0x0113D102` writes the records below. `0x0113D107 → 0x011ED3A0` calls the draw with count 3, instance count 1 and the context's stock immediate start field. |
| Draw enabled | `0x00074BDC–0x00074C00` emits the auto-index draw only if `ctx+0x49068 & 0xE0000000 != 0` on this topology. The title sets that cache from the stage pair's `+0x188` at `0x0012AFA3/AFBE`. For the ordinary VS+PS combination this is the selected VS `ShaderSpecialRegs+0x18`, copied at `0x0851571B`. Its mounted value is `0x0000000040000000`. Use the selected program's producer value. The renderer returns a no-draw result for a clear gate and performs no image operations on that arm. |
| Postdraw | `0x011ED45C–0x011ED494` relinquishes immediate stream/scratch references and returns pending topology to 4. The caller reaches the next UI output state at `0x0113D113`. The replacement's rendering scope ends before this cut. The integration owns any CPU-side continuation and updates logical state in the original order. |

Each row is XYZ binary32 at byte 0, packed RGBA8 UNORM at byte 12 and UV binary32 at byte 16.

| Vertex | XYZ | RGBA word | UV |
|---|---|---|---|
| 0 | `(-1, 1, 0)` | `FFFFFFFF` | `(0, 0)` |
| 1 | `(-1, -1, 0)` | `FFFFFFFF` | `(0, 1)` |
| 2 | `(1, -1, 0)` | `FFFFFFFF` | `(1, 1)` |

The lowered VS fetches all three attributes. The PS takes perspective-center color, multiplies by the four binary32 words at constants `+0x20..+0x30`, and applies the program's FP16 RTZ color export. It consumes no texture, sampler or depth export. The recorder expands the verified axis-aligned geometry to two triangles with corner `v0+v2-v1`. The UVs follow the same interpolation and the consumed color is uniform. It validates the inherited filled raster key, including back-cull. RECT_LIST uses bounding-box coverage and the pinned reference discards polygon culling for that primitive. [AMD screen rectangle behavior](https://github.com/GPUOpen-LibrariesAndSDKs/Barycentrics11/blob/master/ags_lib/inc/amd_ags.h) · [Pinned reference state](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/State.cpp#L1931) · [Pinned reference test](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/tests/Graphics.cpp#L11080)

## Viewport, state and write ownership

- The color bind at `0x011EBEF0–0x011EBFAA` sets origin zero, selected mip width and height, and depth range `[0,1]` when it installs a new viewport. The same-view fast return at `0x011EBDA5` preserves pending values. The effective inputs are the six floats at `ctx+0x121E8`, consumed at `0x0012A7E8`. The adjacent scissor at `ctx+0x12200` supplies signed x, y, width and height, consumed at `0x0012A3F1–0x0012A488`. Frame begin seeds `[0,0,0x3FFF,0x3FFF]`. The recorder uses the actual pending values, rounds the verified positive viewport as stock does, and clips the scissor to the image extent.
- At `0x0113CF82–99` the prepass selects depth/stencil preset `[0x0E7BB7C0]`, with both tests and writes disabled. The side row leaves raster, blend and stencil-ref state alone. The pending raster and color key come from `ctx+0x1221C/+0x12228`, blend constants from `+0x121C0`, and sample mask from `+0x12210`. The draw-state consumer normally resolves pending keys at `0x00129BFD–0x00129C2B`. A live override pointer at `ctx+0x121E0` changes the state source and requires its own mapping before the recorder is eligible.
- The ordinary route exports color 0, intersects it with the effective color mask, and preserves the inherited blend and 1× sample mask. Only covered pixels and enabled channels may receive the exported value. The 96-byte stock source makes the fragment export transparent black. The final destination depends on blending and coverage. The offscreen color stays in attachment layout for the next operation, with read/write access published after recording. Depth contents and native state remain untouched. Its logical binding and lease stay on the same `RecordedRegularPass`.

## Integration and verification

Use `resolve_regular_blit(readiness, semantics)` and the real stage pair from `lower_blit_colour(readiness)` on the draw-enabled branch. The guarded stock caller can provide the exact constant and vertex bytes through `stock_regular_blit_inputs()`. Supply live or independently recovered pending viewport, scissor, raster, color mask, blend constants and effective sample mask. Call `RendererOutput::record_regular_blit` with the active `FrameCommands` and the same `RecordedRegularPass` validated at the rebind. Retain the returned pipeline and vertex buffer receipt, along with existing attachments, through the real frame fence or a successful command-buffer reset. The caller submits and owns the later UI/pass bindings. [Native recorder](../../crates/skylinevice-arena-host/src/frame/startup_regular_blit.rs)

Anchor bytes below are from local retail ELF, file offset VA + `0x4000`. These labels and mounted spans are ready for a canonical IDA batch. No separate boot was run. The next integrated capture should record the selected semantic IDs, actual draw modifier, viewport/scissor, state IDs, target tokens and frame generation at the mode-15 cut, then confirm the next UI setup and the associated submission.

| ELF VA | Original bytes | Candidate label |
|---|---|---|
| `0x0113CF60` | `C5 FC 11 85 70 FF FF FF` | ZeroRegularBlitConstants |
| `0x0113CFD5` | `E8 96 F9 0A 00` | SelectRegularBlitColourMode |
| `0x03946375` | `66 89 05 B6 4D 5D 08` | PublishImOptionalTextureSemantic |
| `0x03946388` | `66 89 05 A1 4D 5D 08` | PublishImBlitConstantSemantic |
| `0x011ECC76` | `E8 A5 38 EA FE` | StageImBlitConstantBlock |
| `0x011ECCD1` | `E9 BA 13 FF FF` | BindImTechniqueVariation |
| `0x0113D022` | `41 C6 86 2D 22 01 00 11` | SelectRegularRectangleList |
| `0x0113D097` | `E8 74 F2 FB FE` | AllocateRegularBlitVertices |
| `0x0113D107` | `E8 94 02 0B 00` | ConsumeRegularBlitVertices |
| `0x0851571B` | `48 89 83 88 01 00 00` | CacheStagePairDrawModifier |
| `0x0012AFA3` | `49 89 81 68 90 04 00` | ApplyStagePairDrawModifier |
| `0x00074BEE` | `F7 C1 00 00 00 E0` | GateImmediateGraphicsDraw |
| `0x0113D113` | `E8 18 04 0B 00` | BeginUiOutputSetupAfterBlit |
