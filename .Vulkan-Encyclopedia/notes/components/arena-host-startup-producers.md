# Arena host startup producers — Vulkan spec checks (wave 1, 2026-12-02)

Source key: **[spec]** = cached official docs under `docs/docs.vulkan.org/spec/latest/chapters/`; **[project]** = observed in this repo/handoffs; **[inference]** = design guidance.

## Buffer "raw views" (engine view kind 0x27/0x2D, 0135DB40 aliases)

- [spec] `limits.md`: required minimum `maxTexelBufferElements` = 65536; `maxStorageBufferRange` minimum = 2^27 bytes (128 MiB); `minStorageBufferOffsetAlignment` ≤ 256; `nonCoherentAtomSize` ≤ 256.
- [project] Hair global buffers (08B895E0) reach 0x07800000 bytes (selector 3, stride 4 → 0x1E00000 elements). Ped pairs (05B98F70) reach 0x03200000 bytes.
- [inference] Represent these full-range aliases as storage-buffer ranges `(VkBuffer, offset, range)`, not `VkBufferView` texel buffers: element counts far exceed the guaranteed texel-buffer limit. All observed sizes fit the guaranteed storage range minimum, but still check the device's `maxStorageBufferRange` and fail natively (original failure path) rather than truncate.

## Image storage usage

- [spec] `formats.md`: R8_UNORM storage-image support belongs to the `shaderStorageImageExtendedFormats` list, so it is not guaranteed by the base required set.
- [project] `startup_row180_hair_target_bank.rs` adds `STORAGE` usage for flags 0xA8 planes, including the R8_UNORM `+30` plane.
- [inference] Query `vkGetPhysicalDeviceFormatProperties(2)` for `STORAGE_IMAGE` with optimal tiling (and the feature) before requesting STORAGE usage; otherwise image creation is invalid. Don't silently drop the usage; report a native creation failure on the original failure path.

## CPU-written textures mapped by the title (hair key banks, 0133D230)

- [spec] `memory.md`: non-coherent mapped writes need `vkFlushMappedMemoryRanges` with offset/size aligned to `nonCoherentAtomSize` (or `VK_WHOLE_SIZE`). Coherent memory needs no flush, but still needs a host→transfer dependency on submit (queue submission defines host-write visibility).
- [spec] `copies.md`: `vkCmdCopyBufferToImage` uses `bufferRowLength`/`bufferImageHeight` in texels, and the buffer offset must be a multiple of the format's texel block size (4 for RGBA8/R32F).
- [inference] Use a persistent host-visible linear shadow buffer with the title-visible pitch and copy it into the device-local optimal-tiled destination at the title's transfer point (0026A660). That avoids LINEAR-tiled sampled images and keeps untouched rows. Retain the shadow until the copy's timeline value retires before reopening a CPU lease.

## Synchronization reminders

- [spec] `synchronization.md`: use `vkCmdPipelineBarrier2` with `VK_PIPELINE_STAGE_2_COPY_BIT/TRANSFER_WRITE` → consumer stage/access (`FRAGMENT_SHADER`/`COMPUTE_SHADER`, `SHADER_SAMPLED_READ`/`SHADER_STORAGE_READ`) and the layout transition on the destination image.
- [inference] Track the timeline value for upload-source last read separately from the destination's final shader use (see docs/ps5-row180-hair-history-transfer.md lifetime section).
