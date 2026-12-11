# Acceleration structures and ray query: rules the RT scene registry relies on

Source: Vulkan SDK 1.4.363.1 registry on this machine (`D:/VulkanSDK/1.4.363.1/share/vulkan/registry/validusage.json`
and `vk.xml`), read 2026-12-10. Project observations are marked as such.

## Authoritative (registry)

- Extension dependencies (`vk.xml`): `VK_KHR_acceleration_structure` = (1.1 + `VK_EXT_descriptor_indexing` +
  `VK_KHR_buffer_device_address`, or 1.2) + `VK_KHR_deferred_host_operations`. `VK_KHR_ray_query` = (`VK_KHR_spirv_1_4`
  or 1.2) + `VK_KHR_acceleration_structure`. `VK_KHR_deferred_host_operations` has no feature struct.
- A buffer created with `SHADER_DEVICE_ADDRESS` usage must be bound to memory allocated with
  `VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT` (VUID-vkBindBufferMemory-bufferDeviceAddress-03339).
- Acceleration-structure storage buffer needs `ACCELERATION_STRUCTURE_STORAGE` usage (CreateInfo buffer-03614);
  the structure's offset in the buffer must be a multiple of 256 (offset-03734).
- Build inputs (vertex, index, transform, instance data) need `ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY` usage
  (vkCmdBuildAccelerationStructuresKHR geometry-03673).
- Scratch address must be a multiple of `minAccelerationStructureScratchOffsetAlignment` (pInfos-03710). Scratch
  ranges of different `pInfos` elements of one command must not overlap (scratchData-03704), and scratch must not
  overlap an update source (scratchData-03705).
- Instance data address must be aligned to 16 bytes (pInfos-03715). Triangle vertex data must be aligned to the
  component size of a non-packed vertex format (pInfos-03711).
- Update mode: source built with `ALLOW_UPDATE` (pInfos-03667), same vertex format as the last build (pInfos-03763).
- Compaction: source built with `ALLOW_COMPACTION` (VkCopyAccelerationStructureInfoKHR src-03411; the compacted-size
  query has the same requirement, accelerationStructures-03431); destination at least the queried compacted size
  (mode-12419); source and destination memory must not overlap (dst-07791).
- Build, copy and property-write commands are only allowed outside a render pass instance.
- `vertexFormat` must have `ACCELERATION_STRUCTURE_VERTEX_BUFFER` format features (vertexFormat-03797).
- Synchronization2 masks: `ACCELERATION_STRUCTURE_WRITE` needs the build or copy stage (03928).
  `ACCELERATION_STRUCTURE_READ` may be paired with a shader stage only when `rayQuery` is enabled (03927 / 06256).
  `SHADER_READ` is valid at `ACCELERATION_STRUCTURE_BUILD` (07454). The stage `ACCELERATION_STRUCTURE_COPY` needs
  `rayTracingMaintenance1` (10752).

## Project observations

- `sv_rt::startup_rt_scene::Registry` always creates the structure at offset 0 of its own buffer and issues one build
  per `vkCmdBuildAccelerationStructuresKHR` call with a memory barrier between calls, so one scratch buffer is reused
  sequentially within a frame.
- `rayTracingMaintenance1` is not enabled; compaction copies are synchronized at the build stage.
- Descriptors (`sv_rt::startup_rt_bind`, checked in `validusage.json` of SDK 1.4.363.1): a write of
  `ACCELERATION_STRUCTURE_KHR` carries `VkWriteDescriptorSetAccelerationStructureKHR` in `pNext` with
  `accelerationStructureCount == descriptorCount` (VkWriteDescriptorSet descriptorType-02382; in ash set
  `descriptor_count` by hand, the base struct has no array for this type); only top-level structures
  (pAccelerationStructures-03579); a null handle needs `nullDescriptor` (03580), which is not enabled. The TLAS is
  bound per dispatch, never in the update-after-bind set. A descriptor pool is reset only after every command
  buffer that used its sets has completed (vkResetDescriptorPool descriptorPool-00313).
- Reading a compute-written buffer on the host: `HOST_READ` access needs the `HOST` stage in the barrier
  (VkMemoryBarrier2 dstAccessMask-03916); the read itself waits for the recording's receipt.
- Registry buffers are sub-allocated from the `vk_memory` device-address pool family (`AddressMode::Device`). A
  fixture that opens its own device must call `vk_memory::retire_device` before `vkDestroyDevice`.

## Observed under the validation layer (2026-12-10, SDK 1.4.363.1, RTX 5080 driver 621.47)

Project observations from `docs/engine/vulkan-rt/validation.md`; VUID texts are the layer's own messages.

- The registry's build, refit, compaction copy, per-frame TLAS rebuild on pooled storage and the per-dispatch TLAS
  descriptor ran with core and synchronization validation and produced no message (`rtx_lifecycle`, `rtx_scene`).
- Destroying an acceleration structure that a pending command buffer uses is
  VUID-vkDestroyAccelerationStructureKHR-accelerationStructure-02442. The layer reports it reliably, so a fixture
  that drops a frame lease early is a usable negative control for deferred destruction.
- A SPIR-V module with `OpExecutionModeId LocalSizeId` (glslang, target `vulkan1.3`, specialization-constant local
  size) needs the `maintenance4` feature enabled on the device (VUID-RuntimeSpirv-LocalSizeId-06434).
  `sr_trace_rayquery.spv` is such a module; `bvh8_rayquery.spv` and `rt_debug_rays.spv` are not. The renderer device
  does not enable `maintenance4`.
- `vkCmdPipelineBarrier`: an access flag in `dstAccessMask` must be supported by a stage of `dstStageMask`
  (VUID-vkCmdPipelineBarrier-dstAccessMask-02816); `SHADER_READ` with only the transfer stage is an error.
- Fixtures without their own messenger: `VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`, `VK_ADD_LAYER_PATH=<sdk>\Bin`,
  `VK_KHRONOS_VALIDATION_DEBUG_ACTION=VK_DBG_LAYER_ACTION_LOG_MSG`, `VK_KHRONOS_VALIDATION_LOG_FILENAME=<file>`,
  `VK_KHRONOS_VALIDATION_VALIDATE_SYNC=true`. The file is created empty when the layer loads, so "empty" and
  "missing" are different results. The layer stops repeating one VUID after 10 reports.
