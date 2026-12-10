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

## Independent validation (t_5de1296d)

Validated on the exact parent `50d9197e` (which includes upstream renderer `91105b38`),
in the private `wt/t_5de1296d` worktree. No production resolver behavior was changed by
validation: the changes add test modules and these integration notes only.

### Reproduction and executed results

Run on Windows x86-64/MSVC, from the integrated repository root, with a private target:

```bash
export CARGO_TARGET_DIR="$PWD/target"
export CARGO_BUILD_JOBS=1 CMAKE_BUILD_PARALLEL_LEVEL=1
export VK_ADD_LAYER_PATH='D:/VulkanSDK/1.4.363.1/Bin' # use the installed SDK path
cargo test --locked -p sv-prim --lib entity_assets -- --test-threads=1
cargo test --locked -p sv-prim --lib --features fixture-support entity_assets -- --nocapture --test-threads=1
cargo test --locked -p sv-prim --lib --features fixture-support placeholder_tests -- --nocapture --test-threads=1
git diff --check
```

- CPU helper suite: **9 passed**, no failed/ignored tests.
- Helper suite including the new real-device registry fixture: **10 passed** (includes
  those same 9 CPU checks), no failed/ignored tests. Khronos validation active; **zero new
  warnings/errors after device initialization**. Device initialization prints three existing
  loader policy warnings about `GalaxyOverlayVkLayer*` layer names. This is not a claim that
  the entire process output is warning-free; inherited Rust and linker warnings also remain.
- Upstream placeholder regression suite: **3 passed**, no failed/ignored tests; it checks checkerboard bytes,
  supported shape descriptions, real image/view creation and the existing served-cube view.
- First default parallel SDL3 build failed at CMake `generate.stamp`/MSB8066. Re-running the
  same private build with the serial build settings above succeeded; no source workaround,
  shared boot DLL/cache overwrite, or fabricated test output was used.
- Logs in this validation worktree: `target/entity-assets-cpu.log`,
  `target/entity-assets-validation.log`, `target/entity-assets-placeholder-regression.log`.
  They are local receipts, not source dependencies. The committed tests and commands reproduce
  the checks without those files or the retail package.

### What the checks prove

`entity_assets_validation_tests.rs` uses the real public helper and existing
`register_root_resolver` hook with an instrumented owner. Geometry-item `+8` and `+0x10`
references are two independent registry roots, not mock mesh filenames. Repeated preparations
reuse the exact owner Arcs, base/size and generation. The owner double creates its two leases
only at explicit publication; identity assertions and inspection of the helper's lookup-only
call path establish no helper-driven rebuild. The test follows missing -> available -> replaced -> retired
states, and proves old caller leases survive owner replacement without a hidden helper lease.
Other checks cover public missing-root/view paths, cross-kind/image identity separation,
exact UTF-8 byte reasons at the 192-byte boundary, cleanup/reuse allocation bounds, counter
saturation and the parent's oversized-reason/capacity tests.

`entity_assets_texture_tests.rs` follows the existing texfamily child-module/test-device
convention; it uses actual Vulkan images/views and synthetic registry records. It verifies:

- 2D, array, cube and 3D placeholders return the **same upstream image Arc, view, format,
  subresource range, placeholder flag and reason** as the legacy resolver. The array source
  has five layers while its upstream placeholder is the documented one-layer array view;
  placeholder image descriptions alone must not be used to infer the source record shape.
- 1,000 repeated lookups per placeholder shape create no additional image views. A real
  resident backing likewise keeps one cached view and the same image/generation/upload count;
  changing the resident range creates only the expected new upstream view, not a buffer/image.
- Ordinary sampled records resolve; non-sampled records report their distinct failure once.
  Missing records and registered 1D/MSAA/cube-array shapes without upstream fallback return
  `None`, rather than invented resources.
- Invalidated content selects the existing checkerboard, recovery immediately selects the
  real image, and repeating the original failure after recovery does not repeat its diagnostic.
- 20 preparations of 1,024 distinct placeholder references deliver exactly **256 failures
  and one suppression event** through the public helper. The ledger remains at 256 keys,
  suppression stays latched, the legacy `placeholder_logged` set does not grow, the four
  placeholder images and real image views remain unchanged, and an upload callback witness
  records **zero upload requests** from lookup.
- `reset`, `cleanup`, reuse and helper drop leave upstream registrations and returned leases
  alive. Removing the fixture's owner bank leaves caller leases valid; the real image expires
  only when its final caller lease is dropped. Test cleanup removes only its own bank.

The texture fixture installs a process-lifetime upload witness via the existing `OnceLock`
registration convention and asserts that it really owns that callback. Its test wrapper runs
the exact GPU case in an isolated child test process, so the callback cannot contaminate other
fixtures even in an unfiltered suite. The outer helper suite reports 10 tests; its output also
contains the isolated child's one-test result (the same GPU case, not an additional distinct
test). Neither process submits GPU work, creates a window, or runs the title.

### Integration checklist and remaining limits

1. Keep one mutable resolver per preparation owner/diagnostic epoch. Share it across entity
   instances that use the same asset; do not create/reset one per frame or entity. This type
   does not choose locking or thread scheduling for the caller.
2. `image` means the same executable/registry namespace passed to upstream owners, not a
   `VkImage`; `record` means the engine root/view object address, not a filename, model hash,
   entity-instance id, material id, backing pointer in place of `backing+0x60`, or descriptor token.
   These functions do not parse/validate arbitrary memory or discover assets from a world struct.
3. Use `Ok(Some(...))` leases directly. `placeholder=true` is a usable upstream fallback;
   `Ok(None)` is optional when input is zero, otherwise unresolved/unsupported; `Err` is an
   upstream operational failure, not a missing-resource success. Decide draw admission at the
   existing native consumer; a missing mesh does not authorize a fabricated cube or stock GPU path.
4. Retain `RootBacking.lease` and `StreamedBinding.image` through GPU completion even across
   helper cleanup. Only the loader/owner performs retirement. Do not separately destroy views,
   free shared images/buffers, or cache a raw handle without its lease and current generation.
5. Forward only emitted `Diagnostic` events to the logger. `suppressed` counts repeated failure
   occurrences, not distinct assets; `remembered` is keys, not live resources. The dedup key is
   exactly `(image, record, kind, reason bytes)`; the placeholder bool is not another key field.
   The helper does **not** deduplicate propagated `Err`s or unrelated upstream logs; a caller
   must not add per-frame error/placeholder logging and assume this ledger suppresses it.
6. Address/generation reuse affects diagnostics conservatively, not resource lookup. Resource
   resolution is fresh every call. Explicit new title/device diagnostic epochs may reset the
   ledger; ordinary residency changes, successes and frames must not reset it.

Limitations explicitly not checked: archive I/O/decode, actual uploaded texels or sampled pixels
in the new lookup fixture (its residency state is synthetic), real vertex/index GPU-buffer
contents (the owner double has null handles), allocation-error injection/poisoned registries,
concurrent owner retirement races, GPU submission retention in the final consumer, a rendered
retail entity/world, camera motion, transforms, save loading, shared-loop integration, or a soak.
The upstream checkerboard byte test verifies the intended placeholder pattern; it is not a
textured title draw. No unsupported mock-world schema was introduced to claim those results.
These are component-level checks; normal-startup rendering still belongs to the integration
worker and its boundary/boot gates.
