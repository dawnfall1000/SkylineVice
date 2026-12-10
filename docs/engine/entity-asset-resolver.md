# Entity asset resolver handoff (t_258a1bad)

## Implementation base and source contracts

The task worktree was fast-forwarded from main `461e7a9d` to the actual renderer implementation
`91105b38` (`wt/t_e3ff938e`). Integrate the resolver commit on that base, or cherry-pick only its
three source files and this document onto a tree containing that upstream implementation.
Do not treat the inherited renderer work as newly implemented or verified by this task.

Read before implementation:
- `wt/t_c1fa884f:docs/ingame-recon.md`, especially §§0, 6, 7: no independent mock-world interface.
- `docs/engine/renderer-world-interface.md`: Geometry items and Material bindings.
- `docs/engine/ps5-streamed-texture-assets.md`: loader reuse, placeholders, lifetime, no mesh loader.
- `docs/howto/camera-and-controls.md`: title-owned camera; no independent transforms.
- Completion handoffs on t_c4499361 for renderer core t_13332477, camera t_955b2f33,
  assets t_7431bf82 and real world-input/renderer entry t_e3ff938e.

There is no filename/hash-to-mesh native loader or mock entity schema. The callable helper takes
**the already documented engine references**, without adding a replacement scene contract:
geometry item `+0x08` vertex root / `+0x10` index root, and material sampled view record addresses.
Representative test references are synthetic registry keys, not a standalone world or a claim that
arbitrary numeric addresses are valid live title objects.

## Callable API

`sv_prim::entity_assets::EntityAssetResolver` in separate `crates/sv-prim/src/entity_assets.rs`.

```rust
use sv_prim::entity_assets::{EntityAssetResolver, log_diagnostic};
let mut resolver = EntityAssetResolver::new(); // once per title preparation owner
let vertex = resolver.resolve_mesh_root(image, vertex_root, &mut log_diagnostic)?;
let index = resolver.resolve_mesh_root(image, index_root, &mut log_diagnostic)?;
let texture = resolver.resolve_texture(image, sampled_view_record, &mut log_diagnostic)?;
// Feed these leases/ranges to existing geometry/material consumers, not a new loop.
```

- `resolve_mesh_root -> anyhow::Result<Option<startup_prim_rawview::RootBacking>>` calls the
  existing shared `resolve_root`; its buffer/base/size/generation/lease are returned unchanged.
- `resolve_texture -> Result<Option<startup_prim_texfamily::StreamedBinding>>` calls the same
  streamed resolver implementation, using a quiet diagnostic branch. It returns the existing
  resident image/view/range or loader-created, shape-correct magenta/black checkerboard. Regular
  texfamily `Role::Sampled` views are also accepted via `resolve_view_with_format`.
- `StreamedBinding` now has `placeholder_reason: Option<Arc<str>>`, carrying the loader's own
  failure reason (or `no resident uploaded level`). Real bindings have `None`.
- A null root/view is an absent/optional reference: `Ok(None)`, no diagnostic. Non-null unresolved
  roots return `None` with a bounded unavailable event; no upstream mesh placeholder exists.
- Non-sampled views return `None` with a distinct non-sampled diagnostic; unsupported/unregistered
  sampled views without an upstream placeholder remain `None`. Loader errors propagate as `Err`;
  the helper does not turn them into fake success or log them per frame.
- An alternate event sink can inspect `Diagnostic::Failure { asset, reason, placeholder }` or
  `SuppressionStarted`. Use `log_diagnostic` or equivalent to preserve visible diagnostics.
  Do NOT additionally log each returned placeholder on each frame.

## Caching, bounds and suppression

**The loader registries are the resource cache.** The helper intentionally owns zero positive or
negative resource lookup entries. Each preparation queries the current owner rather than retaining
an obsolete buffer generation, residency view, missing result or image lease. Repeated preparation
uses the same loader-owned image/buffer; there is no asset read/decode, mesh upload or static-buffer
rebuild in the helper. Upstream `streamed_sampled_view` may lazily create and cache its image view
on first use or residency change; view lifetime remains upstream. This is not a new static buffer.

Helper state is one diagnostic ledger with at most **256** keys. Each stores the exact engine
identity `(image, record, MeshRoot|TextureView)` plus exact reason bytes (up to **192** UTF-8 bytes)
and byte length. No truncated strings or probabilistic hashes. At most 256 individual failure
messages and one final suppression notice are delivered per explicit diagnostic epoch.

