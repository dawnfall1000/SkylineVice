# ReScaleFrame integration design for the PS5 retail title

The [City28 integration notes](ps5-upscaler-boundary.md#city28-camera-and-sampling) cover the current Rust pin `8eb08fc1`. C1 and C4 are implemented in RSF. C3 exposes sampling for a live temporal session. Planning before session creation remains open. See [City27](ps5-upscaler-boundary.md#city27-native-input-observation) for image formats. The design below describes the earlier revision.

This is a static design. Nothing here was built, booted or tested. It describes how ReScaleFrame (RSF) replaces the title's own temporal upscaler and adds frame generation (FG) in SkylineVice. Only the PS5 retail build is in scope (ELF SHA-256 `8864ed04…a679a`). Addresses are ELF VAs unless stated as PE RVA (ELF VA + `0x10000`). Edges are **static** unless marked **observed**.

- **RSF revision:** submodule `external/ReScaleFrame`, branch `rust/orchestrator-anomaly`, commit `a387ae4a`. The earlier planning docs cite `target/rescaleframe-reference` at `9f372329`. Where that copy differs from the submodule, the submodule wins.
- **Binding rules:** SkylineVice `AGENTS.md` (engine boundary for rendering and memory; Rust, Vulkan and SDL3) and RSF `AGENTS.md` Rules 1 to 5. Changes RSF needs are proposed in §4. Nothing here edits `external/ReScaleFrame`.

## 1. RSF architecture and contracts that matter here

### 1.1 Ownership split (RSF Rules 1 to 5)

| Owner | Responsibilities |
|---|---|
| **Core (orchestrator and runtime)** | Every technique: SR and FG providers, vendor SDK lifetime, backend choice and Auto, history and resets, fallbacks (spatial), sharpening, latency and pacing (Reflex/PCL, XeLL, Anti-Lag 2), the one sleep per frame, marker mapping, frame typing, the FG presenter that replaces the primary swapchain, the overlay with every option (Rule 2), and capture. |
| **Integration (SkylineVice)** | The inputs: colour, depth, motion, camera, jitter, exposure, masks, HUD-less colour and UI, all corrected at their engine source. Reports of when engine events actually happen (Rule 3): frame begin, input sample, simulation, render submit, present, window messages and input receipts. Putting the result back: the engine output target, the presentation hand-off, UI composition, and the engine's own resolution and settings plumbing. |

- **Forbidden in the integration:** calling a vendor SDK, choosing a latency technology, placing a sleep, choosing marker semantics, synthesising markers, or picking SR/FG backends (Rule 3).
- **Forbidden in RSF core:** game or engine names, addresses, layouts, or game-specific branches (Rule 1).
- **Rule 4 (discover, do not pin)** governs code that *hooks* a game from inside RSF. SkylineVice is the engine host (a native rebuild that runs the retail image), not an RSF hook. Its verified-ELF-VA tables follow SkylineVice's own rules (original-byte checks, canonical IDA). Keep every address on the SkylineVice side. The RSF-facing layer carries engine facts only, never VAs. This matches the VulkanStory precedent: an out-of-tree host consuming RSF through a pinned submodule (`runtime/vulkan/README.md`).

### 1.2 Game API (`sdk/game/include/rescaleframe/`)

- **`game_api.h`, ABI 26:** the plugin entry `rsf_get_game_plugin_api` with `detect` and `prepare/start/quiesce/stop/status`. This is the DLL-plugin model used by carriers (AC7, Unity and others). SkylineVice owns its device, WSI and frame loop, so it does not need this plugin surface. It uses the engine-host path in §1.4. The records it shares (`rsf_game_render_pass`, `rsf_game_cpu_event`, `rsf_frame_record`) are the same.
- **`game_frame.h`** (frame ABI 2, camera ABI 1) defines the following:
  - **`rsf_frame_record`:** the plugin assigns `frame_id` at the input boundary. It also carries `session_id`, `view_id`, `resource_generation`, phase, flags (`RESET`, `NO_SR`, `NO_FG`, `AMBIGUOUS_ID`, `UI_DIVERTED`), `screen`, render and output extents, `input_qpc`, and source provenance.
  - **`rsf_camera_frame`:** row-major, unjittered `view_to_clip` and inverses, `clip_to_previous_clip`, jitter in render pixels with the engine's sign convention applied, near/far/FOV, `depth_inverted`, `motion_jittered` and `frame_time_seconds`.
  - **Screen classes:** use `GAMEPLAY` (8) for new integrations. `UNKNOWN` is treated conservatively, so it never interpolates.
- **`game_renderer.h` leased passes:**
  - **`rsf_game_render_pass`:** native resources leased only for the callback. Fields: `color_input/output`, `depth`, `motion`, `exposure`, `ui_input`, `reactive_mask`/`transparency_mask` (ABI 26), `camera`, `motion_to_uv` (current-minus-previous UV, Y down), `source_frame_id`, `submission_id`, `screen`, `resource_generation` and `history_key`.
  - **Roles relevant here:** `SR` (1), `FINAL_SCENE` (10, HUD-less), `UI_COMPOSITE` (5), `SUBMISSION` (12), `PRESENT` (20) and `FG_INPUTS` (17).
  - **Flags:** `RESET`, `PRIMARY`, `NO_FG` and `RECONFIGURE`.
  - **CPU events (`rsf_game_cpu_event`, versions 1 to 3):**
    - Stages: `FRAME_BEGIN`, `INPUT_SAMPLE`, `SIMULATION_BEGIN/END`, `FRAME_END`, `INPUT_EVENT` and `PACING`.
    - Version 2 adds the source-reservation stages `SOURCE_RESERVE/SAMPLED/BIND/ABORT`. They bracket an actual native poll, with `poll_begin_qpc`.
    - Version 3 adds input receipts.
  - **`rsf_game_render_config`:** the core publishes `sr_backend`, `jitter_phases` and `lod_bias`. The integration applies them and never chooses them.

### 1.3 Vulkan runtime path

The low-level providers are C ABI entries in `runtime/orchestrator/include/rescaleframe/`, and `ReScaleFrame.Runtime.dll` exports them (`src/native_vulkan_exports.c`):

- **`native_sr_vulkan.h` (`rsf_srvk_*`, ABI 2):**
  - FSR2/3 through `vendor/fidelityfx-vulkan` (`amd_fidelityfx_vk.dll`), XeSS through `xessVKExecute`, DLSS through Streamline Vulkan.
  - Inputs must be `SHADER_READ_ONLY_OPTIMAL`, whole level-zero images: RGBA16F colour, D32/R32F depth (R32F plus `TRANSFER_SRC` for DLSS/XeSS), and RG16F motion. Output is `TRANSFER_DST_OPTIMAL`.
  - The provider records only and never submits. Images are leased to GPU completion. `retire_commands` runs after reuse, and `rsf_srvk_spatial_fallback` handles failure.
- **`native_sr_split_vulkan.h` (FSR4):** a DX12-interop split recording with an ordered handoff and a timeline semaphore. It needs Win32 interop extensions and a D3D12 runtime. This is a core-owned interop, not a D3D dependency of the host.
- **`native_fg_vulkan.h` (`rsf_fgvk_*`):**
  - The provider owns the entire primary WSI table: create, images, acquire and present.
  - FFX FG needs **four distinct queues in one family**. DLSS-G needs an early shared Streamline session. FSR4-FG and XeSS-FG need host options (HWND) and DX12 interop.
  - `prepare` runs at the depth/motion producer and `hudless` after tonemapping, before UI.
  - `submitted` follows a successful submit only. `present_source` takes the output's copied identity, and an unmatched identity presents without interpolation.
- **`native_latency_vulkan.h`:** the Streamline Vulkan latency session. Its instance resolver must create every dispatch table. `rsf_latencyvk_cpu_service()` returns the CPU-event and execution service.

**`native_vulkan_host.h` (`rsf_vkhost_*`, ABI 3)** is the core Vulkan **engine host**, for an integration that owns its Vulkan device and WSI. It is the route for SkylineVice.

- **Core responsibilities:**
  - SDK lifetime and shutdown order.
  - The creation resolver `rsf_vkhost_resolver()`, which intercepts `vkCreateInstance/Device`, adds XeSS, interop and latency requirements, and keeps adapter receipts.
  - Provider admission and Auto (`rsf_gpu_select_sr_backend`, `rsf_fg_select_auto_backend`).
  - The FG presenter (`rsf_vkhost_create/images/acquire/present/drain/destroy`).
  - The SR session and its retirement.
  - Capture and status.
- **What the integration supplies:**
  - Boot and capabilities.
  - The primary window (`rsf_vkhost_window`).
  - Requested settings (`rsf_vkhost_configure`).
  - One `rsf_vkhost_packet` per SR or `FINAL_SCENE` pass, recorded by `rsf_vkhost_render`.
  - The `render_begin`, `recording_begin` and `submitted` notifications.
  - Its own present calls.
  - CPU facts through `rsf_latencyvk_cpu_service`.
- **Precedent:** Godot moved its session into this host in RSF `6b788cb5` (`docs/research/rule5-audit.md` A9/F3). Godot is the only current user.

## 2. SkylineVice inputs: engine producers and passes

### 2.1 Which reconstruction path runs on PC

AnyPS5's `sceKernelHasTrinityMode` returns 0 (`external/AnyPS5/core/libs/prx/libkernel/System/src/Process.cpp:1480`, tests `GuestOperationMode.cpp`).

- **Mode 6 (TAA2/TAA2U):** the non-Trinity arm `0x064B09CA → 0x064B09D1` keeps mode 6 (static). The mode switch publishes owner `0x0B3D2DB0`, and `0x02AFC008` installs vtable `0x0A34C4E0`. Frame slot `+0x68` resolves to `0x062EAE60` (`RecordTaa2Reconstruction`, reloc at file offset `0x0B74FEA0`).
- **Mode 5 (PSML, `libScePsml_mfsr2`):** Trinity-only. The PC never reaches it, and SkylineVice must not emulate it.
- **TAA2 vs TAA2U:** the initializer `0x062E8040` picks TAA2 (equal size pairs at owner `+0x44/+0x48` vs `+0x4C/+0x50`) or TAA2U (unequal). It stores the shader set at owner `+0x1D8` and the technique at `+0x1E0`. The frame method dispatches at `0x062EBA61`.
- **Native owners:** row 179 already has native owners for these declarations and resources:
  - `startup_taa2.rs`: the TAA2/TAA2U declarations, vtable `0x0A35C4E0` as PE, owner `+0x1D8/+0x1E0`, and technique `0x688111F6`.
  - `startup_taa_resources.rs`: the History, Shared and Utilities families, and the two uniform buffers.
  - `startup_taa_transient_pair.rs`: the base targets at `0x0386B639/0x0386B682`, owner slots `+0x58/+0x60` and `+0x70/+0x78`, and dispatches `062EC649/062ECA4E`.
  - `startup_taa_utilities.rs`: the `taa_utilities` set `0x0B3D1810`, technique `0xE3981F81`.

So **the engine's own upscaler on PC is mode-6 TAA2U.** RSF replaces that operation. It has nothing to do with PSML.

The caller can also bypass slot `+0x68` through the alternate arm at `0x03842920` (slot `+0x80`). Which arm runs per frame, and whether the menu runs any scene TAA at all, are **not observed**.

### 2.2 Input map

The evidence for this table is in `ps5-upscaler-boundary.md`, `ps5-upscaler-resource-producers.md`, `ps5-temporal-integration-seams.md`, the `temporal-rendering.md` skill reference, and the row 179 modules.

| RSF input | Engine producer (static) | Convention status | Integration work |
|---|---|---|---|
| Pre-tonemap scene colour (render size) | `0x03837D00` fills the reconstruction input record at `rsp+0xD90` from `0x038420E5` (input `+0x00`, a working colour target). Mode 6 consumes the same record via `+0x68`. | Format and HDR/pre-exposure domain unverified for mode 6. The PSML output is RGBA16F (`0x0A→0x47`), and TAA2U's input may differ. | Lease the native Vulkan image behind input `+0x00`. If it is not RGBA16F or lacks `TRANSFER_SRC`, add a GPU normalize pass in SkylineVice. |
| Depth | `0x0BF1A428`, published at `0x0423866A`. Format `0x14` → R32F (class 7, layout 4). Written via binds at `0x011E1FED` and `0x0120C1CB`. | Polarity, clear, near/far and finite/infinite are open. | Expose an R32F sampled view with `TRANSFER_SRC`. Set `depth_inverted` and the near/far planes from the measured projection. |
| Motion | `0x0D6FABE0` (RG16F, `0x22→0x1D`), created at `0x0386B05D` and companion view at `0x0BF031A0`. Writers: MRT slot 7 at `0x011E1F9D` and the full-screen draw `0x0120C39D` (camera-motion candidate). First consumer is `taa_utilities` at `0x0383A412`. | Direction, units, Y sign, jitter inclusion, background sentinel and camera coverage are open. | Fill `motion_to_uv` and `motion_jittered`. If coverage is sparse, compose camera motion in a SkylineVice GPU pass at the source (Rule 5). |
| Camera and jitter | Mode-6 jitter `0x062EAB90`: selector 3, R2-style additive sequence with `k=(0x3F413FA9,0x3F11E10D)`, phase 0 = (-1,-1). It publishes `(+2j.x,-2j.y)` to the projection (divided by the rounded viewport), and raw `j` goes to the TAA2U constants `+0x40` (`0x062EB06F`). The PSML Halton path `0x062E69D0` is unused on PC. | Pixel-space sign after camera normalization is unverified. | Fill `camera.jitter_pixels` and `previous_jitter_pixels` from the published pair, converted to render pixels, plus unjittered matrices from the engine camera. Apply core `jitter_phases` and `lod_bias` at `0x062EAB90` and in the sampler recipes once the core publishes them (§4, gap C3). |
| Exposure | Candidates: the PSML scalar `1/owner[+0x148]` (mode 5 only), the shader `ComputeLuxCompressionInfoSmoothWithPSSRExposure` (archive `0x8C0FD24`), and the row 179 `LUMINANCE` recipe family (`startup_row179_image_recipes.rs`). | Writer and domain open for mode 6. | Supply a 1×1 floating exposure image or `pre_exposure` once the writer is traced. Until the core accepts it on Vulkan (gap C2), the provider runs with auto exposure. |
| Reset | Per-view flag writer `0x064B4AA8` and override `0x062EB0A2` (mode 6). PSML reset `0x062E7017` is the mode-5 analogue. | Leads only. | Set `RSF_GAME_RENDER_RESET` on a camera cut, resize, mode change or missed frame. Bump `resource_generation` when targets are recreated. |
| Extents | Mode-6 owner size pairs `+0x44..+0x50`, engine extent router `0x02AFC120` (called at `0x064FE176`). Base targets from `0x0386B5A4..B3`. | Live sizes unobserved. | Write the RSF-planned render extent into the engine's extent producer before `0x062E8040` (Rule 5: the engine's resolution plumbing). Recreate on change. |
| HUD-less colour | HDR arm: scene backing `0x0BF1A5B0` (`B10G11R11_UFLOAT`, from `0x04238D2D`). The UI source `0x0BF1A5C0` is blended into the scene by `0x02F5F0C0`, called at `0x05309677` (pass 28). ACES runs after it (`0x064FDA40`, pass 26, at `0x05309686`). So the clean image exists only **before** `0x05309677`. | SDR arm and earlier overlays unverified. | Take the HUD-less copy before the blend, or give the blend a separate destination. A provider that needs display-domain colour needs a separate HUD-less ACES pass. |
| UI | `0x0BF1A5C0` (separate UI raster with alpha). Row 179 UI draws are in `startup_ui_draw`. | Premultiplied source-over (pass 28). | `ui_input` stays engine-owned. UI composition stays in the engine (§3.3). |
| Present | `FrameOutput` (`startup_frame_output.rs`) acquire/submit/present. The flip owner is reached via `0x01A1DD47`, and the flip-rate call is at `0x0852232E`. `startup_output.rs::advance_presented_frame` advances the title epoch on an accepted real present. | Present is **observed** in the startup path. | Route through the RSF presenter only when FG is active (§3.4). |

