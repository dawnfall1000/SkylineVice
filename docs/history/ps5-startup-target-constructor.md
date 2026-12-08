# Native startup attachment constructor

`startup_targets.rs` implements the engine attachment constructor candidate for the 1×1 auxiliary color/depth pair and the compatibility and binding path for the primary swapchain output. The normal title device call now validates the primary description through this module before creating the Vulkan output and companion views. The auxiliary pair still needs its live title call site. [Implementation](../../crates/skylinevice-arena-host/src/vkcore/startup_targets.rs) · [Retail resource evidence](ps5-startup-target-resources.md)

## Resource contract

| Producer | Accepted inputs | Native result |
|---|---|---|
| Auxiliary color at `0x01BC4897` | `1×1`, 2D kind 1, layer/mip counts 1, format `0x1C`, flags `0x28`, sample mode 2 or 3, logical color from the producer | Owned `R8G8B8A8_UNORM` image and color view, 4× or 8× |
| Auxiliary depth at `0x01BC48D6` | Same image shape and sample mode as color, format `0x14`, flags `0x48`, logical depth from the producer | Owned `D32_SFLOAT` image and depth-only view with the same sample count |
| Primary slots at `0x0851DF74 → 0x08521951` | Resolved title extent, nonzero slot count, 2D kind 1, one mip and layer, mode 0, format `0x1C`, flags `0x28` or `0xA8`, secondary disabled, logical constructor color. Format `0x1D` is supported with flags `0x28`. | Whole single-sample color view per swapchain image. `0xA8` adds a same-image, same-format whole storage view. |

Both paths require layout request `0xFF`. The option word must be 1 for the auxiliary pair or `0x800` for primary output. The normal retail boot sets primary option byte `0x10`, flags `0xA8`, and format `0x1C`. `0x08521A45 → 0x01BC9780` creates a shader view on the same backing, taking the backing format at `0x01BCAC63`. The writable-capable descriptor path at `0x01BC9CA5 → 0x01BCADB0` sets the storage role. `0x0384C2BE` reads the companion for the selected slot and `0x0384C2DA` compares backing identity. `0x03856317` records a resource operation for the same backing and range. This establishes storage eligibility and shared backing. The shader access and its synchronization still need the translated consumer.

The Vulkan path for `0xA8` requires `COLOR_ATTACHMENT | STORAGE` on the surface and optimal-tiling support for both on `R8G8B8A8_UNORM`. Each image has its own whole color view and a separate whole storage view. In `0x28` mode, the format maps to `R8G8B8A8_UNORM` or `R8G8B8A8_SRGB` according to the title ID. Both use `SRGB_NONLINEAR` presentation. Secondary output, `0x1D` with the companion option, and alternate display formats `0x18/0x0A` return errors until their view and presentation contracts are implemented.

