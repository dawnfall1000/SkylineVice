# Native ClipDistance feature / admission handoff

Task: t_76e9c8be. Base: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`.
Scope: `sv-vkcore/src/vk_device.rs`; no shader, post recorder, compositor or installer source edited.

## Implemented

- The existing `get_physical_device_features2` query supplies available core features. `negotiate_core_features` preserves the old selection policy and adds `shader_clip_distance(available.shader_clip_distance == vk::TRUE)`.
- Missing support does **not** reject the physical device or unrelated pipelines. It leaves the requested/enabled bit false. No cull-distance feature is requested, and no clip outputs are removed or substituted.
- `DeviceServices::core_features` remains the exact core mask passed to `.enabled_features(&core_features)` and returned only on successful creation.
- The final mask, **after** `DeviceExtras::apply_core_features`, also populates `EnabledShaderFeatures`. New APIs: `shader_clip_distance() -> bool` and `check_clip_distance() -> anyhow::Result<()>`. A supported-but-disabled feature is therefore refused by admission. The existing successful-init shader-feature log includes this bit.
- Existing device/resource epoch and lifetime paths are unchanged. A copied feature snapshot has no independent epoch; consumers must obtain it from the logical device that owns the module and preserve their current epoch/cache validation.

## Required consumer integration (published, NOT applied)

Owners: t_005990f5 (shared lowering / shared shader admission integration) and t_82a5ac51 (selected footage output recorder). The exact base-relative delta is `clip-distance-consumer.patch` beside this receipt. `git apply --check` passes against the coherent tree.

Add to `prim/startup_sv_pixel_binding.rs::check_enabled_features`:

```rust
if lowered.requires_clip_distance() {
    enabled.check_clip_distance()
        .with_context(|| format!("{} requires native clip planes", lowered.key))?;
}
```

This shared helper is already the feature-admission owner. t_82a5ac51 must invoke it for **every selected lowered stage**, including init-member postfx_footage Normal rel0 VS322, before `create_shader_module` or graphics pipeline creation; propagate an absent-feature error as required-output refusal, never Skip or plane stripping. Admission must precede unsafe module/pipeline creation, not merely draw recording, and any cache hit must retain the existing owning-device epoch proof. Do not hardcode a successful ClipDistance feature value in a recorder.

Parent's `Lowered::requires_clip_distance()` must inspect **emitted SPIR-V capability 32** (`self.has_capability(32)`), not VS metadata alone. Existing NGG mesh lowering also emits capability 32. The same guard must cover those stages without imposing a requirement on non-clip stages. The parent owns the accessor and emission; that implementation was not modified or compiled here. Consumer integration must author/retain a capability32 present/absent admission regression, including non-VS stages and a no-capability stage on a clip-disabled device.

Selected VS322's two clip distances and `PA_CL_VS_OUT_CNTL=0x400003` are the supplied diagnosis from t_005990f5, not a new local shader/runtime claim.

## Official Vulkan consultation

The HTML refpages returned HTTP403. Read and privately cached the official Khronos specification source instead:

- https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/features.adoc (`features-shaderClipDistance`): the feature controls both capability declaration and reading/writing the ClipDistance built-in.
- https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/interfaces.adoc (`interfaces-builtin-variables-clipdistance`): VUID-ClipDistance-ClipDistance-04187..04191 govern execution models, Output storage for vertex stages, and a 32-bit floating-point array.
- https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/devsandqueues.adoc (`VkDeviceCreateInfo`): `pEnabledFeatures` selects the core features enabled on the logical device.

Consultation cache: `.Vulkan-Encyclopedia/docs/github.com/KhronosGroup/Vulkan-Docs/main/chapters/` (ignored, not shipped). No Vulkan behavior inferred from physical support alone.

## Verification actually performed

Windows x86_64 MSVC; rustc1.98.1 (`48a229cea`), cargo1.98.1. All compilation output was isolated under this worktree's `target/clip-feature/build`, with no shared target cache or compiler wrapper.

```bash
unset RUSTC_WRAPPER CARGO_BUILD_RUSTC_WRAPPER
cargo check --offline --locked -p sv-vkcore --all-targets \
  --target-dir D:/SkylineVice/.worktrees/post-clip-feature/target/clip-feature/build
cargo build --offline --locked -p sv-vkcore --lib \
  --target-dir D:/SkylineVice/.worktrees/post-clip-feature/target/clip-feature/build
git apply --check crates/sv-vkcore/clip-distance-consumer.patch
git diff --check
```

All exit0. Check completed in8.63s, build in6.10s. Check warnings are outside changed source: existing `unused_mut` at `startup_targets.rs:1315` and `tests/vk_formats_fallback.rs:178`; lib build has no warnings. Raw logs are retained under `target/clip-feature/{cargo-check.log,cargo-build.log}` and in the deliverable archive.

Three new unit tests were authored and type-checked by `--all-targets`, **not executed**:

1. `clip_distance_negotiation_and_admission_follow_core_support`: supported/absent feature matrix, named refusal, cull-distance remains disabled.
2. `clip_distance_admission_uses_final_mask_not_reported_support`: supported-but-disabled final mask, snapshot replacement/non-sticky enabled state, fail-closed default.
3. `clip_distance_absence_preserves_unrelated_feature_negotiation`: depth-clamp/anisotropy/formatless reads and quad/reconvergence remain independent.

Parent/integrator test command (NOT run here):

```bash
cargo test --offline --locked -p sv-vkcore --lib \
  --target-dir <isolated-parent-target> vk_device::tests::clip_distance_ -- --nocapture
```

Require exactly those three matching tests to run. No tests, GPU/window fixtures, Vulkan device enumeration/creation, title boot, selected-frame rendering or runtime hardware-support attestation were performed. Build/check success proves compilation, not a device's ClipDistance support or footage recorder integration.

Independent Reviewer-Claude read-only review: source change PASS; required capability-wide accessor contract clarified above after review. Shared-consumer delta remains unapplied by ownership design.
