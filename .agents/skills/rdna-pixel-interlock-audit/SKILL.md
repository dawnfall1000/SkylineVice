---
name: rdna-pixel-interlock-audit
description: Use when lowering RDNA ordered fragment shaders to Vulkan.
---

Identify the ticket acquisition, spin, wave collision partition, actual UAV operations, and release from local stage disassembly. Refuse unknown templates instead of no-oping scalar register writes or release messages. Preserve lane eligibility separately from physical wave arbitration. For an ordered Vulkan pixel interlock, prove that all UAV conflicts map to overlapping framebuffer pixels; API support alone does not prove that mapping.

Validate with CPU-only `lower_all` plus `spirv-val`. Also parse the emitted SPIR-V CFG: every return path must traverse begin and end exactly once, in order, and the intended storage accesses must occur inside the pair. Check extension and feature enablement separately from offline validation. For native AMD explicit-LOD gather, inspect Lod and optional Offset operands and check `VkTextureLODGatherFormatPropertiesAMD` for the actual bound image configuration before accepting a live pass.
