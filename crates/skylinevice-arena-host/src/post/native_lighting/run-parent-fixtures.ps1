param(
    [string]$TargetDirectory,
    [switch]$RunGpuFixture,
    [string]$DumpPath,
    [string]$ValidationLayerPath,
    [string]$SourceShaderArchive
)
$ErrorActionPreference = 'Stop'
$Repo = (& git -C $PSScriptRoot rev-parse --show-toplevel).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Cannot locate private fixture worktree' }
if ([IO.Path]::GetFullPath($Repo).TrimEnd('\','/') -eq 'D:\SkylineVice') { throw 'Do not compile/run fixtures in main tree' }
if (-not $TargetDirectory) { $TargetDirectory = Join-Path $Repo 'target' }
$TargetDirectory = [IO.Path]::GetFullPath($TargetDirectory)
if ($TargetDirectory -match '(^|[\\/])wk-r57([\\/]|$)') { throw 'Shared wk-r57 cache is forbidden' }
$RootPrefix = [IO.Path]::GetFullPath($Repo).TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar
if (-not $TargetDirectory.StartsWith($RootPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Fixture target must be inside this private worktree'
}
$env:CARGO_TARGET_DIR = $TargetDirectory
$env:CMAKE_BUILD_PARALLEL_LEVEL = '1'
if ($RunGpuFixture) {
    if (-not $DumpPath) { throw '-DumpPath must name the original local FXDB dump' }
    $env:SKYLINEVICE_DUMP = $DumpPath
    if ($ValidationLayerPath) { $env:VK_ADD_LAYER_PATH = $ValidationLayerPath }
}
Set-Location $Repo
$Manifest = Get-Content -Raw (Join-Path $PSScriptRoot 'parent-fixtures.json') | ConvertFrom-Json
# Compile first; do not infer a test executable from a stale target path.
$SavedPreference = $ErrorActionPreference
try {
    $ErrorActionPreference = 'Continue'
    $BuildLines = @(& cargo test -p skylinevice-arena-host --lib --no-run --message-format=json)
    $BuildExit = $LASTEXITCODE
} finally { $ErrorActionPreference = $SavedPreference }
if ($BuildExit -ne 0) { throw 'Private fixture compilation failed' }
$Executables = @($BuildLines | ForEach-Object {
    try { $Message = $_ | ConvertFrom-Json -ErrorAction Stop } catch { return }
    if ($Message.reason -eq 'compiler-artifact' -and $Message.target.name -eq 'skylinevice_arena' -and $Message.executable) {
        $Message.executable
    }
} | Select-Object -Unique)
if ($Executables.Count -ne 1) { throw "Expected one freshly compiled host test executable; found $($Executables.Count)" }
$Tests = @($Manifest.cpu)
if ($RunGpuFixture) { $Tests += @($Manifest.gpu) }
if ($SourceShaderArchive) {
    $env:SKYLINEVICE_LIGHTING_SOURCE_ARCHIVE = $SourceShaderArchive
    $Tests += @($Manifest.shader)
}
foreach ($Name in $Tests) {
    $Args = @('--exact', $Name, '--test-threads=1', '--nocapture')
    if ((@($Manifest.gpu) + @($Manifest.shader)) -contains $Name) { $Args += '--ignored' }
    # Windows PowerShell5.1 turns native stderr into ErrorRecords under2>&1.
    # Judge the native exit status and exact test count, not a validation line.
    $SavedPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        $Output = @(& $Executables[0] @Args 2>&1)
        $Exit = $LASTEXITCODE
    } finally { $ErrorActionPreference = $SavedPreference }
    $Text = $Output -join "`n"
    Write-Output $Text
    if ($Exit -ne 0 -or $Text -notmatch 'test result: ok\. 1 passed;') {
        throw "Fixture failed or filter did not execute exactly once: $Name (exit $Exit)"
    }
}
Write-Output "Verified $($Tests.Count) exact fixtures. GPU enabled: $([bool]$RunGpuFixture)"
