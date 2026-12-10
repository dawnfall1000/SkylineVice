# World raster join — observed project contracts

Local implementation observations, not additional Vulkan specification rules.

- The mounted FXDB binder emits owner claims with **original binding number + stage**. SPIR-V relocation uses new set-wide binding numbers; comparing the two namespaces rejects valid inline roots. The bridge tests both stages and a same-number/wrong-stage negative case.
- Geometry allocation generation proves a declaration/root join is current. It does not change immutable Vulkan vertex input when binding/attribute descriptions are identical; putting it in the pipeline shape key causes allocation-driven pipeline growth. Check generation before lookup and bound cache-owned pipeline references.
- Native opaque pass handles can be reused after a readiness publication changes. The existing pass-link cache uses weak readiness identity to replace old entries, rather than pinning retired catalogues or returning old slot layouts for a reused address.
- The current `native_raster` service has no immutable-sampler layout field. The title join therefore materializes equivalent mutable SAMPLER descriptors, writes them explicitly and retains their owning Arc through completion. Global sampler snapshot identity includes image, native device epoch and captured specs.
- Existing texel-view creation uses the startup device; an explicit other-device `DeviceInput` must fail the join rather than silently bind its views.

Official references consulted and cached: `docs/docs.vulkan.org/spec/latest/chapters/descriptorsets.md` (sampler descriptors/lifetimes and push ranges), `fxvertex.md` (vertex format VUID 00623), `pipelines.md` (attachment blend VUID 06062), `shaders.md` (subgroup requirements).

Execution evidence/limitations: `docs/engine/world-raster-bridge.md` and `world-raster-verification.json`. Private `cargo check --lib` and `--tests` passed; authored tests, real title shaders, GPU commands, live list/camera integration and title rendering were **not executed** in this worker phase.