**Row 179 postfx context:**

- `startup_row179_postfx.rs` registers Autofocus (root `0x0C32F240`) and the main `postfx` effect (root `0x0BF1E708`, selector `0x0A92CCDA`, phase `0x0BF1E700`). `startup_row179_lens.rs` handles the DepthOfField receiver (`0x040253B6`).
- `startup_row179_image_recipes.rs` covers the Luminance, Bloom and Temporal recipe families. The Temporal root is the `TEMPORAL` constant `0x0BF0E2D0`.
- **Order, by static evidence:** DoF and autofocus run after TAA, and bloom and luminance run around tonemap. Native SR output must therefore feed these consumers at **output** resolution. These are the consumers that the replaced output must keep serving unchanged.
- **Inconsistent constants:** constants in the row 179 modules mix ELF VAs and PE RVAs (`SHIFT`/`PE_SHIFT = 0x10000`). Check each module's shift before quoting an address.

## 3. Cut, reinsertion and frame events

### 3.1 SR cut at the engine boundary

The SkylineVice engine-boundary rule places the replacement where the engine still owns the operation's meaning. That point is the **mode-6 frame method's reconstruction operation** (`0x062EAE60`, slot `+0x68`).

- **Inputs:** take them from the engine input record built at `0x038420E5..0x03842178` (colour `+0x00`, depth `+0x08`, motion `+0x28`, time/FOV `+0x38/+0x40`). The cut comes before any console descriptor or command packet is formed.
- **Native fallback:** SkylineVice already rebuilds TAA2U natively (row 179). The native TAA2U dispatch (`0x062EBA61` equivalent) remains the engine path for **Off**, for refusal and for `RECONFIGURE`.
- **RSF on:** the native method calls `rsf_vkhost_render(cmd, packet)` with `pass.role = SR` in place of the TAA2U resolve dispatch. The call is recorded on the engine's Vulkan command buffer outside a render scope.
  - Before the call, transition the inputs to `SHADER_READ_ONLY` and the output to `TRANSFER_DST`.
  - After it, transition back to the layouts the next engine consumer expects.
