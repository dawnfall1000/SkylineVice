<#
.SYNOPSIS
  Mirror the evidence needed to continue work off-machine into a dated folder.

.DESCRIPTION
  Copies into <Destination>\evidence-<yyyyMMdd-HHmmss>\ :
    target\*.md                      (handoffs, plans, maps)
    target\census\                   (whole directory, recursive)
    target\ida-batch-*               (files and directories)
    target\wk-integ-r21\cycle.sh, map_gate.py
    baseline PE (default target\ps5-boot-current\retail.exe) -> baseline-pe\
  Writes MANIFEST.tsv (relative path, bytes, sha256) in the dated folder.
  Source files are only read; nothing under the repo is modified or deleted.

.PARAMETER Destination
  Required. Parent directory that receives the dated folder (created if missing).
.PARAMETER Repo
  Repository root holding target\ (default D:\SkylineVice).
.PARAMETER BaselinePe
  Baseline PE, absolute or relative to Repo (default target\ps5-boot-current\retail.exe).
.PARAMETER Date
  Folder stamp override (default now).
.PARAMETER SkipHash
  Skip sha256 in the manifest (large PE hashing is the slow part).
.PARAMETER WhatIf
  List what would be copied and copy nothing.

.EXAMPLE
  pwsh tools\boot\mirror-evidence.ps1 -Destination E:\mirror
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Destination,
    [string]$Repo = 'D:\SkylineVice',
    [string]$BaselinePe = 'target\ps5-boot-current\retail.exe',
    [string]$Date = (Get-Date -Format 'yyyyMMdd-HHmmss'),
    [switch]$SkipHash,
    [switch]$WhatIf
)
$ErrorActionPreference = 'Stop'
$Repo = (Resolve-Path -LiteralPath $Repo).Path
$target = Join-Path $Repo 'target'
if (-not (Test-Path -LiteralPath $target)) { throw "no target directory under $Repo" }
$pe = if ([IO.Path]::IsPathRooted($BaselinePe)) { $BaselinePe } else { Join-Path $Repo $BaselinePe }
$out = Join-Path $Destination "evidence-$Date"
if ((Test-Path -LiteralPath $out) -and (Get-ChildItem -LiteralPath $out -Force | Select-Object -First 1)) {
    throw "$out already exists and is not empty; pass a different -Date"
}

# (source, destination-relative-to-$out, recurse)
$items = New-Object System.Collections.Generic.List[object]
function Add-Item($src, $dst) { $items.Add([pscustomobject]@{ Src = $src; Dst = $dst }) }

Get-ChildItem -LiteralPath $target -Filter '*.md' -File | ForEach-Object { Add-Item $_.FullName ("target\" + $_.Name) }
$census = Join-Path $target 'census'
if (Test-Path -LiteralPath $census) {
    Get-ChildItem -LiteralPath $census -Recurse -File | ForEach-Object {
        Add-Item $_.FullName ("target\census\" + $_.FullName.Substring($census.Length).TrimStart('\'))
    }
} else { Write-Warning "missing $census" }
Get-ChildItem -LiteralPath $target -Filter 'ida-batch-*' | ForEach-Object {
    if ($_.PSIsContainer) {
        $root = $_.FullName
        Get-ChildItem -LiteralPath $root -Recurse -File | ForEach-Object {
            Add-Item $_.FullName ("target\" + (Split-Path $root -Leaf) + "\" + $_.FullName.Substring($root.Length).TrimStart('\'))
        }
    } else { Add-Item $_.FullName ("target\" + $_.Name) }
}
foreach ($n in 'cycle.sh', 'map_gate.py') {
    $p = Join-Path $target "wk-integ-r21\$n"
    if (Test-Path -LiteralPath $p) { Add-Item $p "target\wk-integ-r21\$n" } else { Write-Warning "missing $p" }
}
if (Test-Path -LiteralPath $pe) { Add-Item $pe 'baseline-pe\retail.exe' } else { Write-Warning "missing baseline PE $pe" }

Write-Host ("{0} files -> {1}" -f $items.Count, $out)
if ($WhatIf) { $items | ForEach-Object { Write-Host ("  {0} -> {1}" -f $_.Src, $_.Dst) }; return }

New-Item -ItemType Directory -Force -Path $out | Out-Null
$manifest = New-Object System.Collections.Generic.List[string]
$manifest.Add("path`tbytes`tsha256")
foreach ($it in $items) {
    $dst = Join-Path $out $it.Dst
    New-Item -ItemType Directory -Force -Path (Split-Path $dst -Parent) | Out-Null
    Copy-Item -LiteralPath $it.Src -Destination $dst -Force
    $len = (Get-Item -LiteralPath $dst).Length
    $h = if ($SkipHash) { '-' } else { (Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLower() }
    $manifest.Add("$($it.Dst)`t$len`t$h")
}
[IO.File]::WriteAllLines((Join-Path $out 'MANIFEST.tsv'), $manifest)
Write-Host "done: $out ($($items.Count) files, MANIFEST.tsv written)"
