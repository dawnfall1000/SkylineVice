# Savegame → renderer audit — 2026-12-10

Task `t_f37d8614`. **No save/world-rendering sign-off:** installed containers are valid at
header/metadata level, but saved map bounds, entity totals and player XYZ have not been
semantically decoded or measured in a live world. Unknown is not zero. No application code,
save bytes, save metadata, processes or input were changed by this audit.

## Evidence and reproduction

Audit checkout: `461e7a9d` (`wt/t_f37d8614`). The generated task's assumption that a standalone
loader returns a mock-renderer-compatible world is false in the inspected code:

- Recon and header checker: `wt/t_a185022c`, `96b0b9d39757a5c107bac3f06443116531b45e8d`,
  `docs/ingame-recon.md:9–24,70–159,243–259`, `tools/boot/verify_save_set.py:158–173,351–377`.
  The checker expressly does not decode story bodies; it is not a loader summary.
- Running implementation source inspected read-only: `D:/SkylineVice-wt/integ`,
  `b8e25a5d46158c36aa9f805bad4f1ebe73f5299b`. This is not the audit checkout's main baseline.
- Newer world-path implementation inspected separately: `wt/t_e3ff938e`,
  `91105b388126e8e7105d08bac31393a50e10f745`, `docs/engine/renderer-world-interface.md`
  and `world-draw-path/implementation-status.md`. Its completion notes explicitly report
  build/tests, **no world boot** and an incomplete renderer frontier. Do not equate this branch
  with the staged/booted integration.
- Launch-to-ingame card `t_a5254e5f` was still `todo` during the audit, with save/renderer children
  running. There is no integration-completion receipt demonstrating the requested world.

Read-only commands actually executed (both exit 0):

```bash
py -3.12 -B D:/SkylineVice/.worktrees/t_a185022c/tools/boot/verify_save_set.py D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500 --json
py -3.12 -B tools/diagnostics/audit_savegame_readonly.py D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500 D:/SkylineVice/target/kyty-run/_SaveData.own-full/PPSA38500
```

The second command is the independent stdlib-only diagnostic delivered with this audit.
It opens saves `rb`, hashes complete files, independently checks ASAV header checksums and
revisions against the exported title reader (`target/pseudoc/08/084047F0.c:27–157`), rejects a
file changing size/mtime during its read, and records missing world values as JSON null.
Its output is committed in `savegame-evidence-2026-12-10.json`. It does not import/run the
installer or use `--fix-mtimes`. Its bounded zlib probe at the header boundary failed on each
story body; this establishes neither encryption nor the absence of another codec/framing.
The header reader validates metadata, not successful body decoding.

## Expected versus observed

Save root: `D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500`, Kyty user `1000` (`0x3e8`).
The `.own-full` sibling is a preserved comparison set, not independently authenticated original
provenance. Both sets' headers pass; the verifier reports no current metadata errors/warnings.

| Item | Preserved reference / expected comparison target | Live installed observation |
|---|---|---|
| Manual slot 1 | `Blood Sweat and Gear`, `SARC0001`, 645,008 bytes, 2026-12-06 22:25:23 UTC | Identical complete-file SHA-256 `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf` |
| Manual slot 0 | `Recalibration`, `SARC0000`, 376,000 bytes | Identical SHA-256 `fc48b4f51f580df358df554993820de6d9cd8d9a9c2cb77132e67543194b80bc` |
| Autosave | `SARC0015`, 2,097,152-byte memory file, stored-length field 645,168; 2026-12-06 22:25:17 UTC | **Changed**: stored length 626,928; header time 2026-12-10 11:23:30 UTC; same displayed mission name |
| Profile/settings | `Player` 2,012 bytes; settings 7,520 bytes | Each is byte-identical to comparison set; `Player` profile is not proof of saved player XYZ |
| Predicted enumeration | Reference: slot 1, autosave, slot 0 | **Live: autosave, slot 1, slot 0**; which entry Continue actually loads still requires a runtime receipt |
| Map dimensions / terrain bounds | Not decoded; no independently established width/height or bounds | No loader world summary, no measured scene bounds; ASAV `+0x1C` is not map dimensions |
| Entity counts: pedestrians, vehicles, props/objects, buildings/terrain | Not decoded; no verified typed section schema/count fields | No per-type loaded/visible entity census; effect/texture/job counts cannot substitute |
| Player position, heading and camera | Not decoded; no independently established XYZ/heading | No same-run title-state snapshot to compare; camera constants exist but are not a save-location receipt |

Full memory-file hashes: live
`37c6981e416108ed822985f983a0a0891aeccdfef0ea078e6809777b6c6a71ff`, reference
`8ce269ec8627cfc22d89bccadae9818cbc9202740ef681f571497d4182ab7c1b`.
The changed autosave disproves the recon's older immutable-set/slot-1-first assumption. It
supports a save write having occurred, **not** which save was loaded or that the renderer worked.
This audit did not restore or overwrite it.

## Trace into the renderer

1. **Load/selection:** title `084057E0` enumerates saves through Kyty `libSaveData`; title
   `08408FB0` reads autosave memory into `[0E061A18]` and applies `084047F0` before publishing
   receipt/error bytes (`target/pseudoc/08/08408FB0.c:24–84`). There is no host `load(path)`
   world object. Body decode → saved player/entity semantics remains the unmeasured link.
2. **Coordinates, scale, orientation:** title model primitive `002E88C0` takes world/auxiliary
   matrix pointers, LOD and material masks; S4 `spec.md:189–194` requires preserving its
   selection and AVX packing. No independent units/Euler/pivot/terrain-snap conversion is
   justified. The additive helper on `wt/t_174d6f18` preserves evaluated affine rows and
   inverse-transpose normals, but its own handoff says it is **not wired to a title draw**.
   Do not use its CPU fixtures as proof of saved object scale or orientation.