The auxiliary constructor queries support for each exact format, sample count, tiling and usage on the renderer's physical device. It creates optimal-tiled images, selects a compatible ordinary device-local memory type using the requirements mask, allocates dedicated memory and binds at offset zero. Each view uses the image format and the full mip 0/layer 0 range. Destruction releases each view, then its image, then its allocation. The same cleanup covers partial construction, including a depth failure after successful color creation. These two allocations use the renderer's live Vulkan device. Their sizes and memory types come from Vulkan image requirements. [Vulkan image capabilities](https://docs.vulkan.org/spec/latest/chapters/capabilities.html) · [Dedicated allocation](https://docs.vulkan.org/spec/latest/chapters/memory.html)

`AttachmentBinding` exposes the resource and view together with extent, format, range, sample count and logical clear. `StartupClear::as_vulkan` supplies the floating-point color or depth value when the pass selects a clear. The image starts in `UNDEFINED` and its first consumer owns the transition. A whole-sample color clear with the auxiliary tuple of four ones produces `0xFFFFFFFF` in the mapped UNORM format when the observed pass covers those samples. Sample subsets, alias/storage views, load/store decisions and clear materialization ordering remain pass work. [Retail clear evidence](ps5-clear-contract.md)

## Title hookup

1. Declare the module in the arena host and invoke it on the existing renderer device. Keep the existing CPU initialization around both constructor sites in `0x01BC4120`. At the pair's engine boundary, decode the 14 bytes provided through RSI before each constructor call. Read little-endian width/height/layers at `+0/+2/+4`, kind/format/layout/sample/mips at `+6…+0xA`, option word at `+0xB`, option byte at `+0xD`, and copy R9D. Copy four binary32 channels for color and the first binary32 component for depth from the pointer at caller `[rsp+8]`. Validate the observed zero second depth dword and the null initial data/reuse arguments when selecting this path. Use the actual mode byte selected at `0x01BC483D` from the title's adapter capability. Preserve EDX=1, ECX=2 and the zero optional inputs as checks of the targeted call shape.
2. The color and depth calls occur separately. The bridge can make the pair once both descriptions are available, before the views become observable, or reconstruct the small producer sequence at its engine boundary with the same inputs and ordering. Publish both resources through the native registry only after both allocations and views succeed. Preserve the two engine keys in the registry and switch their consumers at `0x01988766/0x01988775` to the corresponding `AttachmentBinding`. Replace the engine-owned creation and view publication together with these consumers. The unrelated default-texture calls in the same function have their own contracts.
3. The primary output handoff propagates format `+0x124`, slot count `+0x154`, secondary flag `+0x13C` and option bit `+0x194` from the copied config, together with the slot description derived at `0x0851DECF`. Width and height must agree with the title's nonzero 16-bit description and the actual swapchain extent. The output owner checks the actual parameters and capabilities and retains the format, images and both view roles until teardown.
4. At `0x06F64CC0`, use the title's current output slot and its explicit per-frame mapping to a successfully acquired native image index. Pass both indices, actual swapchain creation metadata, and the output owner's images and matching views to `bind_acquired`. This validates ranges and borrows handles from the owner while preserving the logical output clear independently. The renderer must carry an acquired image across bind, GPU completion and presentation using its native synchronization. If the swapchain is rebuilt, refresh the mapping with the new generation before a caller sees a view. Keep the owner and its views alive through work already submitted.
5. Propagate creation failures before engine readiness and before either path publishes resources. Clear and bind consumption must honor the original branch and once flags. Retire command references before releasing attachments and drop the resource owners before destroying the renderer device. `ash::Device::clone` copies the dispatch handle and leaves Vulkan device lifetime with the renderer owner. A native registry held by that owner can drop the pair explicitly before its device teardown. The constructor creates resources and supplies data for later command recording.

### Rust integration API

- `unsafe AuxiliaryTargets::create(&Instance, PhysicalDevice, &Device, color: TitleAttachmentDesc, depth: TitleAttachmentDesc) -> Result<AuxiliaryTargets>`. Store the returned owner in native renderer state. `color()` and `depth()` borrow `AttachmentBinding` values.
- `PrimaryOutputTarget::new(desc: TitleAttachmentDesc, title_slot_count: u32, secondary_enabled: bool) -> Result<PrimaryOutputTarget>`. Use `image_format()` to select the swapchain format and `check_swapchain(&SwapchainCreateInfoKHR)` to check the actual creation parameters.
- `unsafe PrimaryOutputTarget::bind_acquired(&SwapchainCreateInfoKHR, &[vk::Image], &[vk::ImageView], title_slot: u32, acquired_index: u32) -> Result<AttachmentBinding>`. The caller supplies live, corresponding handles and a valid acquisition. The native index may differ from the engine slot.

## Independent validation

Both embedded tests passed on Windows using the NVIDIA GeForce RTX 5080. Vulkan created, allocated, bound, built views for, and dropped the 4× and 8× auxiliary pairs twice per mode. The test verifies both aspects and formats, logical clear conversion, shape and sample counts, plus rejection of mismatched sample modes. The primary test verifies format and swapchain-parameter matching and exercises the unsupported output paths. The primary test uses creation metadata without a window or acquired image. This run used the native driver without a Khronos validation layer, submitted no GPU clear, and did not execute a title caller.

Run this PowerShell block from the repository root with Rust, the Vulkan loader and a graphics device. The temporary crate pins the dependency versions used for the test. The tests access the module from its existing workspace path, and the arena host manifest is outside the test crate.

```powershell
$startupTargetProbe = Join-Path ([System.IO.Path]::GetTempPath()) ('skylinevice-startup-targets-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $startupTargetProbe | Out-Null
$startupTargetSource = (Resolve-Path crates/skylinevice-arena-host/src/vkcore/startup_targets.rs).Path.Replace('\','/')
@(
  '[package]'
  'name = "skylinevice-startup-target-validation"'
  'version = "0.0.0"'
  'edition = "2024"'
  '[dependencies]'
  'anyhow = "=1.0.105"'
  'ash = "=0.38.0"'
  '[lib]'
  "path = '$startupTargetSource'"
) | Set-Content -Encoding ascii (Join-Path $startupTargetProbe Cargo.toml)
cargo test --manifest-path (Join-Path $startupTargetProbe Cargo.toml) --lib -- --nocapture
```
