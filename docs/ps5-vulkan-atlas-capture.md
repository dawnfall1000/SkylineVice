# PS5 retail startup atlas Vulkan capture

RenderDoc 1.46 captured the real title-driven Helvetica atlas transfer on an NVIDIA GeForce RTX 5080. Normal startup of the copied semantic PE reached the retail renderer initializer at ELF `0x085434B0` (PE RVA `0x085534B0`) and the atlas producer at ELF `0x032FEF30` (PE RVA `0x0330EF30`). The native bridge accepted the retail parser descriptor and verified all `0x8000` bytes against the local embedded DDS before it called the existing renderer uploader. [Font atlas integration](ps5-startup-font-atlas-integration.md)

## Reproduce locally

Use the pinned AnyPS5 providers at revision `184c5100c16702818cf09639a47ff1b17024943a` and the existing semantic stage with its local `app0` and `libs` junctions. The input semantic PE SHA-256 is `CB2333B497BE2CCF269B3A4C51CD4599D8717BFE332D3A5970906B3A3B705CAB`. The capture runs used a byte-identical copy. Run from the repository root in PowerShell.

```powershell
cargo build --locked --release --manifest-path tools/title-startup/arena-host/Cargo.toml --target-dir target/arena-host
if ($LASTEXITCODE -ne 0) { throw 'arena-host build failed' }

$source = (Resolve-Path target/ps5-boot-native-fxdb-semantic-final).Path
$stage = Join-Path (Resolve-Path target).Path "ps5-boot-vulkan-atlas-$(Get-Date -Format yyyyMMdd-HHmmss)"
$renderdoc = 'C:/Program Files/RenderDoc/renderdoccmd.exe'
New-Item -ItemType Directory -Path $stage -ErrorAction Stop | Out-Null
Copy-Item -LiteralPath "$source/retail.exe","$source/ps5-boundary-guards.cdb" -Destination $stage
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
foreach ($dir in 'app0','libs') {
    $assets = (Get-Item -LiteralPath "$source/$dir").Target
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target $assets | Out-Null
}
Get-FileHash "$source/retail.exe","$stage/retail.exe"

$previous = $env:SKYLINEVICE_CAPTURE_TITLE_ATLAS
try {
    $env:SKYLINEVICE_CAPTURE_TITLE_ATLAS = Join-Path $stage 'title_atlas'
    & $renderdoc capture -w -d $stage "$stage/retail.exe" *> "$stage/renderdoc-launch.log"
    if ($LASTEXITCODE -ne 0) { throw 'RenderDoc launch failed' }
} finally {
    $env:SKYLINEVICE_CAPTURE_TITLE_ATLAS = $previous
}
& $renderdoc convert -f "$stage/title_atlas_capture.rdc" -o "$stage/title_atlas.xml" -c xml
```

The environment value is a RenderDoc output template. Use a fresh filename under `target` for each run. Keep the RDC and its exports local because the staging write includes retail atlas texels. RenderDoc is loaded by the launcher before the title constructs its Vulkan instance. The capture uses that instance and the same graphics queue as unarmed startup, with an offscreen target.

## Trace boundaries

| Boundary | Observed on the isolated stage |
|---|---|
| Before image creation | The Rust renderer opens the offscreen capture after descriptor and byte validation. The launch log records `title atlas capture began before Vulkan image creation`. |
| Transfer | The RDC records a `256 × 128 × 1` `VK_FORMAT_R8_UNORM` image and the host staging write. The command buffer records an undefined-to-transfer-destination barrier, one tight `vkCmdCopyBufferToImage`, then a transfer-to-`VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL` barrier. |
| Capture end | `vkQueueSubmit` and `vkWaitForFences` are the final atlas operations in the RDC. The capture saves after the fence signals, before owner retirement of staging and publication of the sampled image view and native font. |
| Expected process stop | Startup proceeds through the FXDB semantic owner to family 0, ordinal 0, `VS_AIFPassthrough_d86640b1_Wrapped`. The staged thunk's `ud2` at PE RVA `0x06F75801` raises `0xC000001D`. Its original handoff is the buffered-read return at ELF `0x085480CB`. The transfer is already saved. |

The capture covers an offscreen transfer through fence completion. It contains zero draw, dispatch, and present commands. Shader translation and rendering of a title frame remain beyond this trace.

## Verification files

In `target/ps5-boot-vulkan-atlas-capture/`, the final run produced `title_atlas_final_capture.rdc` (28,446 bytes, SHA-256 `2DA9761318AC9094B6FEE7AEA9AAE9BA554DCE5B189995DE554273718F16B8EF`), `title_atlas_final.xml` and `renderdoc-final.log`. The matching staged DLL SHA-256 is `7058001341B42E65036F2C9EAC768A3FF5468FA962306784ECFEC35A4366D4B9`. XML conversion verified the Vulkan operations and ordering directly from the saved RDC.

Independent replay exported the destination image at copy event 5 as 256 × 128 `R8_UNORM`. The 32,768-byte staging-buffer export matched the known title atlas SHA-256 `68745B44EE997005E05AEAB1A8B59BBF1E2048BD7B8B9EC8A1DFB8FDC9AC0567`. [Local replay receipt](../target/render-captures/20261201-192427-7ddcf7ce/result.json)

The unarmed control used the same stage from its working directory with `cdb -cf <absolute path to tools/title-startup/ps5-native.cdb> .\retail.exe`. Its `default-cdb.log` records the atlas producer, normal fence completion, and the same first-shader stop. The armed control without a RenderDoc launcher uses the same command with the template set. Its `absent-injection-cdb.log` records `arm title atlas capture: RenderDoc capture requested but renderdoc.dll is absent`, followed by the title's renderer pool initialization failure at PE RVA `0x03E1FB96` (`int 41h`, first-chance `0xC0000005`), before atlas creation.
