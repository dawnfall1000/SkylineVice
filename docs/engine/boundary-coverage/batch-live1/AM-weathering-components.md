# Brief AM: Weathering CS3145/3146 lower and bind by the bound views' component signature

## Diagnosis (director, live3g/live3i)
MV-06 weathering classifier CS 5-3146 refused at frame ~118: bindings 4 (B200) and 5 (B199) — the two "mask" slots — and binding 9 (B447, declared Float) were all bound to the same texfamily image `R8G8B8A8_UINT` (engine format 0x1E = DXGI R8G8B8A8_UINT).

Stock (`RunRetailWeatheringFrameDriver_Candidate` 0633B760, lines 214..243 of the Zword pseudo-C): when the weathering mask textures `[0B3F53F0]` / `[0B3F53F8]` are null, both mask semantics (`0B3F4F6C`, `0B3F4F6E`) bind `[0BF0F0F8]` instead. `0BF0F0F8` is the dictionary texture hash `0x6B2ECD83`, looked up by `RetailRendererColdInit` 064B0F40 (case 0x20, lines 125..190). It is a genuine R8G8B8A8_UINT texture. So the title binds an RGBA8_UINT image where the mask is usually R16_UINT, and (B447) where the shader samples Float components. On RDNA the VGPR result is the raw descriptor-format value; the ISA-to-SPIR-V lowering keeps registers as raw bits, so lowering that binding with the bound view's component type is the bit-exact equivalent.

Two refusals are ours, not the title's:
1. `startup_weathering_compute.rs::validate_view` requires exactly `WEATHERING_MASK_FORMAT` (R16_UINT) for Uint sampled bindings.
2. The weathering pipeline is lowered once with static comp hints (`startup_weathering_recipes.rs:124..128`), so a Float-declared binding cannot take a UINT view (format-07753 component mismatch).

## Change (worktree `G:/sv-wt/AM-weathering`, branch `w/AM-weathering` from `integ/live1`)
1. Use the AA3b dynamic component signature on the weathering stages exactly as the other owners do (`prim/startup_sv_binder.rs`: `component_signature`, lower the variant with that `CompSignature`, `specialize`, then `check_components`): compute it from the resolved bound views before recording; key the weathering pipeline cache (`startup_full_effect_mount::startup_weathering_pipeline::compute`) by (recipe, CompSignature); the default signature keeps today's pipeline (prewarm unchanged).
2. Replace the R16_UINT-only mask check with: colour aspect and a UINT/SINT component type that matches the lowered binding after specialisation (the check_components result is the rule). Keep the R32_UINT atomic, depth/aspect, single-sample 2D and storage-mip checks unchanged.
3. Keep the static `comp_hints` for the default (R16_UINT masks) as the base variant.
4. Tests: signature from an RGBA8_UINT view on B199/B200/B447 yields a Uint variant and passes `check_components`; a Float view on a Uint mask still refuses; default views keep the base pipeline key.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only, no stash, stop and report if the diagnosis is wrong); Vulkan per `.Vulkan-Encyclopedia` (VUID-vkCmdDispatch-format-07753); touch `crates/*/src/lib.rs` before checking.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- weathering startup_sv_binder`; boot: no `Weathering CS 5-3146 validated` refusal; `component variant` log line for CS3146.
