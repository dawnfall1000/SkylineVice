# Consulted native API/cache basis

Official Vulkan documentation was read from the existing normalized authoritative cache, then copied into this task's private .Vulkan-Encyclopedia cache without modifying the shared cache:

* synchronization.md:265–271 — WAR needs execution ordering; RAW/WAW also need appropriate memory availability/visibility. Feedback bound_read must establish writer→consumer RAW, not merely remember a reader for a later overwrite barrier.
* resources.md:1173–1186 — vkDestroyBuffer/00922 requires all submitted references (including via views) complete before destruction. Existing FrameCommands retention holds real native buffer leases; CPU bank withdrawal is not GPU completion.
* formats.md:712,1018–1026 — distinguish R8_UNORM, RGBA16 SFLOAT, R32_UINT and RGBA32 SFLOAT meanings; existing vk_formats maps engine formats. A sampled alias is not automatically a storage-capable view. Exact effective usage stays in ImageFacts.
* clears.md, Filling/Updating Buffers —16B fill/update ranges obey four-byte alignment, TRANSFER_DST usage and outside-render-pass requirements. vkCmdUpdateBuffer copies its16B source payload into command memory at recording time, so the stack array need not survive execution; destination buffer MUST survive.

Current official documentation search also returned the Clear Commands and Synchronization chapters. Direct HTML fetches of the two command reference pages failed403; no successful live fetch is fabricated. Existing official cache, plus the official search excerpts, supplied the actual semantics used.

Authoritative source URLs:
`https://docs.vulkan.org/spec/latest/chapters/synchronization.html`
`https://docs.vulkan.org/spec/latest/chapters/resources.html`
`https://docs.vulkan.org/spec/latest/chapters/formats.html`
`https://docs.vulkan.org/spec/latest/chapters/clears.html`

Copied cache SHA256:
* synchronization a42047cd5bc82a4ba906df3880cff2d1e643f06a13642f3e3fd2e7787c10f1bf
* resources 6933d723564d7b0dff01c2523a2e1194f379a5b2757f8183c01f3ceb25130570
* formats dab1605e9f2012ccde614eb0318bee668d298d813fcbc38d5ffbce867ad801ba
* clears 437ecb38cb246010cd9b8f35e7581af5c83a0b94f2bbda5ba8c3b336f222bbe1

Available project API documentation/source inspected: sv-frame/startup_frame_commands.rs (full FrameGeneration identity, retain, accepted-prefix retention/status/abort), sv-prim/startup_reader_chokes.rs (atomic leased NativeBinding, existing image tracker, Recording retain), bind_tables/ring.rs (immutable slice lease, noncoherent flush and retirement), vk_buffers.rs (shared native allocation), vk_targets.rs (image/view owners), startup_taa2.rs / startup_avg_luminance.rs / startup_luminance_resources.rs (actual mounted effects, semantics, root owner route), and the previous compute checkpoint's admitted-resource/dispatch API.

Project policy, not a Vulkan-spec claim: mode5→native6 selects TAA2U engine producers, never emulates PSSR; zero-first-use image policy must carry actual initialized-range receipts, not an UNDEFINED/layout transition. This task has not executed a driver operation or validated these recorders on GPU.