- **Result handling:**
  - A zero/refused result, or a spatial fallback result, still leaves a written output (core contract). The status tells refused from evaluated.
  - For per-frame refusal (`sr_result` ≠ OK and no fallback written), SkylineVice re-records native TAA2U into the same output.
- **Keep the method's other effects:** the history/uniform updates the next frames read, the copy-out at `062ECB84..062ECB8A`, and the returned 56-byte group from `+0x58/+0x70`. When RSF owns history, the native TAA2 history is stale. Mark a reset on the native path at every switch back.
- **Not a valid cut:**
  - forcing the alternate arm at `0x03842920`
  - returning success without writing
  - replacing at swapchain level

### 3.2 Output reinsertion

- **Write target:** RSF writes the engine's **output-sized** target, the same backing the returned group's primary record denotes. Verify statically whether `+0x58` or another slot is the first GPU reader's backing, then confirm on a real frame.
- **Downstream consumers stay unchanged:** `0x03842D56` (group install), `0x0384351B/0x0384352B`, `0x03844D2B` and the row 179 postfx/DoF/bloom chain. They now see RSF's result at output resolution.
- **Sharpening is core-owned.** SkylineVice must not add its own RCAS when RSF is on.

### 3.3 UI composition

- **UI stays in the engine.** The pass-28 blend into scene colour and ACES pass 26 run unchanged.
- **FG:** report `FINAL_SCENE` with the pre-blend scene copy as HUD-less colour (`rsf_vkhost_render` with role `FINAL_SCENE`). The presenter then receives the final composited swapchain image. Set `RSF_FRAME_FLAG_UI_DIVERTED` only if the blend is moved to a separate destination and the scene really stays HUD-less.

