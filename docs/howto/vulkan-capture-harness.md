# Vulkan capture and replay harness

The Windows harness captures the standalone Vulkan smoke workload and replays local RenderDoc captures. The windowed fixture draws a triangle and presents a swapchain image. The offscreen fixture records buffer transfer, compute dispatch, acceleration-structure builds, and ray dispatch. These runs exercise the harness independently of retail title startup.

## Capture and inspect the manifest

From the repository root, build the standalone executable and run each mode in PowerShell. Use a Windows RenderDoc installation with local Vulkan replay and the Python scripting CLI. These commands were verified with RenderDoc 1.46.

```powershell
cargo build --locked
$tool = './crates/skylinevice-render-capture/Invoke-Capture.ps1'
$raster = & $tool -Mode Frame
$offscreen = & $tool -Mode Offscreen

$manifest = Get-Content -Raw $raster.Manifest | ConvertFrom-Json
$manifest.actions | Select-Object eventId, parentEventId, name, flags
$manifest.textures | Select-Object id, width, height, format
$manifest.buffers | Select-Object id, length
```

The launcher defaults to `target/debug/skylinevice.exe` and `C:\Program Files\RenderDoc`. Use `-Executable` or `-RenderDocDir` for another local build or installation. It launches `renderdoccmd capture -d <repo> -w <exe> --smoke` with `SKYLINEVICE_CAPTURE_FRAME` or `SKYLINEVICE_CAPTURE_OFFSCREEN` set to the absolute output template. The application sets the template through RenderDoc, and RenderDoc supplies the actual filename. The launcher then runs `qrenderdoc.exe --python export_capture.py` in a separate process and exits it after replay. The returned object identifies the capture, manifest, and result paths. The replay timeout defaults to 120 seconds and can be set with `-ReplayTimeoutSeconds`.

The manifest describes one captured frame, the action hierarchy, associated API events, referenced texture dimensions and formats, and buffer resource IDs and sizes. Use action `eventId` values for replay requests. Child API events are informative. Resource IDs and event IDs belong to the capture that produced the manifest. Set `manifestLimit` in the request file to raise the default limit of 10,000 rows as needed, up to 100,000. The action tree and API events share a limit. Textures and buffers each use that same number as a separate limit. The manifest includes total counts so truncation is visible.

## Capture one regular title frame

Use the current staged title PE and matching rebuilt arena DLL. Set the epoch to the regular title frame you want, using the epoch printed by the Vulkan frame-begin trace. The example uses epoch 1, the first regular epoch after startup frame 0. For the menu milestone use the epoch known to contain the actual menu.

```powershell
$stage = (Resolve-Path 'target/<current-title-stage>').Path
$capture = Join-Path (Resolve-Path target).Path "render-captures/title-menu-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Force $capture | Out-Null
$env:SKYLINEVICE_SHOW_WINDOW = '1'
$env:SKYLINEVICE_CAPTURE_TITLE_FRAME = Join-Path $capture 'menu'
$env:SKYLINEVICE_CAPTURE_TITLE_EPOCH = '1'
& 'C:/Program Files/RenderDoc/renderdoccmd.exe' capture -w -d $stage "$stage/retail.exe"
```

In the title process, the capture opens before recording on the selected epoch and closes after that same recording's Vulkan present on the existing SDL window. A busy recording bank, rollback, or failed present discards the scope. The log prints the actual `.rdc` path after RenderDoc saves it. For subsequent ordinary launches clear both capture variables. If the launcher was missing or the epoch was invalid, the log reports why frame capture was disabled. Use `Invoke-Capture.ps1 -Capture <reported.rdc>` for local replay. [Offscreen title atlas capture](../history/ps5-vulkan-atlas-capture.md)

### Debugger-launched menu: one-shot local Vulkan PNG

Use the native PNG path for the normal CDB witness. The standard menu runner sets `VK_LOADER_LAYERS_DISABLE=~implicit~`, so installing RenderDoc and setting its implicit-layer enable variable do not establish RenderDoc capture in that run. Do not change the runner or launch a second title process to capture a frame.

Build the integrated arena (`cargo build --offline --locked --release -p skylinevice-arena-host --target-dir target/arena-host`) and stage its DLL with the matching PE. In the PowerShell that runs the normal single `-Only menu` witness:

```powershell
$capture = Join-Path (Resolve-Path 'D:/SkylineVice/target').Path ('menu-png-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $capture | Out-Null
Remove-Item Env:SKYLINEVICE_CAPTURE_TITLE_FRAME, Env:SKYLINEVICE_CAPTURE_TITLE_EPOCH -ErrorAction SilentlyContinue
$env:SKYLINEVICE_CAPTURE_TITLE_PNG = Join-Path $capture 'menu.png'
$env:SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE = Join-Path $capture 'menu.trigger'
# Run the normal integrated r53-w1-boot.ps1 -Only menu ... here; tell the operator $capture.
```

