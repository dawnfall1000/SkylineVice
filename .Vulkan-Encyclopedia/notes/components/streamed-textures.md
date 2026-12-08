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
