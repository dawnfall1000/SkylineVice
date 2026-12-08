# Native auxiliary MSAA clear verification

The production `record_full_attachment_clear` cleared every sample of the candidate 1×1 auxiliary color and depth pair on an NVIDIA GeForce RTX 5080 with Vulkan 1.4.357. The test covered separate 4× and 8× submissions. The production recorder was compiled directly from its arena-host source. [Recorder](../../crates/skylinevice-arena-host/src/frame/startup_clear.rs)

| Attachment | Native format | Before the production clear | After the production clear |
|---|---|---|---|
| Color | `R8G8B8A8_UNORM` | `(0, 1, 0, 1)` | `(1, 1, 1, 1)` |
| Depth | `D32_SFLOAT` | `0.75` | Positive zero, bits `0x00000000` |

Both images used optimal tiling, one mip and one layer. The harness independently initialized competing values, recorded a compute read, restored attachment layouts, then passed both live views to the production recorder as a complete pixel and sample range. It recorded a second compute read, made the results available to the host, submitted to the graphics/compute queue, and waited for the fence. The diagnostic shader queries both sample counts and fetches each sample by index with `texelFetch`. The two `OpImageFetch` instructions carry explicit `Sample` operands. The host checks both counts, every RGBA and depth float bit pattern, and untouched output slots beyond the active sample count. It observed all four pairs at 4× and all eight pairs at 8×.

The harness adds `VK_IMAGE_USAGE_SAMPLED_BIT` to each image, alongside the normal color or depth attachment usage, solely for compute readback. The readback descriptors are two sampled images and one host-visible coherent storage buffer. The probe confirmed that the device supports both sample counts for each format with attachment-only usage and with the added sampled usage. The test uses no resolve, and the title resource usage is unchanged.

## Reproduce locally

Run from the repository root with the local witness sources under `target/ps5-aux-msaa-clear-witness`.

```powershell
$witness = 'target/ps5-aux-msaa-clear-witness'
$glslang = 'C:/Program Files/RenderDoc/plugins/spirv/glslangValidator.exe'
& $glslang -V --target-env vulkan1.1 -o "$witness/read_samples.spv" "$witness/read_samples.comp"
if ($LASTEXITCODE -ne 0) { throw 'Diagnostic shader compilation failed' }
cargo run --offline --quiet --manifest-path "$witness/Cargo.toml" --bin probe
cargo run --offline --quiet --manifest-path "$witness/Cargo.toml" --bin witness
```

The [per-sample transcript](../../target/ps5-aux-msaa-clear-witness/witness.log) contains the raw words from both phases. The [format capability probe](../../target/ps5-aux-msaa-clear-witness/capabilities.log) records the attachment-only and sampled usage support.

This standalone test establishes the native result when the caller has already proved full logical pixel and sample coverage. The title’s packed-alias mapping, metadata transitions, and conditions for selecting the clear still require title-side evidence. The test exercises no title branch. [Title auxiliary inputs](ps5-startup-target-resources.md) · [Packed alias analysis](ps5-clear-contract.md)
