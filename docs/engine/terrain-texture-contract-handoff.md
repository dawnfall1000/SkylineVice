# Terrain texture contract handoff

Research for `t_46d57add` → `t_68821c25` / `t_8ba82ec7` (2026-12-10).

## Decision: no mock-terrain adapter can currently be specified

There is **no mock world, mock terrain texture-reference schema, `set_world` entry point, or independent asset loader** in the inspected sources. Do not invent one. The project owner's comment on `t_c4499361` explicitly rejects a mock world. Recon §§0/7 and the renderer interface agree: the title supplies live engine records at the game-core/native-renderer boundary. Consequently there are no representative **mock terrain** asset names/paths to list. Real terrain references below are not evidence of such a schema, nor proof that a terrain material draw uses the streamed resolver.

This completes contract research, **not** implementation or texture-resolution acceptance. Downstream implementation needs a corrected native terrain/job-72 brief with a recovered producer/consumer connection. Re-decomposing the mock premise does not supply that information.

## Source pins and upstream handoffs

These sources are on upstream branches, not necessarily in a downstream worktree based on main:

| Source | Inspected commit / location | Relevant finding |
|---|---|---|
| Recon `t_c1fa884f` | `wt/t_c1fa884f` `767e93f7`, `docs/ingame-recon.md` §§0,6,7 | engine records only; B7 streamed textures, B8 terrain VT |
| Renderer core `t_13332477` | completion notes captured on `t_c4499361`; core branch head `5a61076c` | existing device/window/frame owner; validation support, no mock scene |
| World-input/renderer `t_e3ff938e` | `wt/t_e3ff938e` `91105b38`, `docs/engine/renderer-world-interface.md`:4–6,51–62,98–100,121–132 | live material/geometry entry cuts; no world setter; terrain job 72 incomplete |
| Camera `t_955b2f33` | `wt/t_955b2f33` `9dbf4a23`, `docs/howto/camera-and-controls.md` | title camera/input retained, native matrix publication; no free-fly setter |
| Assets `t_7431bf82` | `wt/t_7431bf82` `87307702`, `docs/engine/ps5-streamed-texture-assets.md` | existing streamed texture registry/resolver and checkerboards, not a standalone loader |

Research worktree base is `461e7a9d`. Search of its `crates/` and of upstream renderer `crates/` found no `MockWorld`, `mock_world`, `set_world`, or `mock terrain`. The base also lacks `streamed_binding`, `PLACEHOLDER_OWNER` and `placeholder_counts`; the upstream asset implementation must be integrated by the owner before relying on those APIs. Do not duplicate it to make an old branch compile. Upstream notes report build/tests and earlier boots, but do **not** establish a successful textured world/terrain draw; this research ran none.

## Actual inputs and representative terrain references

All numeric locations here are retail ELF VAs; use existing `sv_core::sym!` symbols/resolution and the relevant image mapping, not new hardcoded runtime addresses.

* `crates/skylinevice-arena-host/src/sched/native_terrain_vt.rs`: `UpdateTerrainVirtualTextureState` `0354A0F0` (game-core job 33) supplies existing texture-family resources. `BC_CELLS = 0C36BA08/10/18` are three terrain atlas roots; `FEEDBACK_VIEW = 0C36BA48` is the R32_UINT 240×135 feedback view. These are native VT resources, **not filesystem texture references or sampled albedo names**. Stages P+C/nonempty feedback remain incomplete in this source.
* `.../sched/startup_row181_terrain_consumers.rs`: `DEFAULTS` uses `RetailDefaultBlackOpaque2dSlot`, `RetailDefaultMidRedGreenBlueOne2dSlot`, `RetailDefaultTransparentBlack2dSlot`. `shell_recipe(image, shell, pass)` returns the existing `ShellRecipe { atlas, alias, defaults }`. It reads each backing's sampled-view pointer at `+0x28` and resolves it with `sampled`/`tex::resolve_view`. These intentional defaults are **not** the missing-texture checkerboard and should not be relabeled as asset failures.
* `crates/sv-prim/src/startup_streamed_texture.rs`: hook `skylinevice_streamed_texture_view` at `0133FEE0` consumes a live backing and request. Backing: data at `+0x18`, sampled-view pointer at `+0x28` (normally points to embedded record at backing `+0x60`), description at `+0x38`; request `+0x14` supplies dropped mip count. The consumer's reference is that **view-record address**, not the backing, data pointer, asset path, or a new handle.
* Streamed examples from upstream evidence: 512×512 fmt `0x48`, eight mips, tile 5, `0xB000` bytes (one top level absent, dropped count 3); 512×256 fmt `0x62`, seven mips, tile 5, `0x4000` bytes (two top levels absent, dropped count 3). They demonstrate resident texture shapes, **not identified terrain materials**.
* Real material entry `002EBB00` uses binding set: effect `+0`, constant sources `+8`, textures `+16`, optional prebuilt constants `+48`; see `native_geometry/material_bind.rs` and renderer-world-interface. The per-terrain material/sample-slot linkage is not recovered by this research.

## Callable interface: reuse the existing resolver, not a new representation

Supported consumer API (upstream asset source):

```rust
sv_prim::startup_reader_chokes::resolve_binding(
    image: usize,   // live title image identity/base, not a VkImage
    record: usize,  // live engine view record
) -> anyhow::Result<Option<sv_prim::startup_reader_chokes::NativeBinding>>
```

This is the callable interface to use once a real terrain producer is identified. No new adapter export, fake terrain struct, pathname loader, or material-handle format is warranted yet. `Ok(Some(...))` is native resolution; `Ok(None)` means stock/unclaimed view, **not guaranteed placeholder success**; `Err` is an unresolved/invalid native operation and must not be silently converted to success.