- Repeated `(asset, reason)` emits nothing, including after a recovery then the same failure.
- Reasons or asset identity changes may emit a fresh event while space remains.
- **No eviction.** The first untracked failure after capacity triggers one final notice; a sticky
  saturation flag suppresses *all* later events, including failures never remembered. Thus a
  scene with more failures than capacity cannot cycle an LRU into per-frame logs.
- An oversized reason emits its full borrowed failure explanation once (if message budget remains),
  then the final notice and the same sticky suppression. It is never retained. This deliberately
  sacrifices subsequent diagnostic coverage rather than unbounded memory or false exact matching.
- Fixed-size counters use saturation for repeated suppressed occurrences. `diagnostic_stats()`
  reports remembered count, individual failure events, suppressed occurrences and saturation.
- `new()` preallocates 256 fixed-size keys. Cleanup can free this storage; reuse regrows it only
  up to the same entry bound. No entity list, texture list or loader error strings are retained.
- Address reuse within a title epoch conservatively suppresses an identical failure at that address;
  diagnostics are not lifetime-generation identity. Reset for a new title/device diagnostic epoch,
  not on each resource retirement and never each frame.

The quiet streamed lookup does not emit legacy placeholder logs **or grow the legacy
`placeholder_logged` set**. It still updates upstream bind counters. Upstream `placeholder_counts`
"distinct textures" accounting belongs to legacy logged calls, not the helper's quiet path; use
helper stats for its diagnostics. Legacy resolver behavior for existing consumers is otherwise
unchanged. This task does not claim to bound all state in the existing loader.

## Cleanup and ownership

`reset()` clears only the helper diagnostic keys/counters and restarts its reporting epoch.
`cleanup()` does the same and releases the helper ledger allocation. Both allow subsequent reuse;
Drop releases only helper-owned bytes. Neither calls loader `retire_backing`, `retire_all`,
`retire_device`, destroys Vulkan resources, unregisters roots, or invalidates shared resources.

Returned `RootBacking.lease` and `StreamedBinding.image` are caller-owned shared leases. Keep them
through GPU completion (`FrameCommands::retain`) before dropping them. A raw VkBuffer/VkImageView
alone does not retain its backing. Reset/cleanup does not affect outstanding returned leases or
the upstream registries. No transforms, camera, world-input entry point, render loop, save loading
or title startup hooks were changed or connected by this task.

## Verification / validation worker instructions

Implementation check: private `CARGO_TARGET_DIR=<task-worktree>/target`,
`cargo check --locked -p sv-prim --tests`. This compiles the helper and tests without running any
tests, GPU fixtures, windows or title (project worker policy). `git diff --check` is also required.
No title rendering/integration, screenshot or GPU validation is claimed here.

Tests authored in `entity_assets.rs` cover exact identity/reason dedup, 20 repeated preparations of
1024 failing references against 256-key capacity, one final saturation notice, oversized strings,
cleanup/reset/reuse, and direct reuse of an upstream mock root owner's Arc lease and new generation.
The mock uses null Vulkan handles and never submits GPU work; it tests lookup identity, not drawing.

Validation worker should run:

```sh
CARGO_TARGET_DIR=<private-validation-target> cargo test --locked -p sv-prim --lib entity_assets
```

Add/use the existing `fixture-support` real-device conventions for texture tests (see
`startup_prim_texfamily::placeholder_tests` and `test_device`): register a unique streamed view,
install a loader-owned placeholder once, then compare helper result image Arc/view/range and
reason to `streamed_binding`. Repeat beyond ledger capacity; verify the quiet path leaves
`placeholder_logged` unchanged and no additional images/uploads are created. Test regular sampled
views, missing/unregistered views, role mismatch, residency recovery, and that cleanup leaves both
loader registrations and external leases alive. GPU fixtures are the validator/integrator's job,
not run by this implementation worker. The upstream fixture checks placeholder shape/image
creation but alone does not establish a textured retail draw.

Unsupported: asset-by-name requests, a fallback cube for missing mesh roots, meshlet selection or
geometry preparation, materials from other registries not covered by texfamily, 1D/MSAA/cube-array
fallbacks not provided upstream, and any claim of a navigable rendered world. These are not silently
converted to fake resources. The helper is an asset-resolution component for existing engine
records, not a complete entity-preparation or world renderer.
