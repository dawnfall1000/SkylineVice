# Official Vulkan references consulted

Normalized reference notes for this task, kept inside the authorized post diagnosis directory rather than changing the shared encyclopedia cache. No Vulkan workload was run. Consulted 2026-12-11. The HTML endpoints returned403 and the configured web_extract backend cannot extract pages. These notes were checked against the official KhronosGroup/Vulkan-Docs main-branch AsciiDoc sources instead; exact source hashes are in spec-source-receipt.json.

## Synchronization and Cache Control
Source: https://docs.vulkan.org/spec/latest/chapters/synchronization.html
Relevant sections: Execution and Memory Dependencies; Image Layout Transitions; Pipeline Barriers; Queue Family Ownership Transfer.
Application-visible ordering must be represented by dependencies scoped to the actual operations. Execution ordering and memory visibility are separate obligations; a write followed by a read requires availability/visibility, whereas an earlier read before overwrite needs execution ordering. Cross-queue accesses require the appropriate synchronization; ownership transfer depends on sharing mode. The proposed post interface therefore exports actual accesses and command-segment completion rather than treating title parity or CPU call return as completion.

## VkRenderingAttachmentInfo
Source: https://docs.vulkan.org/refpages/latest/refpages/source/VkRenderingAttachmentInfo.html
Members imageView/imageLayout identify the rendering attachment; loadOp/storeOp govern attachment contents in the render area. This supports preserving the existing compositor's LOAD/STORE semantics; it does not supply synchronization between independent native scopes or prove that a newly allocated overlay has initialized untouched pixels.

## vkDestroyImage
Source: https://docs.vulkan.org/refpages/latest/refpages/source/vkDestroyImage.html
VUID-vkDestroyImage-image-01000 requires completion of submitted references, including those through image views, before destruction. Post owner CPU withdrawal and native storage retirement are consequently distinct events; the proposed lifetime contract retains backing/view leases through real native completion.
