# Scaleform render HAL (PS5 retail, r78)

Project observations (not spec text). Spec pages consulted are listed at the end.

## Storage created by InitHAL step six (mesh cache 02C16B20)

- Generated quad stream (02C16C50 -> IndexBuffer_Create(144, 12, 0, span, 1, 0)):
  1728 bytes, 24 instances x 6 vertices x {f32x2 corner, u8x4 instance index}.
  Native owner: `sv_prim::startup_prim_misc` count/stride seed lane, shape
  `GeneratedQuad`. One host-visible + host-coherent `VkBuffer` per engine object,
  usage VERTEX_BUFFER | STORAGE_BUFFER | TRANSFER_SRC | TRANSFER_DST, filled by a
  plain host memcpy at creation (immutable afterwards). Vertex input when bound:
  binding stride 12, location 0 R32G32_SFLOAT offset 0, location 1 R8G8B8A8 offset 8
  (UNORM vs UINT is decided by the consuming batch shader, see
  `startup_sf_vertex_format.rs` normalization notes).
- Vertex / index pages (02C169E0): CPU backing stays stock; the Vulkan side is
  `startup_ui_cache_mirror` (persistently mapped buffer per page record, written at the
  stock packer epilogue, leased by every reader until its fence). Index type UINT16.

## Synchronization facts relied on

- Host writes to HOST_COHERENT memory before `vkQueueSubmit` are visible to the
  submitted commands without a flush (Host Write Ordering Guarantees). Do not use
  non-temporal stores for these fills without an sfence.
- Reading device writes back on the host needs a TRANSFER_WRITE -> HOST_READ memory
  barrier (src stage TRANSFER, dst stage HOST) plus the fence wait; the r78 quad test
  records exactly that.

## Not yet native (next cut)

- `01A1FFA0` DrawRetailUiPreparedPrimitiveBatches reads `[HAL+9BA0]` at 01A20D84,
  01A210A4 (guarded), 01A211E2 (index object, unguarded) and passes it to
  RendererDrawIndexed at 01A21276. The live ordered-draw owner must record into the
  regular UI pass via `record_prepared_ordered_draw` (dynamic rendering, engine
  blend/stencil/scissor) before the guard at 00513FC3 can be lifted.

## Spec pages consulted (cached under docs/docs.vulkan.org/spec/latest/chapters)

- resources.md: VkBufferUsageFlagBits (VERTEX_BUFFER, INDEX_BUFFER, STORAGE_BUFFER).
- memory.md: VkMemoryPropertyFlagBits (HOST_VISIBLE, HOST_COHERENT), mapping.
- synchronization.md: Host Write Ordering Guarantees; memory barriers TRANSFER -> HOST.
- fxvertex.md: vertex input binding stride / attribute offset and format feature rules.
- drawing.md: vkCmdBindIndexBuffer / vkCmdDrawIndexed (for the next draw owner).
- renderpass.md, fragops.md, framebuffer.md: dynamic rendering load/store, scissor,
  stencil and blend state (for the next draw owner; no code in r78 uses them yet).

## r82b: regular callback targets are texfamily images (engine records)

- The regular colour (R8G8B8A8_UNORM) and depth (D32_SFLOAT) targets are now created by the
  texfamily backing owner when the stock factory 0386A690 runs; the regular pass binds the
  texfamily record views. Adoption checks the image usage contains the attachment usage the
  pass needs: VUID-VkRenderingInfo-colorAttachmentCount-06087 (colour view created with
  COLOR_ATTACHMENT) and VUID-VkRenderingInfo-pDepthAttachment-06088 (depth view created with
  DEPTH_STENCIL_ATTACHMENT); views inherit image usage (no VkImageViewUsageCreateInfo).
- Images are OPTIMAL, single-sample, initialLayout UNDEFINED; first use by the regular pass
  transitions from UNDEFINED exactly as for the old OwnedAttachment (no barrier code changed).
- Usage is a superset (SAMPLED | TRANSFER_SRC/DST | STORAGE when the format supports it);
  STORAGE on R8G8B8A8_UNORM costs nothing for correctness; no compression assumptions are made.


## r94: native trace image dumps and the composite fixture
- Trace dump (abi/startup_trace_image.rs) copies a colour image mid-recording:
  - barrier current -> TRANSFER_SRC_OPTIMAL, with src = the owner's tracked stage/access and
    dst COPY/TRANSFER_READ;
  - vkCmdCopyImageToBuffer;
  - barrier back to the tracked layout, with dst = the tracked stage/access, so the owner's next
    barrier (which uses that state as its source) stays a valid execution chain;
  - a buffer barrier COPY/TRANSFER_WRITE -> HOST/HOST_READ;
  - the host reads after the frame fence (retained lease Drop).
  - Spec: synchronization2 layout transitions and the execution/memory dependency chain;
    vkCmdCopyImageToBuffer requires TRANSFER_SRC_OPTIMAL or GENERAL.
- Composite fixture:
  - the hand pipeline with premultiplied blend ONE / ONE_MINUS_SRC_ALPHA over a LOAD primary;
  - viewport y = h, height = -h (negative height needs Vulkan 1.1 / maintenance1);
  - BL/BR/TL/TR clip strip, UV (0,0) = top-left of the source.

## r104: sample role vs attachment role of a regular colour target
- VUID-VkWriteDescriptorSet-descriptorType-00337 (descriptorsets): a SAMPLED_IMAGE / COMBINED_IMAGE_SAMPLER imageView must have been created with VK_IMAGE_USAGE_SAMPLED_BIT.
- VkImageViewUsageCreateInfo (resources): its usage overrides the usage inherited from the image. keyedtarget restricts attachment views to COLOR/DEPTH_STENCIL_ATTACHMENT, so they are never valid in a sampled descriptor (live: such a view sampled 0 on this driver, r103/r104).
- RegularTarget / SceneAttachment: `binding()` = attachment role, `sample_binding()` / `sampled_color_binding()` = sample role (keyed SAMPLED view; texfamily views are unrestricted).
