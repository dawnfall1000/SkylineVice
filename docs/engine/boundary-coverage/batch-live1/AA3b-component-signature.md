# Brief AA3b: component-type signature for lowered programs (director decision on AA3's stop report)

AA3's report holds (15 `format-07753` errors in four families: sampled R16_UINT dispatch b9 after CS2312/2319 meshlet material compute; sampled R16_UINT model mesh draws b11 `standard_uber_4lyr_dpm_dfm_dm_hbb` pass 9 stage 5142; storage R8_UINT MV-08 proxy b14; uniform texel buffer R16_UINT 063798F0 caster mesh b7/b4). `sv-shader` already supports Uint/Sint declarations and result conversion; the gap is that programs are lowered and cached before the bound formats are known.

## Decision: Option A (dynamic), with a shared refusal

Material textures and buffers vary per draw, so static per-path hints cannot be correct in general.

1. **Shared helper** (in the shared binder `prim/startup_sv_binder.rs`, used by `check_native`): `format_component(vk::Format) -> Comp` (Float/Uint/Sint, from `vk_formats`) and a per-draw check of every image / texel-buffer binding's declared component against the bound view's format. A mismatch is refused by name for that draw (never submitted), with the resource path, binding, declared and bound types.
2. **Component signature** in program keys: owners compute, from the native views resolved for the draw/dispatch, a compact signature `[(resource path, Comp)]` for the bindings whose bound type is not Float, pass it as `ReflectOptions::comp_hints` (sampled/texel) / `storage_formats` (storage images, existing contract) to the lowering, and include it in the program key and the pipeline key. Programs for a new signature are lowered lazily (first use) and cached; prewarm keeps the all-Float signature.
3. Apply to the four owners in the log: `meshlet_capture.rs` (CS2312/2319 path), `mesh_route` / `mesh_draw::lower_mesh_variant`, the MV-08 proxy owner, and the 063798F0 caster mesh path (`caster_*` / `depth_lists`). Other owners get the shared refusal (1) automatically through `check_native`.

Worktree: `G:/sv-wt/AA3-comptype` (`w/AA3-comptype`, rebase onto `integ/live1`). Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; read the real `cargo check --release -p sv-shader -p skylinevice-arena-host --tests` exit codes; touch `crates/*/src/lib.rs` first. GPU-free shader tools allowed (reflect_probe, spirv-val).

Verify: `cargo test --release -p sv-shader --lib` and `cargo test --release -p skylinevice-arena-host --lib -- startup_sv_binder mesh_draw meshlet_capture` plus: helper mapping table; mismatch refusal; key differs per signature; a UINT-bound sampled image lowers to a Uint image type that passes spirv-val.