### 3.4 Presentation

`FrameOutput` stays the single WSI owner when the RSF presenter does not own the chain. When FG is configured, the primary chain is created, enumerated, acquired, presented and destroyed **only** through `rsf_vkhost_create/images/acquire/present/destroy`, never partly through native WSI.

- **Image layout:** query it once with `rsf_vkhost_image_layout`. It is fixed for the owner's lifetime: shader-read for FFX/FSR4/XeSS, transfer-source for DLSS.
- **`VK_ERROR_OUT_OF_DATE_KHR` from acquire** means the provider changed. Recreate the chain through the same owner.
- **Submission:** `rsf_vkhost_recording_begin` runs when a command bank is reused after fence retirement. `rsf_vkhost_submitted` runs after a successful `vkQueueSubmit` only.
- **Identity on present:** the acquired output carries a copied `rsf_frame_record` identity. `advance_presented_frame` keeps advancing the title epoch, logical slot, jitter phase and deferred ring **only for the real source**. Generated presents never advance them.
- **`VK_EXT_present_timing` pacing:** `FrameOutput` applies the title's flip interval (30 Hz, rate 2 at the first present). Under Rule 3, pacing belongs to the core once any RSF latency technology or the FG presenter is active. SkylineVice must then report the title's requested interval as a fact (gap C5) and stop placing its own interval. With RSF fully off, native pacing stays as it is.