Wait for `armed one-shot title PNG (waiting for operator)` in the real title output. Before triggering, require no `menu.png`. Once the menu is visible, in a second shell set `$capture` to that same directory and `$observedDraw` to the observed movie/layer/record label (one ASCII line, at most 256 bytes):

```powershell
$trigger = Join-Path $capture 'menu.trigger'
[IO.File]::WriteAllText("$trigger.pending", $observedDraw, [Text.Encoding]::ASCII)
[IO.File]::Move("$trigger.pending", $trigger)
```

The first eligible regular terminal frame after the signal copies the acquired image after its final color store (and overlay, if drawn). Its normal submission signals presentation after returning the image to `PRESENT_SRC_KHR`. A PNG is written only after that lease's successful `vkQueuePresentKHR` and exact submission fence. The save receipt includes the command-bank generation, epoch, swapchain generation and image index. As a parent acceptance check, correlate those with the real regular submit/present and ordered movie draw, open the PNG locally and confirm the actionable menu and reported extent, then leave the trigger in place through subsequent presents and require exactly one capture attempt/save and no PNG rewrite. A failed one-shot is not retried. Missing menu evidence, unsupported transfer usage/format, or no successful save means the capture is not verified. The PNG is an image of the submitted swapchain RGB pixels (alpha omitted), not a desktop screenshot, a RenderDoc trace or proof of compositor scanout.

Clear `SKYLINEVICE_CAPTURE_TITLE_PNG` and `SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE` before an ordinary launch. With no PNG path, swapchain usage, transitions and per-frame wait behavior are unchanged. Keep the PNG and correlated evidence local.

### Manual RenderDoc one-shot with launcher injection

Use this only when the target is RenderDoc-injected. Set `SKYLINEVICE_CAPTURE_TITLE_FRAME` and `SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE` in the launch environment; leave `SKYLINEVICE_CAPTURE_TITLE_EPOCH` and `SKYLINEVICE_CAPTURE_TITLE_PNG` unset. The trigger must be a fresh, absent absolute path in a private local directory. Leave it absent while the title starts. The title must already have RenderDoc injected **before Vulkan instance creation**. Setting environment variables alone does not establish injection. The operator must see `armed manual regular title frame capture (waiting for operator)` from the real process before expecting a capture.

Once the menu is visibly stable and the movie/ordered-draw evidence has been identified, publish a one-line ASCII label (at most 256 bytes) via a temp file renamed into the trigger path. The note should identify the observed movie/layer/record, not assert a future submit. For example, with `$trigger` equal to the environment value used at launch and `$observedDraw` supplied by the operator:

```powershell
[IO.File]::WriteAllText("$trigger.pending", $observedDraw, [Text.Encoding]::ASCII)
[IO.File]::Move("$trigger.pending", $trigger)
```

Prior presents cannot consume the request. The next eligible regular recording starts the capture and only a matching successful presentation saves it. Rollback or failed present leaves the request eligible; a saved capture consumes it for this process without removing any files. Keep the menu visible until the save receipt prints the `.rdc` path, submitted frame key/epoch and operator label. The label is not an engine assertion: separately correlate the actual draw at that epoch and replay the presented image to a PNG (`{"requests":[{"op":"frame"}]}`). Archive the PNG, `.rdc`, submitted key and draw identity together locally. Do not reuse the published trigger for any future boot. Clear all three capture environment variables before ordinary runs.

## Export selected raster data

This example finds the three-vertex fixture draw, queries its pipeline to find the vertex buffer, then requests artifacts from that capture. The first draw's attachment gives the triangle before the subsequent UI draws. The frame image includes all work presented to the swapchain.

```powershell
$draw = $manifest.actions | Where-Object {
    $_.flags -match 'Drawcall' -and $_.numIndices -eq 3
} | Select-Object -First 1
$settings = Join-Path $raster.OutputDirectory 'selection.json'
@{ requests = @(@{ op = 'pipeline'; event = $draw.eventId }) } |
    ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 $settings
$inspection = & $tool -Capture $raster.Capture -RequestFile $settings
$pipe = Get-Content -Raw (Join-Path $inspection.OutputDirectory '00-pipeline.json') | ConvertFrom-Json
$color = $manifest.textures | Where-Object id -eq $pipe.colorAttachments[0].resource
$vertex = $pipe.vertexBuffers[0]

@{ requests = @(
    @{ op = 'pipeline'; event = $draw.eventId; disassembly = $true }
    @{ op = 'frame' }
    @{ op = 'image'; event = $draw.eventId; attachment = 0 }
    @{ op = 'buffer'; event = $draw.eventId; resource = $vertex.resource; offset = $vertex.byteOffset; length = 60 }
    @{ op = 'mesh'; event = $draw.eventId; instance = 0; view = 0 }
    @{ op = 'pixel'; event = $draw.eventId; attachment = 0; x = [int]($color.width / 2); y = [int]($color.height / 2) }
) } | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 $settings
$exports = & $tool -Capture $raster.Capture -RequestFile $settings
Get-Content $exports.Result
```

