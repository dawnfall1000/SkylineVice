# Brief P2c: classifier wiring, director decisions on P2b's stop report

P2b's report holds:
- **§1 dropped.** All segments of a frame are one command buffer (`FrameSegments::open_segment` -> `begin_job_frame_recording` returns the active `frame.commands` recording; `resume_segment` reopens the same slot with an ALL_COMMANDS barrier). The existing `(FrameGeneration, vk::CommandBuffer)` receipt check already admits CS280 -> reveal and range 70 -> range 82. No change.
- **Recording shape confirmed.** Natively MV-08 records at its anchor; capture the row-88/89 CPU state (`prepare_row88`, `capture_row89`, payloads) at their stock positions inside `cascade_live::record`, then record CS123..CS130 back to back through one `PreparedClassification::record` call at the row-99 position. One `ArgumentsProduced` generation.

## Owners for the six unmapped CS123/CS124 semantics (contract N §4.1 step 5, §4.2)

All are engine view records of natively published scene targets or defaults; resolve each through the shared resolver X3 introduced for the reveal roles (record registry, then `keyed::sampled_wrapper`), extended with an identity lookup of the native scene-target registry where the cell holds a native publication (same pattern as `lookup_scene_color`, brief V: `startup_output.rs` ~2130-2155 publishes `SCENE_TARGETS[index]` with primary/companion addresses):

| semantic | cell / source (N) | native owner |
|---|---|---|
| `164D0223` | `g_retailSceneSecondTileTarget` view (+0x28) | `SCENE_TARGETS[20]` primary |
| `D9865C25` | `BF00008` view `+8` if (`byte BF032F6 & 1` and `xmmword_E676600` and `qword_C2FD0A0` masks) else `RetailDefaultTransparentBlack2dSlot` | evaluate the stock condition exactly; default arm: `sv_prim::startup_default_cells` TransparentBlack 2D; image arm: resolve the `BF00008` record (refuse by name if it has no native image) |
| `84DC94B9` | `TemporalReconstructionInputReference28` view | `post/startup_deferred_frame_targets.rs` owner of that reference |
| `CCDE6F6C` | A4C0 view, only if `owner[270] && A4C0` | `SCENE_TARGETS[24]` primary; condition false: the stage does not bind it per stock (verify the reflected descriptor still needs a resource; if so, follow stock's previous-slot behaviour by refusing by name) |
| `7FE58838` | `g_retailSceneTailTextureA4D0Companion` storage (same condition) | `SCENE_TARGETS[25]` companion (storage) |
| `E34DD70E` | `BF0E628` record view (+0x28) or `RetailDefaultBlackOpaque2dSlot` | resolve the record (registry/wrapper); default arm: BlackOpaque 2D default cell |

Everything else as brief P2b §2.

Worktree: `G:/sv-wt/P2b-classify` (`w/P2b-classify`, rebase onto `integ/live1`). Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; read the real `cargo check --release -p skylinevice-arena-host --tests` exit code; touch `crates/*/src/lib.rs` first.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- cascade native_lighting classifier_lights` plus tests for the six resolutions (both arms of the conditional ones) and the capture-then-record order.
