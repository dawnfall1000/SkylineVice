# Native API/lifetime reference basis

Consulted cached official Vulkan chapters in D:/SkylineVice/.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/chapters/:

- synchronization.md:265–271: WAR requires execution ordering; RAW/WAW additionally require memory visibility/dependency scope appropriate to the actual operations.
- resources.md:1183–1186: VUID-vkDestroyBuffer-buffer-00922 requires completion of submitted references, including references via views, before destroying the buffer.

These support the seam’s completion and access-graph requirements, not an installed/tested barrier implementation. Renderer resource owners supply actual usages, layouts, subresources and completion receipts. A state tracker/layout transition is not evidence that required contents were initialized.

Cached official source and native project policy are kept distinct. First-init owner-clear/default-zero is current native resource policy (sv-prim startup_reader_first_init.rs), not recovered original opaque allocator texel data. No outside-scope encyclopedia files were modified.
