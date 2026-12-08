# Native startup clear recorder

`record_full_attachment_clear` records a Vulkan dynamic-rendering scope with `loadOp=CLEAR` and `storeOp=STORE` for one color view, one depth view, or both. It records into an existing graphics command buffer. Attachment owners and the renderer command stream supply lifetimes, layouts, ordering and synchronization. [Source](../../crates/skylinevice-arena-host/src/frame/startup_clear.rs) · [Vulkan render pass rules](https://docs.vulkan.org/spec/latest/chapters/renderpass.html)

## Supported title contract

The title pass must establish full logical pixel and sample coverage, a uniform logical value, and the exact mip and layer selection. The recorder compares the selection against the actual supplied view range and compares the requested area against the logical extent of that mip. It accepts a single mip and explicitly counted contiguous layers, including a view of one layer within a larger backing image. The view can start at a nonzero mip or layer. Color and depth may share a scope if they have matching extents, layer counts and native sample counts and can execute together.

The supported color format is `R8G8B8A8_UNORM` with binary32 zero or one in each channel. These values encode exactly, including the auxiliary white tuple and primary zero tuple. The supported depth format is `D32_SFLOAT` with positive zero and a depth-only view. Native 1×, 4× and 8× counts are accepted after the caller establishes full coverage for that count. Partial pixels, partial samples, uncertain logical coverage, sRGB, integer or prepacked reinterpretations, and unverified conversions return `UnsupportedClear` before either attachment records work. [Retail clear and alias mapping](ps5-clear-contract.md) · [Startup attachment formats and samples](ps5-startup-target-resources.md)

The materialization shader uses a reinterpreted storage view whose loop limit counts stored alias fragments. The bridge must prove a mapping to every logical sample of the actual attachment before selecting `FullPixelsAndSamples`. Passing an alias range, the base attachment's sample count, or the `0xFF` color mask by itself does not establish that proof. The primary companion can access the same backing after the attachment use. Record the clear against the primary attachment view if the title selects it, then use an explicit dependency before any companion shader access or presentation. [Primary companion contract](ps5-primary-companion-view.md)

## Integration API

```rust
unsafe fn record_full_attachment_clear(
    recording: &ClearRecording<'_>,
    color: Option<&ClearAttachment>,
    depth: Option<&ClearAttachment>,
) -> Result<(), UnsupportedClear>
```

1. Declare the module and query/enable core Vulkan 1.3 `dynamicRendering` on the renderer device. `ClearRecording` takes the live device, the recording command buffer pulled from the ordered graphics context, and whether the feature was enabled. Record outside another render or video scope.
2. At the logical producer/preparation boundary before console descriptor construction, carry the selected backing identity, view, normalized mip/layer range, logical render area and per-attachment clear. Follow the gates around `0x01989580` and `0x001945B0` to decide whether any operation applies. Populate `ClearAttachment` from the actual native image and view, format, sample count, logical mip extent, current attachment layout, view range and selected clear range. Supply `ClearCoverage::FullPixelsAndSamples` only when established by that title operation. The API permits color only or depth only when the other attachment has no selected clear. Group both only if they belong at the same place in the command stream.
3. Before execution, establish queue ownership and transition the selected subresources to `COLOR_ATTACHMENT_OPTIMAL` for color or `DEPTH_STENCIL_ATTACHMENT_OPTIMAL` for depth. A caller-established `GENERAL` layout also works for either attachment. Order the corresponding color-output or depth-test stages and writes against prior consumers or producers. After the scope, use barriers and queue synchronization derived from the first actual consumer. Keep any acquired swapchain image and both views valid through GPU completion. The recorder does not allocate, submit, present, wait, or record any layout transitions.
4. Preserve producer ordering across the first bind/preparation calls and the actual submission. Surface unsupported work through the existing guarded failure path. The eventual title-driven caller and submission establish game integration.

## Standalone GPU validation

The Windows Vulkan test passed on an RTX 5080. It seeded two mips and two layers of independently backed RGBA8 UNORM and D32 images, cleared the complete 5×3 view of mip 1/layer 1 on each image in one recorded scope, then copied all subresources to host-visible memory. Readback found opaque white and positive zero in the selected color and depth subresources and unchanged green and depth-one sentinels in the other three subresources of each image. The test also rejected partial pixels, partial samples, unverified coverage and an incorrect layer selection. This is a single-sample, standalone GPU test without a Vulkan validation layer. It does not exercise title startup, swapchain acquisition, multisample readback or packed alias materialization.

Run from the repository root in PowerShell with Rust, a Vulkan 1.3 loader and a graphics device that supports dynamic rendering. This creates a temporary crate using the same dependency versions as the validation run.

```powershell
$clearProbe = Join-Path ([System.IO.Path]::GetTempPath()) ('skylinevice-startup-clear-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $clearProbe | Out-Null
$clearSource = (Resolve-Path crates/skylinevice-arena-host/src/frame/startup_clear.rs).Path.Replace('\','/')
@(
  '[package]'
  'name = "skylinevice-startup-clear-validation"'
  'version = "0.0.0"'
  'edition = "2024"'
  '[dependencies]'
  'anyhow = "=1.0.105"'
  'ash = "=0.38.0"'
  '[lib]'
  "path = '$clearSource'"
) | Set-Content -Encoding ascii (Join-Path $clearProbe Cargo.toml)
cargo test --manifest-path (Join-Path $clearProbe Cargo.toml) --lib -- --nocapture
```
