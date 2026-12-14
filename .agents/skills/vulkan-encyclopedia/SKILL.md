---
name: vulkan-encyclopedia
description: >-
  Vulkan specification/reference workflow for Vulkan-API-specific questions,
  exact command and structure semantics, valid-usage and VUID lookup,
  synchronization reasoning, pipeline/resource setup, extension/feature
  checks, limits/formats/capabilities review, and code review in a Vulkan API
  context. Use when the request is clearly about Vulkan itself: `Vk*` types,
  `vk*` commands, VUIDs, instance/physical-device/logical-device setup,
  swapchains, queues, command buffers, descriptors, render passes or dynamic
  rendering, pipelines, memory/resources, synchronization, SPIR-V in a Vulkan
  pipeline context, or extension/feature behavior. Do not use for generic
  graphics programming, engine-level rendering design, shader-language-only
  questions, OpenGL, Direct3D, Metal, CUDA, or generic shader authoring
  unless the Vulkan API/spec layer is materially involved.
metadata: {"openclaw":{"emoji":"🌋","homepage":"https://docs.vulkan.org/spec/latest/index.html"}}
---

# Vulkan Encyclopedia

## Overview

Use a docs-first workflow for Vulkan work. Prefer the official Vulkan specification/reference docs at `https://docs.vulkan.org/spec/latest/index.html`, consult cached local copies under `.Vulkan-Encyclopedia/` before re-fetching, and record useful authoritative excerpts plus environment-specific operational learnings so future work gets faster, safer, and more grounded.

This skill is for the **Vulkan API/spec layer**, not for generic rendering theory and not for standalone shader-language questions unless they are being asked in direct service of Vulkan API behavior.

## Workflow

1. **Classify the task**
   - Decide whether the task is a Vulkan API question, specification lookup, code-review task, validation/debugging task, architecture/design task, or live implementation task.
   - Use this skill when the task materially depends on Vulkan API semantics, Vulkan object/command structure, extension/feature behavior, synchronization rules, limits/capabilities/formats, or validation/spec interpretation.
   - Do not use this skill for generic graphics concepts, standalone shader-language work, or engine-level rendering discussion unless the Vulkan API/spec layer is actually in play.

2. **Check local cache first**
   - Use `.Vulkan-Encyclopedia/` as the local knowledge/cache root.
   - Check these locations first when relevant:
     - `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/...`
     - `.Vulkan-Encyclopedia/notes/components/...`
     - `.Vulkan-Encyclopedia/notes/patterns/...`
     - `.Vulkan-Encyclopedia/inventory/...`
   - If a cached page or note already answers the question well enough, use it.

3. **Consult authoritative Vulkan docs before answering or acting**
   - Before answering direct or indirect Vulkan questions that depend on API semantics, exact command/structure rules, feature or extension behavior, synchronization guarantees, limits, valid usage, or version-sensitive details, consult the official Vulkan docs unless the answer is already well-supported by the local cache.
   - Before performing non-trivial Vulkan code review or implementation guidance, consult the relevant docs first when:
     - exact member names, allowed states, or command rules matter
     - synchronization or resource-lifetime behavior is easy to misremember
     - the task involves VUID interpretation, extension/feature enabling, or pipeline/resource correctness
   - If the problem is really about GLSL syntax/qualifiers/stage interfaces rather than Vulkan API semantics, prefer the GLSL skill instead of stretching this one.
   - Do not improvise fragile Vulkan answers from memory when the spec is easy to check.

4. **Cache consulted docs locally**
   - When you consult a Vulkan docs page, save a normalized cache copy under `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/...`.
   - Mirror the official docs path structure as much as practical.
   - Cache only pages actually consulted; do not try to mirror the whole spec eagerly.
   - Use `scripts/cache_doc.py` when appropriate.

5. **Separate authoritative documentation from local observations**
   - Store official-doc-derived material under `.Vulkan-Encyclopedia/docs/...`.
   - Store environment-specific operational knowledge under:
     - `.Vulkan-Encyclopedia/notes/components/`
     - `.Vulkan-Encyclopedia/notes/patterns/`
     - `.Vulkan-Encyclopedia/inventory/`
   - Distinguish clearly between:
     - authoritative documented behavior
     - observed project/environment state
     - inferred best-practice guidance

6. **Record useful local learnings**
   - After useful live work, save durable notes such as:
     - project-specific Vulkan architecture notes
     - recurring validation/debugging patterns
     - extension/feature adoption decisions
     - synchronization/resource-management gotchas
     - safe/unsafe operational boundaries for the codebase or environment
   - Prefer concise durable notes over re-learning the same Vulkan details later.

