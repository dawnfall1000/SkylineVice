[CmdletBinding(DefaultParameterSetName = 'Launch')]
param(
    [Parameter(ParameterSetName = 'Launch', Mandatory)]
    [ValidateSet('Frame', 'Offscreen')]
    [string] $Mode,

    [Parameter(ParameterSetName = 'Launch')]
    [string] $Executable,

    [Parameter(ParameterSetName = 'Replay', Mandatory)]
    [string] $Capture,

    [string] $RequestFile,
    [string] $RenderDocDir = 'C:\Program Files\RenderDoc',

    [ValidateRange(1, 1800)]
    [int] $ReplayTimeoutSeconds = 120
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).ProviderPath
$target = Join-Path $repo 'target'
$drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($repo))
if ($repo.StartsWith('\\') -or $drive.DriveType -eq [IO.DriveType]::Network) {
    throw 'The repository and its target directory must be on a local drive.'
}
$qrenderdoc = (Resolve-Path -LiteralPath (Join-Path $RenderDocDir 'qrenderdoc.exe')).ProviderPath
$request = @{}
if ($RequestFile) {
    $item = Get-Item -LiteralPath $RequestFile
    if ($item.PSIsContainer -or $item.Length -gt 65536) {
        throw 'Use a JSON request file no larger than 64 KiB.'
    }
    # Validate that the file contains only request settings. The exporter separately
    # validates the operation schemas and enforces the resolved local artifact root.
    $parsed = Get-Content -Raw -LiteralPath $item.FullName | ConvertFrom-Json
    if ($parsed -isnot [pscustomobject]) {
        throw 'The request file must contain one JSON object.'
    }
    foreach ($property in $parsed.PSObject.Properties) {
        if ($property.Name -cnotin @('manifestLimit', 'requests')) {
            throw 'The request file contains unknown settings.'
        }
        $request[$property.Name] = $property.Value
    }
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$suffix = [Guid]::NewGuid().ToString('N').Substring(0, 8)
$captureRoot = Join-Path $target 'render-captures'
foreach ($directory in @($target, $captureRoot)) {
    if ((Test-Path -LiteralPath $directory) -and
        ((Get-Item -LiteralPath $directory).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Use ordinary local target and target/render-captures directories.'
    }
}
$output = Join-Path $captureRoot "$stamp-$suffix"
New-Item -ItemType Directory -Path $output -Force | Out-Null
Write-Host "Local capture/export directory: $output"

if ($PSCmdlet.ParameterSetName -eq 'Launch') {
    if (-not $Executable) {
        $Executable = Join-Path $target 'debug/skylinevice.exe'
    }
    $binary = (Resolve-Path -LiteralPath $Executable).ProviderPath
    $renderdoccmd = (Resolve-Path -LiteralPath (Join-Path $RenderDocDir 'renderdoccmd.exe')).ProviderPath
    $oldFrame = $env:SKYLINEVICE_CAPTURE_FRAME
    $oldOffscreen = $env:SKYLINEVICE_CAPTURE_OFFSCREEN
    try {
        $env:SKYLINEVICE_CAPTURE_FRAME = $null
        $env:SKYLINEVICE_CAPTURE_OFFSCREEN = $null
        $template = Join-Path $output 'capture.rdc'
        if ($Mode -eq 'Frame') {
            $env:SKYLINEVICE_CAPTURE_FRAME = $template
        } else {
            $env:SKYLINEVICE_CAPTURE_OFFSCREEN = $template
        }
        & $renderdoccmd capture -d $repo -w $binary --smoke | Out-Host
        if ($LASTEXITCODE -ne 0) {
            throw "renderdoccmd capture exited with code $LASTEXITCODE."
        }
    } finally {
        $env:SKYLINEVICE_CAPTURE_FRAME = $oldFrame
        $env:SKYLINEVICE_CAPTURE_OFFSCREEN = $oldOffscreen
    }
    $files = @(Get-ChildItem -LiteralPath $output -File -Filter '*.rdc')
    if ($files.Count -ne 1 -or $files[0].Length -eq 0) {
        throw "Expected one completed .rdc in $output. Check the smoke output and renderdoccmd diagnostics."
    }
    $Capture = $files[0].FullName
}

$capturePath = (Resolve-Path -LiteralPath $Capture).ProviderPath
if ([IO.Path]::GetExtension($capturePath) -ine '.rdc' -or
    -not $capturePath.StartsWith($target + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The capture must be an .rdc under the repository target directory.'
}
$request['capture'] = $capturePath
$job = Join-Path $output 'job.json'
$request | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $job -Encoding UTF8
$scriptPath = Join-Path $PSScriptRoot 'export_capture.py'
$oldJob = $env:SKYLINEVICE_REPLAY_JOB
$oldRepo = $env:SKYLINEVICE_REPLAY_REPO
try {
    $env:SKYLINEVICE_REPLAY_JOB = $job
    $env:SKYLINEVICE_REPLAY_REPO = $repo
    $process = Start-Process -FilePath $qrenderdoc -ArgumentList @('--python', ('"' + $scriptPath + '"')) -WindowStyle Hidden -PassThru
    try {
        if (-not $process.WaitForExit($ReplayTimeoutSeconds * 1000)) {
            $process.Kill()
            throw "RenderDoc replay timed out after $ReplayTimeoutSeconds seconds."
        }
        $result = Join-Path $output 'result.json'
        if ($process.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $result -PathType Leaf)) {
            throw "RenderDoc replay exited with code $($process.ExitCode). Check result.json in $output if it exists."
        }
    } finally {
        $process.Dispose()
    }
} finally {
    $env:SKYLINEVICE_REPLAY_JOB = $oldJob
    $env:SKYLINEVICE_REPLAY_REPO = $oldRepo
}

[pscustomobject] @{
    Capture = $capturePath
    OutputDirectory = $output
    Manifest = Join-Path $output 'manifest.json'
    Result = $result
}
