# Streamed world textures (r167)

Project observations, not spec text.

- Owner: `sv-prim/src/startup_streamed_texture.rs` (hook at title 0133FEE0); upload in
  `skylinevice-arena-host/src/abi/startup_streamed_texture_upload.rs`.
- Images come from texfamily `make_image` (format features queried, OPTIMAL tiling,
  SAMPLED | TRANSFER_DST (+ attachment/storage when the format supports them), UNDEFINED initial
  layout), one per stock backing record, published in the texfamily backing registry.
- Uploads use the renderer upload ring (`with_eager_texture_upload`), the same path as TXD eager
  textures: owned staging per level (all layers), per-level copy with
  UNDEFINED -> TRANSFER_DST -> SHADER_READ_ONLY_OPTIMAL, after-scope ALL_COMMANDS /
  SHADER_SAMPLED_READ, then `publish_upload_layout` so reader chokes adopt the layout.
- Re-upload into the same image: old layout UNDEFINED (all content replaced; spec resources,
  "Image Layouts": UNDEFINED discards contents) with an execution-only dependency on earlier
  ALL_COMMANDS work (spec synchronization, "Execution and Memory Dependencies": write-after-read
  needs only an execution dependency). Same queue, so submission order covers earlier reads.
- BC formats: tight per-level byte counts must equal `packed_image_layout` (block-rounded rows);
  copies of BC levels rely on the ring's block-aligned extents (spec copies: offsets/extents must
  be texel-block multiples or reach the subresource edge).
- Tile mode 9 (SW_64KB_S) is not detiled until the shared TXD planner admits it; such images are
  published without content (state `valid = false`), so a consumer must not assume a sampled-ready
  layout for them.

Spec pages consulted (cached under docs/): chapters/synchronization.md (write-after-read),
chapters/resources.md (initialLayout / UNDEFINED), chapters/copies.md (texel block extent rules).


## TXD 1D textures (r169/tile9 9fc18788)
- Engine TXD kind 0 = 1D, always SW_LINEAR (Gfx10 1D allows only linear/Z/R swizzles). Eager path creates VK_IMAGE_TYPE_1D + VIEW_TYPE_1D / 1D_ARRAY (EagerTextureKind::D1/D1Array).
- Spec checks (cached resources.md/copies.md): VUID-VkImageCreateInfo-imageType-00956 (height=depth=1), view-type compatibility table (1D views need 1D images), VUID-VkImageViewCreateInfo-imageViewType-04973 (1D view layerCount 1), 1D buffer→image copies need imageOffset.y=0 and imageExtent.height=1 (the upload ring's full-mip copy satisfies this).
- 1D BC support is per-device: rely on vkGetPhysicalDeviceImageFormatProperties(TYPE_1D) (already queried by realize_eager_texture).