On the verified 800×450 fixture, the vertex input is three 20-byte records with `float2` position at byte 0 and `float3` color at byte 8. The post-VS export has three 32-byte records and clip positions `(-0.75, -0.75, 0, 1)`, `(0.75, -0.75, 0, 1)`, and `(0, 0.75, 0, 1)`. The center pixel history contains the clear followed by the draw. The draw's fragment output is approximately `(0.248, 0.250, 0.501, 1)`. The recorded attachment value reflects sRGB quantization.

## Request fields and replay limits

Pass a JSON object containing `requests` and optionally `manifestLimit`. Omit `-RequestFile` for a manifest-only run. Each request uses one of the following operations. Resource strings are copied from the manifest, for example `ResourceId::239` in one observed capture.

| Operation | Fields and output |
| --- | --- |
| `pipeline` | `event` selects bound graphics and compute state. JSON includes pipeline IDs, topology, viewport/scissor slot zero, vertex bindings and attributes, attachments, and each exposed stage's shader ID, entry point, reflection signatures, and binding names. Set `disassembly` to `true` for text from the first eight available targets per stage or pass a target name from `disassemblyTargets`. RenderDoc can return a diagnostic in place of disassembly text. |
| `frame` | Optional `event` selects a Present action with a replayable destination. The default is the last action with a presented image. Outputs a PNG and sidecar JSON. |
| `image` | `event` and exactly one of `resource` or `attachment`. Use a numeric color slot or `"depth"`. Outputs a PNG and sidecar JSON. The PNG is RenderDoc's image conversion. |
| `buffer` | `event`, `resource`, explicit positive byte `length`, and optional byte `offset` (default 0). Outputs raw replay bytes and an identifying sidecar. |
| `mesh` | `event`, optional `instance` and `view` (both default 0). Outputs packed VSOut bytes with topology, stride, count, and clip-space float4 positions when RenderDoc reports that layout. Positions precede the perspective divide. |
| `pixel` | `event`, `x` and `y` in top-left-origin image coordinates, and the same selection fields as `image`. JSON contains RenderDoc's modification records, test results, and available before, shader-output, and after values. `maxRows` defaults to 256 and is capped at 4,096. An empty history means replay returned no records for that selection. |

`frame`, `image`, and `pixel` accept `mip`, `slice`, and `sample`. A resource selection starts at mip and slice 0. An attachment selection starts at the view's first mip and slice. All selections default to sample 0. Image export covers single 2D subresources with RenderDoc PNG support, up to 4,096² pixels. Pixel history requires local replay support and depends on the event, image, and replay driver. RenderDoc computes history before the exporter applies the row limit. Mesh export covers non-indexed vertex draws, up to 65,536 vertices and 16 MiB. Indexed meshes and geometry, tessellation, and mesh shader output stages are outside the exporter’s scope. Buffer reads are limited to 16 MiB per request. Disassembly is limited to 4 MiB per text file and 32 MiB per job. A request file can contain up to 32 operations and occupy up to 64 KiB.

The offscreen workload has no presented image. Use its copy destination buffer or compute dispatch event for replay. RenderDoc 1.46 lists Vulkan acceleration-structure builds and ray dispatch events in the manifest. Its Python replay state exposes no Vulkan ray pipeline or shader groups, so `pipeline` on a ray dispatch reports `unsupported`. A graphics or compute pipeline request reports bindings at the selected replay position. Vulkan shader source reconstruction, raw shader payload export, acceleration-structure export, and remote replay are outside this harness.

`result.json` reports `ok`, `unsupported`, or `error` for each operation. Unsupported selections leave other requests runnable. Invalid requests make the launcher report a failed replay after it writes results. A timeout may leave partial files in that run directory. Review status before consuming artifacts.

Captures and exports stay under the repository's ignored `target/` directory, with a new `target/render-captures/` run directory on every invocation. Treat the whole directory as local debugging data. Images, buffers, disassembly, and captures can contain proprietary payloads and should stay out of version control, chat, logs, and shared artifacts.