### 3.5 Frame events from verified engine callbacks

Every report uses QPC at the actual callback. When an event has no verified site, it is **not** reported, and the core reports it as unavailable. Delivery is through `rsf_latencyvk_cpu_service()->report/execution`. Version-1 events are keyed. Use version 2 for the pad poll.

| RSF event | Engine site (static; verify live) | Notes |
|---|---|---|
| `FRAME_BEGIN` | Worker frame entry `0x0318C899 → 0x01988680`, begin helper `0x019886BF → 0x019889D0`. The native lowering already owns this boundary, and its timer TSC sample is at `0x019886CB/D0`. | Assign `source_frame_id` here only if no input reservation precedes it. Otherwise, bind the reserved ID. |
| `SOURCE_RESERVE` / `SOURCE_SAMPLED` / `SOURCE_BIND` | The title pad update calls `scePadReadState` at `0x084123FD` (returns to PE `0x08422402`). Thunk `0x08F67390` lands in the AnyPS5 provider fed by SDL3 on the main thread. | `RESERVE` before the provider read, `SAMPLED` with `poll_begin_qpc` after it. `BIND` happens where the consuming update starts using that state (site to trace). Until `BIND` is proven, report `RESERVE`/`SAMPLED` only, and the core keeps the frame `AMBIGUOUS_ID` (no FG). |
| `SIMULATION_BEGIN/END` | Not identified. | Leave unreported. |
| `INPUT_EVENT` and receipts (v3) | SDL3 event pump in `StartupInput` / `EventPump` (`startup_input.rs`). | Report kind and receipt only. Report window messages through `SDL_SetWindowsMessageHook` with the real message ID for the PCL ping. |
| `FRAME_END` | Frame-end sequence clearing the ready byte `0x0E7BB960` at `0x08521F9D`. | `render_expected` from the primary renderer count. Set `RENDER_SKIPPED` when the engine skips. |
| Render submit begin/end | `FrameOutput::submit` around the actual `vkQueueSubmit` (role `SUBMISSION`, `submission_id`). | Report end only on success. |
| Present begin/end | `FrameOutput::present`, reached from the flip owner tail `0x01A1DD47`. | Role `PRESENT` via `execution`, plus `rsf_vkhost_capture_present`. |

