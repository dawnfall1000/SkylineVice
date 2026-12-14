---
name: skylinevice-inline-root-binding
description: Use when binding SkylineVice inline raw vertex roots.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, rust, vulkan]
    related_skills: [vulkan-encyclopedia]
---

## When to Use

Use for SkylineVice E4 item graphics passes whose lowered stage reflects a raw inline buffer.

## Workflow

- Join static `[(INLINE_MARK, false)]` buffer reflection to the linked `PassUserData.inline` range and qword. Require a whole unambiguous element; do not infer a fixed SGPR or create a synthetic table slot. The E4 Path B item VB owns only range 0, qword 0.
- Resolve the current item's engine VB object at `item+8` through `startup_prim_rawview::resolve_root`. Bound the logical vertex length by the returned root size, and use its native buffer and base, never the `ctx+D9C0` address mirror or per-draw guest-byte copies. Scope the leased `BufferSlice` to the actual emit; mask an outer raw binding on nested non-raw emits and restore on unwind.
- For a provider-owned descriptor, match the reflected type and check the actual allocation usage plus device limits. A `RootBacking` has no usage field, and the known raw VB owner contract covers storage, not uniform; refuse a UBO without usage evidence rather than substituting an SSBO. See Vulkan `VkWriteDescriptorSet` VUIDs 00327–00333.
- Carry the extra `DescriptorResource::Buffer` into `build_draw`; `prepare_reads` and `prepare_mesh_reads` already scan those descriptors for barriers. Retain the root with the pipeline lease through `prepare_draw_sets` so the thread-local scope can end safely after emit.
- Keep ordinary binder callers fail-closed. Test the classification, range identity, native bounds, exact relocated binding, and scope restoration on CPU; leave builds and title boots to the batch integrator when working as a delegated SkylineVice worker.
