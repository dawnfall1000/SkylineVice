# Native API checks consulted

Official Khronos documentation consulted during this evidence task:
`docs.vulkan.org/refpages/latest/refpages/source/vkCmdDispatchIndirect.html`
and `docs.vulkan.org/spec/latest/chapters/synchronization.html`.
The rendered reference pages returned403 in this environment. Their maintained
primary sources were consulted instead: `KhronosGroup/Vulkan-Docs`, branch`main`,
`chapters/dispatch.adoc`, `chapters/synchronization.adoc`, and
`chapters/commonvalidity/draw_dispatch_indirect_common.adoc`. The private raw
cache is `target/selected-joins/vulkan/`; this project-scoped note remains within
the task's allowed file boundary. This is a short normalized source note, not a
device-validation result.

* Indirect dispatch consumes a `VkDispatchIndirectCommand` at a byte offset.
  Buffer usage must include `VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT`
  (VUID-vkCmdDispatchIndirect-buffer-02709); offset must be4-byte aligned
  (VUID-vkCmdDispatchIndirect-offset-02710). These are native requirements,
  separate from the title's32-byte slot stride.
* The argument producer's shader writes require availability/visibility for
  indirect-command reads, not only an execution/label dependency. For dispatch
  arguments, the destination access is `VK_ACCESS_2_INDIRECT_COMMAND_READ_BIT`
  at `VK_PIPELINE_STAGE_2_DRAW_INDIRECT_BIT`. Separately synchronize the selected
  compute shader's storage reads of classification data.
* Same-queue barriers do not replace a real cross-queue dependency. Resource
  views, descriptor contents and allocations must outlive actual consumers.

GPU/shadow implementation briefs must load `vulkan-encyclopedia`, check actual
owner usage/format/range/device features, and consult the official current
reference for concrete command construction. No Vulkan API code was installed
or executed by this task.
