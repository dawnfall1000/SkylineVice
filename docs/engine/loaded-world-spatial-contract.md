# Loaded-world spatial continuity and camera lifetime

Task `t_5c2cf570`, based on real renderer source `91105b38` (`wt/t_e3ff938e`).
Status: **partial implementation; not a rendered-savegame completion**. This branch carries a
constant-lifetime fix and focused regression checks, not a second game/world implementation.

## Save and application handoff

The title decodes its own ASAV story save, constructs its world, streams package assets, and
produces camera objects and render-job/draw records. There is no `load(path) -> WorldState` or
mock-backed renderer to connect. The upstream loader receipt (`t_a185022c`, `96b0b9d3`) explicitly
says its deliverable was header/provider verification, not body decoding. Recon is on that branch
at `docs/ingame-recon.md`; real rendering contracts are
[renderer-world-interface.md](renderer-world-interface.md).

Read-only inspection of the supplied manual slot on disk:

- `_SaveData/PPSA38500/SAVEDATASARC0001/SARC0001`, under the shared Kyty run directory;
- 645,008 bytes; SHA-256 `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf`;
- magic ASAV, kind 1, revision 3; story body begins at 0x170.

This inspection does **not** establish a player/camera coordinate, terrain topology or an entity
count. Header floats are not interpreted as positions. No save bytes have been committed or
modified. The story-body camera-field presence is unknown; do not describe it as an absent field.

Application-flow task `t_198ec132` owns save selection/install, startup and transitions. It must
leave the title's loader, scene/model producers, active camera selection and input path running.
The renderer consumes their normal job records at the existing boundary, not a fabricated
WorldState, serialized scene file, direct host frame, or mock fallback. This contract was sent
to that card. This task does not force a game-state byte or invent a saved camera setter.

## Spatial mapping (engine records -> lowered shaders)

| Data | Mapping and ownership |
|---|---|
| Camera selection | Title camera pointer in guest TLS `fs:0 - 0x20`; axis marker byte from `C+0x6CC` to `fs:0 - 0xA40`. Native MainView and opaque-list owners select the title-provided phase/cascade cameras. |
| Transform T | 128 bytes: `C+0x240..0x27F` followed by `C+0x340..0x37F`; FXDB hash `1D970B17`, class 0. No extra transpose, scale or world-axis swap. |
| Projection P | 480 bytes from `camera_constant_blocks`; FXDB hash `07487391`, class 3. Matrix products keep the recovered retail FMA order; see S2b. |
| Packed origin | `C+0x400`: local XYZ floats plus signed i16 XY cells at +0xC/+0xE. P+0xC0 is `(-local.x - 32*cell.x, -local.y - 32*cell.y, -local.z, 1)`. P+0xD0 retains the 16 original bytes. Preserve engine units and order; this is not proof of a metric unit or a decoded save-space coordinate. |
| Clip K | FXDB hash `0AFC9DFB`, class 3. Preserve the stock `enabled & (dirty | ~last)` rule, including zero/unchanged cases and CPU mirror stores. Do not regenerate all planes merely because a camera is activated. |
| Entities | Title model/scene producers supply transforms/constants and draw lists, then the native material/item owners consume them. No second position conversion, hash remap or substitute object placement is added. Real saved entity positions have not yet been measured. |
| Terrain/map | Streamed package assets and engine terrain/VT jobs, not an ASAV heightmap. Native terrain job 72 and the consuming world passes are still unfinished upstream. No synthetic terrain is inserted. |
| Mesh/material identity | Existing engine geometry roots, placement-generation leases, mounted FXDB effect/pass identities and streamed texture backing records. Pass handles remain opaque; root addresses are identities, not host mesh pointers. |
| Clip/depth/window conventions | Existing lowered shaders and native viewport/pipeline mapping own clip-space conversion; opaque reverse-Z state uses GREATER_OR_EQUAL. Resize uses the existing aspect-preserving presenter. Do not add a camera-side second Y/Z, handedness or depth conversion. |

Evidence: [native-renderer-spec/S2b/spec.md](native-renderer-spec/S2b/spec.md),
`startup_output.rs::camera_constant_blocks`, `native_mainview/{camera,job}.rs`,
`native_geometry/opaque_list_jobs.rs`. Original pseudo-C used for dirty semantics:
`target/pseudoc/01/011E6BB0.c:856..860`, `0196D630.c:168` and `:392`.
These are static/source contracts, not proof of an observed world frame.

## Initial camera and controls

