# SkylineVice Vulkan inventory

- Runtime: Rust (ash), crates/sv-vkcore (device, formats table vk_formats), crates/sv-shader
  (RDNA2 ISA to SPIR-V), crates/skylinevice-arena-host (frame recording, UI, present).
- GPU used for bring-up: NVIDIA RTX 5080. Tests that create a device may need
  VK_LOADER_LAYERS_DISABLE=~implicit~.
- Standing rule (user, 2026-12-07): check Vulkan best practice and the spec regularly; every
  worker that touches Vulkan code consults the spec through the vulkan-encyclopedia skill, caches
  the pages it used under .Vulkan-Encyclopedia/docs and records project findings under notes/.
- Notes index: notes/patterns/present-pacing.md.