## Live Work Rules

- Treat spec lookup as the default preflight for non-trivial Vulkan work.
- When a mutable image and its attachment view differ in sRGB encoding, check clear-value conversion against the Clears and Render Pass chapters. Clear through the intended attachment view, and test a fractional RGB value in pixels outside the draw scissor so a mistaken backing-format clear is observable.
- Prefer read/inspect first when entering unfamiliar Vulkan code.
- Treat synchronization, memory/resource lifetime, queue ownership, layout transitions, extension/feature gating, and validation/VUID interpretation as higher-sensitivity areas.
- Do not infer a partially resident texture's source allocation layout from footprint equality: full and reduced thick mip tails can share the same allocation size but have different origins. Require the producer's allocation base level/layout contract; test collisions, not merely wrong-size refusal. A detiler that matches a whole-allocation oracle does not prove which spans are resident.
- Memoize repeated streamed suffix views per immutable image/range, with serialized creation and a finite key domain (for example one suffix per first mip). Resetting an advisory cached handle on residency changes while retaining every created view until image destruction otherwise grows view handles without bound.
- Distinguish accepted command prefixes from an aborted suffix: `FrameCommands::submit_prefix` can retain the same frame-generation identity. Commit access state for accepted prefixes immediately; roll back only never-submitted suffix state, never the whole frame key. Resource proofs must name the actual command segment/dependency, not just a frame counter.
- Validate effective image-view usage (including `VkImageViewUsageCreateInfo`) separately from backing-image usage; storage views also require a proved identity component mapping. A backing with STORAGE usage does not make every view storage-capable.
- For persistent feedback buffers, conservative bind/read-declaration tracking protects a later overwrite (WAR), but does not make previous writes visible to that reader (RAW). Record the writer-to-consumer dependency before dynamic rendering; retaining a lease and remembering a reader are not memory barriers. Use the actual lowered descriptor type for scalar loads (UBO versus SSBO) and verify the allocation usage and recorder admission agree with it.
- For source-pinned descriptor-free shader adapters, keep presence/grouping in native ordinal-plus-one space and subtract only at the proved descriptor fetch. Preserve adjacent numeric components when splitting a mixed load, relocate all original branch targets, and include transform version/fingerprint plus descriptor shape in immutable pipeline identity. A source-proved all-absent case can use a no-array shader specialization; do not bind dummy images or require partially-bound descriptors unless the logical device actually enabled that feature.
- Derive shader-admission snapshots from the final logical-device feature mask after consumer feature callbacks, not the queried physical-device support. Gate ClipDistance by emitted SPIR-V capability 32 across vertex and mesh stages, and preserve the owning-device epoch proof; supporting a feature does not prove it was enabled.
- When uncertainty remains after checking cache + docs, say so and avoid bluffing.
- When answering a question, mention when useful whether the answer comes from cached official docs, a fresh official docs lookup, or live observed project state.

## Opt-in offscreen regression fixtures

- Use the actual resource tracker for uploaded texture layouts and the production draw recorder for descriptor allocation, binding and leases. A private target and minimal offscreen renderer avoid accidental title/CI work.
- Query `VK_EXT_validation_features` on the explicitly enabled validation layer as well as globally; put synchronization validation and a creation-time callback on the instance chain. Keep a separate debug messenger and its callback state alive through device destruction, then assert the recorded errors after instance destruction (see official `VkValidationFeaturesEXT` and Vulkan Initialization).
- For a local Windows SDK, let the runner prepend its validation manifest directory with a process-scoped `VK_ADD_LAYER_PATH`; preserve an explicit caller `VK_LAYER_PATH`. See LunarG's Windows Loader Layer Interface for precedence and elevated-process caveats.

## Prepared raster regression fixtures

- Exercise the production prepared-draw and target-scope recorder in offscreen fixtures; handwritten Vulkan draws can pass while the integrated recorder still mishandles descriptor leases or STORE→LOAD hazards. Draw near geometry before far geometry in separate scopes, assert exact texture quadrants/model edges, then move only the camera constants in a second frame.
- Keep the debug messenger alive through resource and device teardown, inspect collected errors only afterwards, and retain every warning in the evidence. Fail when the validation layer or shader validator is absent. An opt-in test runner must also assert that its exact filtered test ran once; Cargo succeeds when a filter matches zero tests.
- Preserve existing immutable-upload ownership exceptions when adding layout preflight. A registry-backed immutable sampled view may intentionally bypass the mutable image tracker; qualify that path by the same owner/role/usage contract as the production reader, rather than silently clearing or rejecting valid content.
- Carry index-source and primitive-expansion identity into typed draw preparation. A bound IB and a quad-expansion IB are not interchangeable, and an expanded rectangle requires its matching shader variant. Apply an attachment clear only to the first successful draw of a native pass scope.