3. **Camera:** integration `native_mainview/camera.rs:3–15,121–124,247–299` copies title camera
   `C+0x240..0x410` into T (128 bytes) and P (480 bytes), computes K clip planes and publishes
   to S3 bind tables/frame ring. The title still owns view position, follow and controls; no
   host camera initializes itself from an independently decoded save position.
4. **Assets:** title streaming produces engine records over native AMPR; native buffers and
   FXDB/shader metadata feed draws. The newer branch's `renderer-world-interface.md:64–105`
   documents item VB/IB roots, leased placement generations, declaration/inline binding,
   streamed textures and state. No synthetic terrain grid or substitute entity cube exists.
5. **Visibility:** title lists/masks and geometry headers select items; integration
   `native_geometry/model_items.rs:48–90` pins meshlet tier below indirect-culling mode and
   `vis_mode.rs` pins mode 0. This intentionally changes draw scheduling, not saved entity
   coordinates; absence of meshlet GPU culling is not evidence that entities are missing.
   A draw-item total also is not a world entity total (parts/LODs/instances differ).
6. **Submission:** integration `native_geometry/mod.rs:77–88` **always logs/skips `submit`**
   instead of recording Vulkan work; `gbuffer_fill_job.rs:119–129` routes dispatches there and
   skips kind-2/3 lists. `range67.rs:1–28` corrects an older map: range 67 is distant-object/
   weather work, not the general model-draw path. The newer world branch adds opaque-list,
   material/item and classic/mesh recording routes, but still lists terrain job 72, other
   `submit` users and lighting/composition as incomplete. This is a confirmed code limitation,
   not a newly observed visual object-placement defect.
7. **Depth:** newer branch documents reverse-Z opaque state and same-layout attachment
   STORE→LOAD/write dependencies (`renderer-world-interface.md:102–105`). These are intended
   contracts; without a real world frame, wrong depth clear/compare, winding, normals or
   occlusion cannot be confirmed or dismissed visually.

## Direct visual inspection

A background `computer_use(capture, app=kyty_emulator, mode=vision)` returned no matching window;
subsequent application discovery contained no Kyty process/window. No title was launched or
other worker's boot controlled. Historical files were loaded as actual pixels, not inferred
from their names:

- `target/diag-c5d8-frame.png`: flat dark landing background with **CONTINUE X** at bottom-right.
  No world geometry is visible; the 3840×2160 image extent is not a map size.
- `target/diag-c5d8-shots/3-loading.png`: illustrated character/boathouse loading artwork, dark
  framing and overlay reporting **28 FPS**. This is loading art, not a saved 3D scene, and its
  illustrated people/buildings cannot be counted as loaded entities. No world texture/depth
  verdict can be made from it. The single overlay sample is not a performance benchmark.

No confirmed visual misplaced-object, wrong-scale, checkerboard-world-texture, Z-fighting or
occlusion defect is claimed. Their checks are unavailable, not passed. The old log does independently
show unserved cube/volume textures and reduced mip chains (`ps5-kyty-diag-c5d8.log.err:1190,
2165–2167,6566–6567,8009–8010`). The later texture branch `wt/t_7431bf82` documents reduced-chain
repairs and **intentional magenta/black shape-matched fallback textures**, but reports zero
sampled streamed binds in those historical boots (`ps5-streamed-texture-assets.md:78–103,
141–165`). That is a code/asset limitation, not visible checkerboards established by this audit.

## Actionable issues for the existing fix/integration lane

| Priority / classification | Reproduction / expected → actual | Affected files / required evidence |
|---|---|---|
| High, confirmed reproducibility mismatch | Run diagnostic/verifier above. Recon predicts original slot 1 first → live autosave is newer and different. A mission label is insufficient to pin saved location. | `tools/boot/verify_save_set.py`, run instructions/harness, Kyty `libSaveData.cpp`; explicitly select hash-pinned manual slot 1 or an isolated preserved set and record opened slot/body hash. Do not silently restore a live save. |
| High, confirmed incomplete renderer path | Inspect integration `native_geometry::submit`, Job74, and newer implementation status. Expected world operations reach Vulkan → these specific paths only log/skip; other newer paths remain unbooted. | `native_geometry/{mod,gbuffer_fill_job,range67}.rs`, terrain job owner, pass registry/lighting/composition. Stage the actual completed owners and capture a saved-world frame; registration/build alone is not reproduction of a draw. |
| High, missing correctness evidence | Run checker: accepted headers → no dimensions/counts/position. These values cannot be inferred from `+0x158` floats, `+0x1C` lengths, mission name or asset totals. | Existing save/integration task `t_198ec132`: map body decode/typed consumers or capture title post-load state with verified producer layouts. Pair that with per-type population and camera/model publication in the **same pinned save/run**. |
| Medium, intentional incomplete asset support | Inspect old unserved-texture logs and later placeholder branch. Expected real resident cube/volume/formats → some remain unserved/fallback; current visual impact unknown. | `sv-prim/src/startup_streamed_texture.rs`, `startup_prim_texfamily.rs`, shared TXD layout/format code. Check `PLACEHOLDER:` binds and real image sampling once world draws exist; do not report all old reduced-chain failures as unfixed. |

The existing runtime, save, integration and fix cards already own these gaps; no duplicate fix
cards were created. **Unavailable evidence:** semantic story-body decode, numerical world oracle,
loaded-slot runtime receipt, same-run player/camera snapshots, visible terrain/entities and live
texture/depth inspection. Those remain explicit requirements before the parent can certify
“the user's provided savegame rendered correctly in 3D.”
