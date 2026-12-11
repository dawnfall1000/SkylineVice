# Explicit opt-in; this runner submits real Vulkan work.
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$sdkBin = 'D:/VulkanSDK/1.4.363.1/Bin'

function Resolve-RasterTool($setting, $name) {
    $configured = [Environment]::GetEnvironmentVariable($setting, 'Process')
    if ($configured) {
        return (Get-Command $configured -CommandType Application -ErrorAction Stop).Source
    }
    $candidates = @((Join-Path $sdkBin "$name.exe"))
    if ($env:VULKAN_SDK) { $candidates += (Join-Path $env:VULKAN_SDK "Bin/$name.exe") }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
    }
    return (Get-Command $name -CommandType Application -ErrorAction Stop).Source
}

function Invoke-Checked($exe, [string[]]$arguments) {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { throw "$exe failed (exit $LASTEXITCODE): $arguments" }
}

$variables = @('CARGO_TARGET_DIR', 'SV_RASTER_OUTPUT', 'SV_RASTER_SPIRV_DIR', 'SV_GLSLANG', 'SV_SPIRV_VAL', 'VK_ADD_LAYER_PATH')
$previous = @{}
foreach ($name in $variables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$shaderDir = $null
Push-Location $root
try {
    if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $root 'target/native-raster' }
    if (![IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) {
        $env:CARGO_TARGET_DIR = Join-Path $root $env:CARGO_TARGET_DIR
    }
    $env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)
    if (!$env:SV_RASTER_OUTPUT) {
        $env:SV_RASTER_OUTPUT = Join-Path $env:CARGO_TARGET_DIR 'textured_geometry_depth_and_transforms.ppm'
    } elseif (![IO.Path]::IsPathRooted($env:SV_RASTER_OUTPUT)) {
        $env:SV_RASTER_OUTPUT = [IO.Path]::GetFullPath((Join-Path $root $env:SV_RASTER_OUTPUT))
    }

    $env:SV_GLSLANG = Resolve-RasterTool 'SV_GLSLANG' 'glslangValidator'
    $env:SV_SPIRV_VAL = Resolve-RasterTool 'SV_SPIRV_VAL' 'spirv-val'
    if (!$env:VK_LAYER_PATH) {
        $layerBins = @((Split-Path -Parent $env:SV_GLSLANG), (Split-Path -Parent $env:SV_SPIRV_VAL), $sdkBin)
        if ($env:VULKAN_SDK) { $layerBins += (Join-Path $env:VULKAN_SDK 'Bin') }
        foreach ($bin in $layerBins) {
            if (Test-Path -LiteralPath (Join-Path $bin 'VkLayer_khronos_validation.json') -PathType Leaf) {
                $env:VK_ADD_LAYER_PATH = (@($bin, $env:VK_ADD_LAYER_PATH) | Where-Object { $_ }) -join ';'
                break
            }
        }
    }
    $shaderDir = Join-Path $env:CARGO_TARGET_DIR ("fixture-shaders-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $shaderDir -Force | Out-Null
    $env:SV_RASTER_SPIRV_DIR = $shaderDir
    foreach ($stage in @('vert', 'frag')) {
        $source = Join-Path $root "crates/sv-prim/tests/native_raster_shaders/fixture.$stage"
        $module = Join-Path $shaderDir "fixture.$stage.spv"
        Invoke-Checked $env:SV_GLSLANG @('-V', '--target-env', 'vulkan1.3', '-o', $module, $source)
        Invoke-Checked $env:SV_SPIRV_VAL @('--target-env', 'vulkan1.3', $module)
    }

    & cargo test -p sv-prim --test native_raster_device -- --ignored --nocapture --exact textured_geometry_depth_and_transforms 2>&1 | Tee-Object -Variable testOutput
    if ($LASTEXITCODE -ne 0) { throw "Native raster device test failed: $LASTEXITCODE" }
    if (($testOutput -join "`n") -notmatch 'test result: ok\. 1 passed; 0 failed;') {
        throw 'Native raster acceptance test did not run exactly once'
    }
} finally {
    if ($shaderDir -and (Test-Path -LiteralPath $shaderDir)) {
        Remove-Item -LiteralPath $shaderDir -Recurse -Force
    }
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
    Pop-Location
}