## Baked hierarchy adapters and ray-query fixtures

- Treat vendor hierarchy carriers as source evidence, never portable serialized Vulkan AS. Join decoded geometry/primitive identities to explicit same-generation engine raster leases; require an explicit geometry permutation and primitive-to-index mapping rather than inferring identity from counts. Preserve sparse source slots, opacity and provenance into the native build/remap interface; keep reference flag bits separate from independently recovered winding.
- Label geometry reconstruction separately from packed-format conversion, and label its primitive-ID namespace. Refuse deformed reconstruction when the existing registry cannot preserve its multi-geometry/opacity remaps; do not silently flatten it to geometry zero.
- An analytic ray oracle over an authored format-compatible hierarchy reference fixture proves only that fixture. Raw GeometryIndex/PrimitiveId checks do not prove the GPU source-remap table; read that table through a consumer before claiming semantic source-ID verification. An empty TLAS after evict does not prove registry withdrawal: assert registry population too.
- When deferring a BLAS rebuild, retain the old BLAS's complete attribute/opacity/source-remap publication and producer leases, not just its AS handle. Test changed revision/count/mapping against a distinct blocker table so wrong-table reads cannot pass accidentally. Invalidate pending cache publication on withdrawal; a later commit must not resurrect an evicted generation.
- Gate injected RT scene collection on negotiated native-device support and actual pass selection before invoking any title reader. Attach leases to the active shared recording before submission; unknown or failed receipt queries are not abort or retirement, and a retain-error path must not later commit without backup ownership.

## Data Root

Use this workspace-local root for cache and notes:

- `.Vulkan-Encyclopedia/`

Expected structure:

- `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/...`
- `.Vulkan-Encyclopedia/notes/components/...`
- `.Vulkan-Encyclopedia/notes/patterns/...`
- `.Vulkan-Encyclopedia/inventory/...`

Use `scripts/init_workspace.py` to create or repair the expected directory structure.

## Note Destinations

- Component-specific observations → `.Vulkan-Encyclopedia/notes/components/<component-name>.md`
- Reusable Vulkan patterns/gotchas → `.Vulkan-Encyclopedia/notes/patterns/<topic>.md`
- Environment-wide architecture/access info → `.Vulkan-Encyclopedia/inventory/*.md`
- Cached official docs → `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/...`

## Secrets / Sensitive Data

- Do not store plaintext credentials, API keys, session tokens, private URLs, recovery codes, or other secrets in the encyclopedia notes/inventory tree.
- If a note needs to mention access details, keep it high-level and redact or omit secret material.
- Treat these workspace notes as operational memory, not as a secrets vault.

## Resources

- `scripts/init_workspace.py` — create or repair the `.Vulkan-Encyclopedia/` directory tree.
- `scripts/cache_doc.py` — fetch and cache a consulted official Vulkan docs page under `.Vulkan-Encyclopedia/docs/...`.
- `references/workflow.md` — detailed operating workflow and evidence-handling rules.
- `references/cache-layout.md` — canonical `.Vulkan-Encyclopedia/` directory structure.
- `references/topic-map.md` — useful Vulkan topic groupings for faster authoritative lookup.
- `references/compute-image-preparation.md` — exact simultaneous views, layout/access separation, backing dimensions and aspect-specific initialization.

## Good Outcomes

- Answer a Vulkan question using cached or freshly checked official docs instead of guesswork.
- Inspect Vulkan code after checking the relevant spec pages and record any new project-specific operational knowledge.
- Build a growing local Vulkan knowledge cache that makes later work faster, safer, and more grounded.
- Turn one-off Vulkan discoveries into durable notes so future work does not rediscover them from scratch.

## Avoid

- Answering Vulkan-specific questions purely from memory when the spec is easy to consult.
- Treating local observed engine/project behavior as if it were guaranteed authoritative Vulkan behavior.
- Dumping large amounts of low-value docs into the workspace without a reason.
- Writing project-specific observations into the official-doc cache tree.
- Making high-confidence claims about synchronization/valid-usage details without checking the spec when exact behavior matters.