**Screen class:**

- `MENU` while the front-end owns the frame. `GAMEPLAY` only from a verified engine state.
- The writer is not yet identified, so the menu milestone reports `MENU` from the startup state machine's known front-end phase, and everything else is `UNKNOWN`.

## 4. Gaps for this host, with owner per RSF Rule 5

### 4.1 Core gaps (propose in RSF; do not work around in SkylineVice)

| ID | Gap | Evidence | Proposal |
|---|---|---|---|
| C1 | The Vulkan host enables FG only for `pass.screen == RSF_SCREEN_FLIGHT`. `GAMEPLAY` (8), which `game_frame.h` says new integrations must report, never enables FG. | `runtime/orchestrator/src/vulkan_host.rs` around line 1002 | Use the shared `rsf_frame_allows_fg` / screen predicate that treats FLIGHT and GAMEPLAY alike. |
| C2 | The Vulkan host ignores `pass.exposure`, `reactive_mask` and `transparency_mask`, and hard-codes `pre_exposure = 1.0`. `rsf_srvk_frame` already supports `exposure`, `reactive`, `composition` and `pre_exposure`. | `vulkan_host.rs` around lines 1456–1474 | Carry them in `rsf_vkhost_packet` (append-only, ABI 4) and forward them. |
| C3 | The Vulkan host publishes no `rsf_game_render_config` (`jitter_phases`, `lod_bias`, `sr_backend`). The integration cannot apply the core's sampling rule without choosing it itself. | No `render_config` or `jitter_phases` in `vulkan_host.rs` | Add `rsf_vkhost_render_config(rsf_game_render_config*)`, reading the same settings snapshot the planned render extent comes from. |
| C4 | `rsf_vkhost_*` is static-link only and is not exported by `ReScaleFrame.Runtime.dll` (`native_vulkan_exports.c` exports `srvk/fgvk/latencyvk` but not the host). A Rust host cannot statically link the Rust staticlib (duplicate `std`). Using the low-level exports directly would move Auto, admission and SDK lifetime into SkylineVice, which is a Rule 1/3 violation, as with Godot A9. | `native_vulkan_host.h` header comment, `native_vulkan_exports.c` | Export `rsf_vkhost_*` from the Runtime DLL under `RSF_RUNTIME_API` (one host per process, as now). SkylineVice then loads the Runtime **in-process as a library** (`LoadLibraryW` + `GetProcAddress`). No carrier or proxy is needed. |
| C5 | No fact for the engine's requested display interval (title flip rate). The core cannot pace real versus generated presents to the title cadence, and SkylineVice's `VK_EXT_present_timing` pacing would be a second pacer. | Rule 3. `rsf_vkhost_settings.frame_limit_us` is a user option. | Append an engine-fact event, "requested present interval (µs) and its source", in the CPU-event or execution path. The core decides whether to honour it. |
| C6 | No shared overlay on Vulkan hosts ("Godot draws no shared overlay"). Rule 2 makes every option overlay-settable. | `docs/research/rule5-audit.md` row `986b98c2` | A core Vulkan overlay renderer, drawn by the FG presenter or the host before present, plus an overlay input feed. SkylineVice reports SDL3 window messages, and the core routes them (no HWND subclassing race with SDL). |
| C7 | Packet images must be whole level-zero images that exactly match the render extent. `depth_domains` requests are refused on Vulkan. | `native_sr_vulkan.h`, `vulkan_host.rs` `render()` | Acceptable for now. Revisit only if the engine renders into pooled sub-rects (not yet observed). |
| C8 | The DLSS-G and secondary-window crash (F3b) stays open in core. | `godot-vulkan-dlss-fg.md` | SkylineVice reports `RSF_VKHOST_EMBEDDED_WINDOWS`, since it has one SDL window. No integration workaround. |

