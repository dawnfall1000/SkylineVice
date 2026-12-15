# Brief AE: GPU breadcrumbs and device-fault report (diagnostic, opt-in)

## Evidence

Validated boot live1v (`target/ps5-kyty-live1v.log.err`): every validation error except the 20 `format-07753` component-type mismatches (AA3b) is gone, but the device is still lost at the first world frame: line 10937 `world frame presented ... generation 422`, line 10938 `The logical device has been lost`. There is no device-lost message from the validation layer and no fault data, so the GPU work that hangs or faults cannot be named. Component-type mismatches yield undefined values, not normally a hang; the cause is most likely an unbounded loop / bad indirect count / out-of-range access in one of the newly recorded world passes (MV-08 cascade, MV-15, depth pyramid job 82, mesh draws). We need the GPU to tell us which.

## Change (one owner: `sv-vkcore` + the recording scope hook in `sv-frame`)

Opt-in with `SKYLINEVICE_GPU_BREADCRUMBS=1` (off: zero cost, no extension requested; keep it off the normal frame path per AGENTS.md).

1. **Device** (`crates/sv-vkcore/src/vk_device.rs`): when the env is set, request `VK_NV_device_diagnostic_checkpoints` and `VK_EXT_device_fault` (feature `deviceFault`, `deviceFaultVendorBinary` not needed) if supported; record in `EnabledShaderFeatures` (or a new `DiagnosticFeatures`) and log them on the shader-features line.
2. **Markers**: a global breadcrumb table (index -> `&'static str` label + producer invocation + frame generation) so each checkpoint marker is a small integer cast to the `pCheckpointMarker` pointer. Insert `vkCmdSetCheckpointNV(command, marker)` on scope **enter and exit** of every `recording_scope` scope that records into the active primary frame command buffer (`sv-frame/src/recording_scope.rs` `enter`/`exit` / `with_child`, labels from `Producer`: `Job{fn_va}`, `StockJob`, `Pass("MV-08")`, `Region(va)`); the active command buffer is the `RecordingFrame.command` of `startup_frame_commands.rs` (`self.active`), reached through the existing open-recording state. Also one marker before each `queue_recording` submit of that frame and in the present/composite submit (`abi/startup_window_present.rs`).
3. **Report on device loss**: wherever `ERROR_DEVICE_LOST` is first observed (central: a `report_device_lost(queue)` called once, guarded by an `AtomicBool`, from `startup_frame_commands.rs` submit/fence-wait error paths and `vk_upload_ring.rs` / `vk_upload.rs` paths that already match `ERROR_DEVICE_LOST`): `vkGetQueueCheckpointData2NV` for the graphics queue (and the upload/compute queues used) and print, per checkpoint, stage + resolved label/invocation/generation; then `vkGetDeviceFaultInfoEXT` (counts first, then data) and print the description, address infos (type, reported address, precision) and vendor infos. Print as `SkylineVice GPU device lost: ...` lines.
4. No behaviour change when the env is unset; no marker in tests.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia` (check `vkCmdSetCheckpointNV` valid-usage: queue family support, pipeline stage reporting). Worktree `G:/sv-wt/AE-breadcrumbs` (`w/AE-breadcrumbs`) from `integ/live1`.

Verify (director): `cargo test --release -p sv-vkcore --lib`, `cargo test --release -p sv-frame --lib recording_scope`; boot with `SKYLINEVICE_GPU_BREADCRUMBS=1` and read the `GPU device lost` lines.
