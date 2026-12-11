# Native API reference used by the shadow owner

Official source fetched directly from KhronosGroup/Vulkan-Docs `main`,
`chapters/dispatch.adoc` (SHA256 `3994c246d7997101be82292b3e06ae92c03155d370c9c2d33bf6b91254d607df`). The extraction tool's
search-only backend could not extract the page; direct HTTPS retrieval succeeded.

The `VkDispatchIndirectCommand` validity entries00417/00418/00419 require
x/y/z within the device's corresponding maxComputeWorkGroupCount. The owner
checks a conservative source-list capacity bound for reveal classes0..17;
CS127's other class scales remain in the original selected shader.

The pre-existing checked reference in `../contracts/vulkan-reference.md`
records the independent indirect4-byte alignment, INDIRECT_BUFFER usage,
COMPUTE/SHADER_STORAGE_WRITE → DRAW_INDIRECT/INDIRECT_COMMAND_READ dependency,
and distinct shader-storage read dependency. The implementation uses one
actual12-byte range per32-byte indirect slot and same-family ownership only.
Foreign-family receipts are refused even when their fence retired.

This is API/reference evidence, not a validation-layer/GPU result.