**Not gaps:**

- **D3D at runtime:** FSR4 SR, FSR4-FG and XeSS-FG use core-owned DX12 interop on Vulkan. The SkylineVice runtime still has no D3D code. It enables the Win32 interop device extensions the resolver adds. FSR3 and DLSS are pure Vulkan.
- **SDL3:** the core needs only an HWND (`SDL_GetPointerProperty(..., SDL_PROP_WINDOW_WIN32_HWND_POINTER)`) and a `VkSurfaceKHR`.

### 4.2 Integration gaps (SkylineVice work)

| ID | Gap | Fix at source |
|---|---|---|
| S1 | `vk_device.rs` and `startup_frame_output.rs` load Vulkan with `ash::Entry::load()`, which bypasses `rsf_vkhost_resolver()`. Streamline, XeSS and latency device stages would be missing. | When RSF is enabled, build `ash::Entry` from the resolver's `vkGetInstanceProcAddr` (`Entry::from_static_fn`). Create the surface with `vkCreateWin32SurfaceKHR` through that table on the SDL HWND, not `SDL_Vulkan_CreateSurface`, which uses SDL's own loader. Call `rsf_vkhost_boot` before instance creation. |
| S2 | One graphics queue. FFX FG needs four distinct queues in one family, plus `lock_queues` / `graphics_submit` callbacks. | A pre-device queue-count request. All engine submissions serialize through one queue lock that the presenter shares. |
| S3 | Mode-6 input conventions are unknown: colour domain and format, motion direction, units and jitter, depth polarity, exposure writer, reset writer, the `+0x58/+0x150` output identity and the first reader. | One bounded real-frame capture (seams doc, acceptance step 1) at `0x0384295B`/`0x062EAE60`, `0x0120C39D`, `0x05309677` and the present. Then a GPU normalize pass where needed. |
| S4 | No `GAMEPLAY`/`MENU` screen writer, no `SOURCE_BIND` site and no simulation boundaries. | Trace statically from the scheduler callback roots. Leave unreported until verified. |
| S5 | The engine extent and resolution plumbing for an RSF-planned render size. | Write the planned extent at the mode-6 size producer and the extent router, recreate on change, set `RECONFIGURE` during the switch, and bump `resource_generation`. |
| S6 | Every RSF-facing option must appear in the RSF overlay (Rule 2), not in a SkylineVice-only INI. | Until C6 lands, SkylineVice exposes no SR/FG option beyond on/off of the RSF boot, plus a restart note. |
| S7 | The Rust-to-C ABI binding. | Bindgen the MIT SDK headers (`game_frame.h`, `game_renderer.h`) plus `native_vulkan_host.h`, `native_fg_vulkan.h`, `native_latency_vulkan.h` and `native_cpu_service.h`. Alternatively, depend on `rsf-game-sys` for record types only. Check `struct_size` before `abi_version`. No Rust types cross the boundary. |

