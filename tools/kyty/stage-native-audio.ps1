<# Stage the measured FFmpeg 7.x shared ABI for the native Rust media owner.
   No files are downloaded and no developer-specific source path is assumed. #>
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Source,
    [Parameter(Mandatory=$true)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$Source = (Resolve-Path -LiteralPath $Source).Path
$names = @('avutil-59.dll','swresample-5.dll','swscale-8.dll','avcodec-61.dll','avformat-61.dll')
# Preflight the complete set before copying anything. The runtime verifies major versions.
foreach ($name in $names) {
    $path = Join-Path $Source $name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "missing native audio codec $path" }
    $bytes = [IO.File]::ReadAllBytes($path)
    if ($bytes.Length -lt 64 -or $bytes[0] -ne 0x4d -or $bytes[1] -ne 0x5a) { throw "not a PE DLL: $path" }
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    if ($pe -lt 0 -or $pe + 26 -gt $bytes.Length -or [BitConverter]::ToUInt32($bytes,$pe) -ne 0x4550 -or
        [BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664) { throw "not an x64 PE DLL: $path" }
}
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
$Destination = (Resolve-Path -LiteralPath $Destination).Path
$manifest = @()
foreach ($name in $names) {
    $from = Join-Path $Source $name
    $to = Join-Path $Destination $name
    $hash = (Get-FileHash -LiteralPath $from -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not (Test-Path -LiteralPath $to) -or (Get-FileHash -LiteralPath $to -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) {
        Copy-Item -LiteralPath $from -Destination $to -Force
    }
    if ((Get-FileHash -LiteralPath $to -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) { throw "codec copy verification failed: $name" }
    $manifest += [ordered]@{name=$name; sha256=$hash; bytes=(Get-Item -LiteralPath $to).Length}
}
[ordered]@{abi='FFmpeg-7-x64'; files=$manifest} | ConvertTo-Json -Depth 4 |
    Set-Content -LiteralPath (Join-Path $Destination 'manifest.json') -Encoding utf8
Write-Host "Staged and hash-verified $($manifest.Count) native audio codec DLLs in $Destination"