The renderer starts with the camera the title constructs/activates after it has loaded the save.
If the title chooses a player-follow camera rather than restoring a camera field, the renderer
uses that title-selected camera unchanged. We have **not** established whether this save contains
camera fields or what player/camera position it restores. Guessing a look-at matrix, using header
floats, or placing a host camera at the origin would conceal that missing evidence.

Existing pad and keyboard/mouse controls are unchanged. See
[../howto/camera-and-controls.md](../howto/camera-and-controls.md). The application-flow owner
must not reinitialize a different camera after the title's load. Final validation must compare
the title-selected location with saved player/session evidence and demonstrate movement in the
actual rendered window.

## Implemented root fix: persistent constants must survive recording retirement

Native BindTables persist per thread context across jobs/recordings, but FrameRing pages were
recycled solely when the original recording's fence retired. A clean camera can deliberately
publish no new K, leaving its previous slice bound. Reusing the retired page overwrote that
still-bound constant; keeping its Arc only kept the allocation alive, not its contents immutable.
This also affects any persistent T/P/model constant or descriptor lease, not just camera K.

`sv-prim/src/bind_tables/ring.rs::take_page` now reuses a completed page only if
`Arc::get_mut(&mut page.lease)` succeeds. This requires sole strong ownership and no weak handles
that could upgrade during reuse. Slots, descriptor snapshots and recorded work therefore pin
bytes as well as allocation lifetime. Once the final external lease is dropped, an already-retired
page can be reused without another fence notification. No dummy console context or stock guard
is introduced; camera dirty/publication behavior is unchanged.

Tradeoff: a persistent 16-byte constant can pin a whole default 1 MiB page. If a ring has at least
64 MiB of pinned fence-retired pages and must allocate another page, it logs once with page/byte
counts. This is diagnostic only: it neither drops data nor refuses rendering. No memory-budget,
compaction or in-world long-run memory-use claim is made.

An initial attempt to force all enabled K planes on camera activation was discarded after
independent review: stock intentionally preserves the resident worker K slot on a clean camera.
For example cascade/reset/restore may leave the zero K bound. Fix the lifetime, not that behavior.

## Existing missing-asset behavior

The upstream streamed-texture registry resolves native images by engine backing/view identity.
Unsupported image formats/shapes retain its shape-correct magenta/black checkerboard and explicit
`SkylineVice PLACEHOLDER:` diagnostics; see
[ps5-streamed-texture-assets.md](ps5-streamed-texture-assets.md). This task adds no silent entity
skip, mock mesh, guessed terrain or new asset schema. Missing geometry/pass/native terrain
ownership still needs an actual implementation, not a false claim that a texture fallback draws
an entity. Remaining frontiers are in
[world-draw-path/implementation-status.md](world-draw-path/implementation-status.md).

## Verification and integration

Executed in this isolated worktree with its private `target/cargo` cache:

```bash
cargo check --locked -p sv-prim -p skylinevice-arena-host --tests
```

This is a compile check, **not test execution or a GPU/title run**. Worker policy leaves Rust
execution, builds of the shared integration tree and title boots to the integrator.
No title boot was run and no screenshot is claimed. Original user save inspected read-only.
`git diff --check` passes. Independent final read-only review found no blocking correctness issue
in the root fix; its page-pinning visibility and stale-comment findings were addressed.

Integrator commands (run the tests, do not treat their compilation as passing):

```bash
cargo test --locked -p sv-prim --lib bind_tables::tests:: -- --test-threads=1
cargo test --locked -p skylinevice-arena-host --lib native_mainview::tests::camera_ -- --test-threads=1
```

New focused checks:

1. A persistent native camera-like slot survives end_frame + retirement + a later full-page write.
2. A descriptor BufferSlice lease pins bytes after the original slice/slot is released.
3. An upgradeable weak lease prevents reuse; dropping it makes the retired page reusable.
4. Clean K stays zero across retirement without changing stock camera activation semantics.
5. Packed signed XY cells, local XYZ and shader-relative offsets survive the existing P mapping,
   including negative/extreme cells. These are synthetic ABI vectors, **not decoded saved entities**.

To integrate, use this task's source commit on top of `91105b38` or replay its three source-file
changes plus this document onto the renderer integration branch. It changes no exports,
installers, save tree, controls, startup or transitions. Do not boot just this partial source
batch: satisfy the renderer boundary gate and finish the real draw/terrain/composition owners,
then include the save/user-camera probes and window validation in the integrated run.

Still required for this card's full acceptance: real saved terrain/entity spatial witnesses,
recorded native world draws, the saved initial view and controllable camera in the real window.
Those depend on the unfinished real renderer stream (`t_c4499361`), not on a missing mock API.