`startup_reader_chokes.rs`: `NativeBinding` at 231, `owners::probe` streamed arm at 394–411, `resolve_binding` at 537. It delegates to `startup_prim_texfamily::streamed_binding(image, record)` (970), which returns `StreamedBinding { view, format, image: Arc<NativeImage>, range, placeholder }`. Direct consumers should continue through the shared resolver to preserve other native owners and precedence.

Renderer-compatible sampled output is the existing `NativeBinding::Image`: `role: ImageRole::Sampled`, native Vulkan `image/view`, **actual view format**, extent, usage, resident subresource range, `clear: None`, and `lease`. Streamed owner labels are `streamed-texture` and `placeholder-texture`. Preserve sampler/FXDB material layout, resource transition tracking, and recording retention in the existing renderer consumer; this lookup does not select a terrain shader, sampler, material, UVs, or descriptor slot, and supplies no independent image-layout promise. Do not substitute an attachment-only view or claim all mips are resident.

## Fallback and diagnostics

Existing placeholder creation is at the streamed upload hook, **never while binding within a recording**. `ensure_placeholder` is crate-private; do not make a competing bind-time uploader. Checkerboard is opaque magenta/black, 16×16, four-texel cells, RGBA8, one mip, shape-matched 2D/2D-array/cube/3D. Unsupported 1D, multisampled and cube-array shapes have no such guarantee. Unknown/unregistered records also do not automatically get a fallback.

`StreamedBinding.placeholder` identifies fallback internally; shared `NativeBinding` exposes owner `placeholder-texture`. `placeholder_counts()` tracks distinct fallback assets, fallback binds, real binds. `streamed_binding` logs `SkylineVice PLACEHOLDER:` once per backing (up to 256 lines, then counted): backing address, engine format/kind, dimensions/mips, reason and checkerboard shape. Unsupported layout/format/residency is covered; there is no filename lookup or proven asset-name association. **Affected terrain reference/material/slot is not included in that generic log.** A corrected adapter may add context only from its verified caller (view record plus real terrain/material/slot identity); do not fabricate an asset name or imply current logging meets that absent contract.

## Shared ownership and release

* Input engine records are borrowed; adapter must not free title memory, mutate descriptors, or retire the registry on a per-material release.
* Returned Vulkan handles are non-owning values. Returned `lease: Arc<dyn Send + Sync>` (or direct `Arc<NativeImage>`) is an owned **shared lifetime lease**, not exclusive resource ownership. Retain the binding/clone the lease for each recording using it.
* `startup_reader_chokes::Recording::retain` (559–560) hands leases to `FrameCommands::retain` until the recording fence completes. A CPU lookup's scope ending is not GPU completion. Drop local clones normally; frame owner drops retained clones after completion. Never manually destroy/free shared image, view, memory or sampler.
* Registry owner retires backing via `startup_prim_texfamily::retire_backing(image, backing)` (1587; engine destructor cuts `002F2630`/`002F2490`). It removes streamed view/state registrations. Native objects die on last Arc; same-description updates reuse backing images. Do not permanently cache raw view-record-address lookups across retirement/reuse.
* Shared checkerboards outlive individual backing retirement. Title/device teardown owns `retire_all(image)` / `retire_device()` (1733/1760), after outstanding GPU work/leases are handled by existing lifecycle. Adapter teardown only drops its own bindings/leases, never calls these global retirement APIs.

## Focused checks to reuse (not run by this research)

Existing inline `#[cfg(test)]` modules, rather than a new loader fixture:

* `startup_streamed_texture.rs`: `view_registration_follows_the_backing_lifecycle`, `registry_lifecycle_create_upload_release`, reduced-chain/ambiguity cases and `view_range_follows_resident_and_uploaded_levels`.
* `startup_prim_texfamily.rs::placeholder_tests`: `checkerboard_is_opaque_magenta_and_black_in_cells`, `placeholder_descriptions_match_their_view_shape`; GPU test `placeholder_images_and_views_create_without_validation_messages` is gated by `fixture-support`.
* Proposed orchestrator commands, one Cargo filter per invocation: `cargo test --release --locked -p sv-prim --lib streamed`, then `... --lib placeholder`. Real-image success and placeholder binding/lease verification need the existing GPU fixture or a real recorded draw; registry-only tests are not proof of shader compatibility or terrain integration. Do not fabricate Vulkan handles as a substitute.
* For any corrected terrain connection: verify real vs placeholder owner/role/format/range/lease, unsupported/unclaimed distinction, contextual terrain diagnostics, shared leases surviving registry retirement until recording completion, and lookup invalidation on record reuse. GPU checks/boot belong to the orchestrator; close boundary coverage before normal title validation with pictures.

## Missing prerequisites for implementation acceptance

1. Approved native terrain/job-72 scope in place of the explicitly rejected mock-world requirement.
2. Exact live terrain material/texture-view producer, consuming pass/slot, and safe caller/lifetime (including virtual-texture versus ordinary streamed-sampled distinction).
3. Evidence of the **missing** connection to the existing resolver; generic streamed resolution/fallback already exists upstream. The private terrain `sampled` helper alone is not proof of a bug or permission to replace it indiscriminately.
4. A real missing-asset identity/terrain-reference diagnostic mapping if stronger context than backing/view identity is required.
5. Upstream integration into the implementation base and a focused real binding fixture/consumer path. No mock terrain success case or completed terrain draw can honestly be handed off today.

No world-input entry point, shared loop, runtime code, new loader or asset representation was changed by this task.
