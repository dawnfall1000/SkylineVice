# Camera and controls (state of 2026-12-10, integ/r267 + wt/t_13332477)

There is no camera of ours. The title owns the camera (position, orientation, FOV, near/far,
pitch limits, follow and free-look behaviour); the native renderer reads the title's camera object
and publishes its matrices to the lowered shaders. Input reaches the title's own pad layer from
`crates/sv-input`, so moving and looking are the game's controls. A separate free-fly camera with
its own matrices would be a standalone host frame, which AGENTS.md rules out.

## Where the matrices come from

| Step | Code |
|---|---|
| Title camera object `C` (6 slots), CPU data | spec `docs/engine/native-renderer-spec/S2b` |
| Entry cuts that replace the console publish | `UpdateCameraConstantBinding 0196D630`, `ResetCameraAndDefaultConstantBinding 011E0630` |
| Byte copy of the object | `CameraSnapshot::read(camera)` / `from_bytes`, `crates/skylinevice-arena-host/src/sched/native_mainview/camera.rs` |
| Transform block T (0x80 bytes, FXDB `0x1D970B17`) and projection block P (0x1E0 bytes, `0x07487391`) | `camera::transform_and_projection(&snapshot)`, which calls `startup_output::camera_constant_blocks` over `C+0x240..C+0x410` |
| Clip-plane block K (`0x0AFC9DFB`) | `camera::k_block(&snapshot, vectors)` |
| Per-frame publication to the bind tables and frame ring | `CameraPublisher::begin_frame`, `publish_tp`, `publish_k` |

To move the camera from code you set the title's camera, not ours: there is no setter on the
native side by design. Tests build a camera object with `camera_bytes()` in
`native_mainview/tests.rs` (`camera_t_and_p_byte_layout`).

## Controls

Gamepad: the title's own layout (SDL3 gamepad, port 0, Kyty user `0x3e8`).

Keyboard and mouse fallback (default profile, `crates/sv-input-remap/src/kbm.rs`; sampled only
while the window has focus; `SV_INPUT_NO_KEYBOARD=1` turns it off):

| Input | Pad |
|---|---|
| W / S / A / D | left stick up / down / left / right (diagonals normalised) |
| Mouse motion | right stick; 2000 px/s = full deflection at sensitivity 1.0; divided by the pump interval, so it does not depend on the frame rate |
| Mouse left / right | R2 / L2 |
| Arrow keys | D-pad |
| Space / E / Q / R | Cross / Circle / Square / Triangle |
| Z / X | L1 / R1 |
| C / V | L3 / R3 |
| Enter / Tab | Options / touch pad |
| F10, Insert | overlay (reserved, not bindable) |

Sensitivity (0.1..5), Y inversion (off by default), the mouse stick (right / left / off) and every
binding are per-profile and editable in the overlay's remap page. No key is bound to the right
stick by default (`rs.up` etc. can be bound). Relative mouse mode is switched in
`crates/sv-av/src/startup_input.rs`.

## Aspect ratio and resize

The title renders to its own fixed target extent and builds its projection for that extent. The
window presenter scales that image into the swapchain with an aspect-preserving fit
(`letterbox` in `crates/skylinevice-arena-host/src/abi/startup_window_present.rs`; the swapchain
is rebuilt in `WindowPresenter::rebuild`). A resize therefore adds bars and never stretches the
picture; the projection does not change. A projection that follows the window (wider field of view
on a wide window) would be an engine setting, not a presenter change.

## Not verified

No world pass draws yet (recon blockers B4..B6), so nobody has seen the in-game camera move in the
window. Checked so far: the T/P byte layout test, the keyboard/mouse unit tests
(`cargo test -p sv-input-remap --lib kbm`), and the landing screen and intro being advanced by
scripted pad input. Check in the first boot that shows world geometry: left stick / WASD moves,
right stick / mouse looks, no inverted axis, bars instead of stretch after a resize.
