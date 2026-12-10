# Vulkan validation on a title boot

The renderer instance can run under `VK_LAYER_KHRONOS_validation` with a `VK_EXT_debug_utils`
messenger. Every warning and error goes to the arena log (`target/ps5-kyty-<prefix>.log.err`)
in call order. Code: `crates/sv-vkcore/src/vk_debug.rs`, wired in `RendererPool::new`
(`crates/sv-vkcore/src/vk_device.rs`).

## Switch it on

| Variable | Meaning |
|---|---|
| `SKYLINEVICE_VK_VALIDATION=1` | Enable the layer and the messenger. `0` disables. Unset: on in debug builds, off in release builds (the booted DLL is a release build, so set it). |
| `VK_ADD_LAYER_PATH=D:\VulkanSDK\1.4.363.1\Bin` | Where the loader finds the layer. The SDK on this machine was installed with `copy_only=1` (no registry entries), so the path is needed. |
| `_NT_SYMBOL_PATH=<CARGO_TARGET_DIR>\release` | Lets the call-site lines resolve function names (see below). |

```bash
cd D:/SkylineVice-wt/integ
SKYLINEVICE_VK_VALIDATION=1 VK_ADD_LAYER_PATH='D:\VulkanSDK\1.4.363.1\Bin' \
  bash tools/boot/boot-only.sh <prefix> <plan>
grep -a -o "SkylineVice Vulkan [A-Z]* [A-Z|]* \[[^]]*\]" target/ps5-kyty-<prefix>.log.err | sort | uniq -c
```

The boot stays usable with the layer on: the landing screen, the intro (450 frames) and the
loading artwork were reached in every validated boot of 2026-12-10.

## What the log lines mean

- `SkylineVice Vulkan validation requested: layer ... (enabled), debug-utils messenger enabled`:
  printed once at instance creation. `not installed` means the loader did not list the layer.
- `SkylineVice Vulkan ERROR VALIDATION [<VUID> <id>]: <message>`: one line per report. Each
  message id is logged four times, later ones are only counted, so a per-frame error cannot
  flood the log. The count per id in the log is therefore at most 4 and says nothing about
  how often the error occurred.
- `SkylineVice Vulkan call site of <id>:` follows the first report of each validation id and
  lists our own stack frames of the call that triggered it.
- `SkylineVice Vulkan validation summary: N errors, M warnings`: printed when the renderer
  instance is destroyed. A boot that ends in a kill or a fault does not print it.
- `WARNING GENERAL [Loader Message]: Layer name GalaxyOverlayVkLayer ... does not conform`:
  the loader complaining about an installed third-party overlay; not ours.

## Function names in the call sites

Without private symbols the frames only show the nearest export
(`skylinevice_water_scalar_range` and the like), which is useless. For real names:

1. Build the DLL with line tables: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` in the
   environment of `tools/boot/stage-gate.sh` (the PDB grows from about 12 MB to about 84 MB).
2. Boot with `_NT_SYMBOL_PATH` set to the directory that holds `skylinevice_arena.pdb`.

Use a private `CARGO_TARGET_DIR` for this. A shared one can be overwritten by another
session's build between the build and the copy of the DLL.

## State on 2026-12-10 (integ/r267 plus branch wt/t_13332477)

Six kinds of error were reported by the first validated boot. Four are fixed on the branch
and no longer appear; one is diagnosed and open.

| VUIDs | Cause | State |
|---|---|---|
| `VkShaderModuleCreateInfo-pCode-08740`, `RuntimeSpirv-shaderDenormFlushToZeroFloat32-06300` | Every lowered title shader declared `DenormFlushToZero 32`; the RTX 5080 reports `shaderDenormFlushToZeroFloat32 = false` | fixed: the lowering omits the mode where the device lacks it (`sv_shader::builder::set_device_fp32_denorm_flush`) |
| `RuntimeSpirv-vulkanMemoryModel-06265` | Lowered atomics use Device scope, `vulkanMemoryModel` was enabled without `vulkanMemoryModelDeviceScope` | fixed: the feature is enabled with it |
| `VkFramebufferCreateInfo-pAttachments-00877`, `VkImageMemoryBarrier-oldLayout-01208`, `vkCmdBeginRenderPass-initialLayout-00895` | A present-time overlay layer (the frame-rate overlay) draws into the window swapchain images, which we created with `TRANSFER_DST` only | fixed: the images also carry `COLOR_ATTACHMENT` |
| `VkImageViewCreateInfo-image-01003` | The engine takes a cube view of a square 2D array texture with six layers; the native image lacked `CUBE_COMPATIBLE` | fixed in `sv_prim::startup_prim_texfamily` |
| `VkImageViewCreateInfo-image-12397`, `VkImageViewCreateInfo-subresourceRange-09594` | B2–B5 transient depth target (transient IDs 4 and 9, engine format 0x14, passes 0xb2..0xb5): `SceneAttachment::create_b2_b5_transient` creates a `D32_SFLOAT` image, row-252 placement derives `D32_SFLOAT_S8_UINT` from the engine code and creates depth/stencil views of it | **open**, see below |

### The open one: B2–B5 depth target format

`crates/sv-vkcore/src/startup_targets.rs` still maps engine format 0x14 to `D32_SFLOAT` in
four places (`create_b2_b5_transient` and three spec tables), against the rule that 0x14 is
`D32_SFLOAT_S8_UINT` everywhere. The transient lease
(`TransientTexture`, `post/startup_transient_transition.rs`) carries no image format, so
`sched/startup_row252_placement.rs` takes the format from the engine code. The log names the
owner once per transient ID:
`observed row252_prebound_depth_format_from_code: ID 0009 engine code 0x14 assumed D32_SFLOAT_S8_UINT; owner startup_transient_b2_b5.rs:389 ...`.

Telling placement the real format (`D32_SFLOAT`) is not the fix: it was tried (boot t1333g)
and the sampled-view recipe then fails with `format 0x14 mode 0x1 has no compatible native
view`, the placement of slot 0 fails and the title faults before the intro. The consumers are
written for a depth/stencil image, so the owner has to create one: `D32_SFLOAT_S8_UINT` image,
depth+stencil attachment view, depth-only sampled view, and a depth/stencil clear.
