# Compute image-view preparation

- Carry full backing mip/layer counts separately from the view range. Never size a tracker from the maximum bound-view endpoint: unseen higher subresources still exist, and later full-image transitions need their old layouts.
- Keep descriptor imageLayout distinct from access semantics. A sampled descriptor in GENERAL still requires SHADER_SAMPLED_READ and sampled first-read initialization, not storage classification.
- Partition simultaneous views by exact aspect/mip/layer boundaries and union only actual accesses on each intersection. One descriptor has one layout across its whole view; propagate GENERAL through overlapping view components, not every view sharing VkImage.
- Preserve initialized-content coverage per aspect independently from coupled depth/stencil layout state. Without separateDepthStencilLayouts, VkImageMemoryBarrier2 image-03320 requires both aspects for a layout transition, but a depth-only clear must not mark stencil contents initialized.
- Clear only undefined sampled subresource runs. A tracked write to another mip/layer does not initialize the requested read, and a first-use clear must not erase previously written siblings.
- Snapshot queued creation clear/format metadata without draining the whole backing when initializing one view. Retain the description for later untouched ranges after a partial writer makes the queue drop the image. Choose a sampled source's initialization metadata for an overlap even if its storage descriptor was listed first.
- Check the official synchronization, descriptorsets and clears chapters plus commonvalidity/image_layout_transition_common.adoc. If docs.vulkan.org refuses retrieval, the KhronosGroup/Vulkan-Docs source is an authoritative alternative; cache its provenance, not a purported copy of the refused page.
- Per-dispatch preparation does not prove that simultaneous sampled/storage aliasing has safe intra-dispatch shader ordering.