## 5. Staged plan

### Stage 0: menu milestone, RSF passthrough (off the critical path)

Behind a cargo feature or launch flag, default **off**:

1. Load `ReScaleFrame.Runtime.dll` in-process and call `rsf_vkhost_boot`, then `rsf_vkhost_capabilities(EMBEDDED_WINDOWS)`.
2. Create the instance and device through the resolver, report the SDL3 HWND, and configure SR=Off and FG=Off with no latency mode.
3. Report `FRAME_BEGIN`/`FRAME_END`, pad `RESERVE`/`SAMPLED`, submit and present, with `screen=MENU`.
4. Native TAA2U, native WSI and native pacing stay unchanged. No `rsf_vkhost_render` call.

Steps 1 and 2 need RSF gap C4. Until it lands, Stage 0 is step 3 alone (§6).

Acceptance evidence:

- With the flag on and off, the same menu frames are pixel-identical (GPU copy after completion, off the frame path).
- `rsf_vkhost_status`: booted, `order_violations == 0`, `input_substitutes == 0`. Frame and present counters match `FrameOutput`'s.
- Clean validation. Same real-frame time within noise.

If boot or the resolver refuses, the title still reaches the menu and the refusal is logged.

### Stage 1: SR

1. Gameplay capture (S3) to fix the conventions.
2. Then `rsf_vkhost_render(SR)` at the mode-6 cut, with a native TAA2U fallback and extent plumbing (S5).

Acceptance evidence:

- Fixed camera, moving object, pan on each axis, camera cut and resize, each per provider (FSR3 first, DLSS, XeSS). Compare against native TAA2U.
- The first consumer reads the RSF output (capture by backing and generation). UI composes at output resolution.
- `evaluated_frames` increases, and resets appear on cuts.
- Switching to Off restores native TAA2U with a reset.

Depends on C2 (exposure) and C3 (jitter phases and LOD bias) for full quality. Without them, the stage is acceptable only with the auto-exposure limitation stated.

### Stage 2: FG

1. Make the S2 queue change.
2. Route the chain through `rsf_vkhost_create/acquire/present`, add the `FINAL_SCENE` HUD-less copy before `0x05309677`, and report `screen=GAMEPLAY` from a verified writer.

Requires C1 (GAMEPLAY), C5 (interval fact) and C6 (overlay).

Acceptance evidence:

- Real versus generated present counts.
- No extra title epoch, input or simulation advance on generated presents.
- An unmatched identity presents real-only. Menus, video and loading are never interpolated.
- HUD has no ghosting.
- An orderly drain on resize, provider switch and teardown.
- Real frame time reported separately from displayed cadence, and latency counters from the core.

## 6. First concrete cut for the menu milestone

1. **SkylineVice (now, no RSF change needed for passthrough):**
   - Add `arena-host/src/rsf_host.rs`, gated by a feature. It holds bindgen'd records and a `LoadLibraryW`-resolved `rsf_latencyvk_cpu_service`, which is already exported.
   - Do not call `rsf_latencyvk_initialize` or any other SDK entry from SkylineVice. Initializing the SDK is the core host's job (Rule 3, Godot A9).
   - Report `FRAME_BEGIN` at the native `0x019886BF` lowering, `RESERVE`/`SAMPLED` around the provider `scePadReadState` read, `FRAME_END` at the `0x08521F9D` equivalent, and submit and present in `FrameOutput`.
   - This places the Rule 3 reporting sites on real menu frames without touching rendering.
   - Whether the service accepts reports before a booted host is unverified. If it refuses, the sites stay inert until C4 lands.
2. **RSF proposal C4 (export `rsf_vkhost_*` from the Runtime DLL):** the prerequisite for resolver-based instance creation (S1) and every later stage. File it with C1–C3 as one append-only Vulkan-host ABI 4 change.
3. **One bounded capture pass:** at the first gameplay frame, resolve S3 before writing any SR code.
