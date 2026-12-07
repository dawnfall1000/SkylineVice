# SkylineVice

SkylineVice is a work-in-progress Windows runtime for the PS5 retail title. The relinked retail executable drives normal title startup.

## Intended architecture

- **Scope.** Only the renderer (resources, descriptors, views, command spans, shader/state, GPU memory) and input (native SDL3, `crates/sv-input`) are replaced at the engine. Everything else runs through the executing base. [Executing base](docs/executing-base.md)
- **Startup and platform services.** Today the pinned AnyPS5 relinker prepares the Windows executable and bundled modules, and Windows providers built from the same revision supply threading, clocks, file access and similar services. The base is switching to KytyPS5 (`third_party/KytyPS5`, pinned `d3e3251`; in progress).
- **Rust host and engine boundaries.** Rendering and memory management enter the Rust host at engine producers, where the original inputs, ownership, and lifetime are still available. The host implements those operations before the engine builds console-specific resources, addresses, command records, or shader state.
- **Vulkan rendering.** Express the engine's graphics and compute passes as Vulkan pipelines, descriptors, and submissions in dependency order. Build and trace Vulkan acceleration structures from the engine's scene instances and geometry.
- **PC memory.** Choose host-visible or device-local storage based on which producer writes the data, which consumers read it, and when it can be reused. Synchronize uploads and resource reuse with GPU completion, and keep GPU-produced intermediates on the device between GPU consumers.
- **Runtime shader translation.** Generate Vulkan shader variants at runtime from shader payloads in the user's local PS5 dump. The project provides the transformer and validation data. Original payloads and generated title variants stay local.
- **SDL3.** Use SDL3 for the Windows window and Vulkan surface, keyboard, mouse and gamepad input, and audio playback.
- **Retail audio.** Audio is not replaced at the engine: the executing base keeps the title-facing audio ABI and graph, and its mixed PCM is routed to SDL3 on Windows.

## Retail boot status

Normal retail startup presents Vulkan frames in the SDL3 window and streams data from mounted local retail archives through Windows I/O completion ports (IOCP) to Vulkan-backed startup texture dictionaries. The startup job at row 179 returned to the scheduler. The row 180 job initialized its native geometry arena and retained vertex and index data for four meshes. The title submitted two MovieView instances that share the input-icon movie definition in ScaleformStore slot 49 (stream ID `0x103BA4`). The SDL3 audio endpoint opens. As of 2026-12-05 the native renderer presents frames, but they are black: the startup group is still pending on the main thread, and no menu is shown yet. Nonzero title audio and physical SDL3 navigation at the menu still need confirmation. [Progress and stop log](PROGRESS.md) [PS5 boot milestones](docs/ps5-boot-architecture.md#boot-milestones) · [Texture dictionary integration](crates/sv-prim/src/startup_txd_ingress.rs) · [Retail audio verification](docs/ps5-retail-audio-out2.md#integrate-and-verify) · [SDL3 title input](docs/ps5-boot-architecture.md#sdl3-title-input)

## Build and smoke-test the native host

On Windows, install a current Rust MSVC toolchain, Visual Studio C++ Build Tools, CMake, and a Vulkan 1.3-capable GPU and driver. Cargo builds SDL3 from source. The build looks for `glslangValidator` in the Vulkan SDK, on `PATH`, or in the RenderDoc installation. Set `GLSLANG_VALIDATOR` to the compiler executable to override discovery.

```powershell
cargo build --locked
cargo run --locked -- --smoke
cargo run --locked
```

Smoke mode checks presentation across a resize, audio playback, keyboard and mouse events, and virtual gamepad input. It also exercises standalone index upload, triangle compaction, and ray-tracing fixtures and reports which capabilities ran or were skipped. In the interactive harness, Space, a left click, or the south gamepad button changes the clear color and plays a tone. Escape exits. These commands exercise the standalone host independently of retail startup. [Vulkan capture and replay harness](docs/vulkan-capture-harness.md)

## Bring up the title locally

Use your local PS5 retail dump, including the executable, bundled modules, and title assets. Initialize the executing base's submodule (AnyPS5 today) as part of the boot recipe, which covers the additional tools, retail image and module preparation, Rust host staging, and debugger launch. Game files and generated title shaders stay local. [Windows retail bring-up recipe](docs/ps5-boot-architecture.md#reproduce-the-converted-image) · [PS5 shader workflow](docs/ps5-shaders.md)

From the repository root in PowerShell, enter the prepared local stage with its staged executable, providers, arena DLL, and debugger files. Use the full path to CDB if it is outside `PATH`.

```powershell
Set-Location target/ps5-boot-native-menu-regular-ui-authored-geometry
$env:SKYLINEVICE_SHOW_WINDOW = '1'
$env:VK_LOADER_LAYERS_DISABLE = '~implicit~'
$env:APS5_TRACE_AUDIOOUT2 = '1'
cdb.exe -c '$$>a<ps5-menu.cdb 0x0 0x0' .\retail.exe
```

The tracked [menu boot runner](tools/boot/run-menu-batch.ps1) prepares a fresh stage from the repository root.

The stage-local profile lets normal startup continue and reports failures through the boundary guards. [Menu debugger profile source](tools/boot/ps5-menu.cdb) · [Boot how-to](docs/boot-howto.md) (cycle gates, `tools/boot/r53-w1-boot.ps1` menu boot, windowed output via `SKYLINEVICE_WINDOW`) · [Discovery boots](docs/discovery-boots.md)

## Contributing

Start from the latest verified boot stage. Implement rendering and memory-management operations at their engine producers, while the inputs and ownership are still available. Preserve failure paths and resource lifetimes, and record the downstream consumers. Batch adjacent producers with established contracts into one targeted build and one focused normal boot when practical. Capture the new results and first unimplemented operation, then batch verified names and evidence into the canonical IDA database. [Contributor workflow and engine boundaries](AGENTS.md)
