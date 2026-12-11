# Primary Vulkan references consulted

The rendered docs.vulkan.org pages returned HTTP403 to a direct fetch; the normal
web extractor is search-only in this environment. Authoritative search results were
cross-checked against the actual Khronos Vulkan-Docs source via raw.githubusercontent.com.
Source/cache SHA256 and failed/successful fetch provenance are retained separately in
`spec-source-receipt.json` and `spec-source-success.json`; cached source text is local under
`.Vulkan-Encyclopedia/docs/github.com/KhronosGroup/Vulkan-Docs/main/`.

- Khronos `chapters/features.adoc`, `features-shaderClipDistance`:
  https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/features.adoc
  Enabling a feature is distinct from querying support. Modules with ClipDistance capability
  and reads/writes of that builtin require enabled shaderClipDistance. Static spirv-val does
  not prove a logical device enabled it. The linked native-base implementation task owns this.
- Khronos `chapters/interfaces.adoc`, `interfaces-builtin-variables-clipdistance`:
  https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/interfaces.adoc
  The native output is an explicitly sized float32 array; a negative component clips that
  plane. A disabled source plane retained as a native array hole therefore needs a nonclipping
  positive value. The selected footprint is exactly two components, so has no holes. Upper-only
  packed source-vector layouts remain explicitly unsupported rather than being misrouted.
- Khronos `appendices/VK_KHR_shader_quad_control.adoc`:
  https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/appendices/VK_KHR_shader_quad_control.adoc
  Quad-control provides quad-local derivative/control guarantees, not permission to read
  never-defined source coordinates. Existing lowerer variants emit QuadDerivativesKHR,
  RequireFullQuadsKHR and MaximallyReconvergesKHR (execution-mode spelling in code is
  MAXIMALLY_RECONVERGES_KHR). Both enabled quad-control and maximal-reconvergence contracts
  are checked by the existing Lowered API. This does not resolve source PS27's missing seed.

No numerical equivalence, physical-device feature witness or GPU validation run is claimed.
