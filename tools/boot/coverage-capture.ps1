# One-boot execution-coverage capture around the existing boot runner.
#
# Runs a *derived copy* of tools/boot/run-menu-batch.ps1. Only cdb and the retail.exe it debugs run under
# DynamoRIO; the client is inert in cdb. The derived runner also patches the staged CDB profile
# so DR's handled first-chance faults do not abort the capture. The normal runner is not touched.
#   pwsh -File tools/boot/coverage-capture.ps1 -Batch cov1 -RegularUi -TraceStartupJoin
#
# TTD (TTD.exe / tttracer.exe) needs administrator rights on this machine, so DynamoRIO is used.
# Output: target/census/coverage/<Batch>/svcov.log.<pid>, then coverage_resolve.py writes
# target/census/observed_indirect.tsv / observed_producers.tsv and re-runs census_join.py.
#
# Cost: block coverage is recorded when DR builds a block (no per-execution cost). Each execution of
# an instrumented indirect site costs one clean call; -Sites limits that to the unresolved list.
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory)][string]$Batch,
    [string]$Runner = 'tools/boot/run-menu-batch.ps1',
    [string]$DrRoot = 'target/tools/dynamorio',
    [string]$Client = 'target/tools/svcov/svcov.dll',
    [string]$App = 'retail.exe',
    [string]$CensusDir = 'target/census',
    [switch]$AllIndirect,          # instrument every indirect branch in the main module, not just the unresolved list
    [switch]$Rets,                # also record returns
    [switch]$Build,               # (re)build the client first
    [switch]$Install,             # download DynamoRIO into -DrRoot if missing (about 470 MB download)
    [switch]$Cdb,                 # old mode: run the title under cdb (software breakpoints do not survive DR's code cache)
    [int]$TimeoutSec = 240,       # wall-clock limit for the no-debugger run
    [string]$DirectExe,           # run this exe directly under drrun (e.g. the synthetic test), skipping the runner
    [string[]]$DirectArgs = @(),
    [switch]$NoResolve,
    [switch]$NoJoin,              # resolve only; do not re-run census_join.py
    [string]$Bias = '0x10000',    # staged PE RVA minus ELF VA
    [Parameter(ValueFromRemainingArguments)][string[]]$RunnerArgs = @()
)
$ErrorActionPreference = 'Stop'
$repo = (Get-Location).Path
function Full([string]$p) { if ([IO.Path]::IsPathRooted($p)) { $p } else { Join-Path $repo $p } }
$drRootF = Full $DrRoot; $clientF = Full $Client; $runnerF = Full $Runner; $censusF = Full $CensusDir
$drrun = Join-Path $drRootF 'bin64/drrun.exe'

if (-not (Test-Path $drrun)) {
    if (-not $Install) { throw "DynamoRIO not found at $drRootF. Re-run with -Install." }
    $url = 'https://github.com/DynamoRIO/dynamorio/releases/download/cronbuild-11.92.20784/DynamoRIO-Windows-11.92.20784.zip'
    $tmp = Join-Path $repo 'target/tools/dynamorio-dl'
    New-Item -ItemType Directory -Force $tmp | Out-Null
    Invoke-WebRequest $url -OutFile (Join-Path $tmp 'dr.zip')
    Expand-Archive (Join-Path $tmp 'dr.zip') (Join-Path $tmp 'x') -Force
    $src = Get-ChildItem (Join-Path $tmp 'x') | Select-Object -First 1
    foreach ($d in 'bin64', 'lib64/release', 'lib64/debug', 'lib32/release', 'lib32/debug', 'ext/lib64/release', 'include', 'ext/include') {
        New-Item -ItemType Directory -Force (Join-Path $drRootF (Split-Path $d)) | Out-Null
        Copy-Item (Join-Path $src.FullName $d) (Join-Path $drRootF (Split-Path $d)) -Recurse -Force
    }
    Copy-Item (Join-Path $src.FullName 'lib64/*') (Join-Path $drRootF 'lib64') -Include *.dll, *.lib -Force
    Copy-Item (Join-Path $src.FullName 'lib32/drpreinject.dll') (Join-Path $drRootF 'lib32') -Force  # drrun warns without it
    Remove-Item $tmp -Recurse -Force
}
if ($Build -or -not (Test-Path $clientF)) {
    & (Join-Path $PSScriptRoot '../title-startup/coverage/build.ps1') -DrRoot $drRootF -Out (Split-Path $clientF) | Out-Null
}
if (-not (Test-Path $clientF)) { throw "client missing: $clientF" }

$out = Join-Path $censusF "coverage/$Batch"
if (Test-Path $out) { throw "capture directory already exists: $out" }
New-Item -ItemType Directory -Force $out | Out-Null

$sitesArg = ''
if (-not $AllIndirect) {
    $sitesFile = Join-Path $out 'sites.txt'
    py -3.12 (Join-Path $PSScriptRoot '../census/coverage_resolve.py') sites --census-dir $censusF --bias $Bias --out $sitesFile
    if ($LASTEXITCODE) { throw 'could not build the unresolved-site list' }
    $sitesArg = " -sites '$($sitesFile.Replace('\', '/'))'"
}
$retsArg = if ($Rets) { ' -rets' } else { '' }
$prefix = "& '$($drrun.Replace('\', '/'))' -late -c '$($clientF.Replace('\', '/'))' -app $App$sitesArg$retsArg -out '$((Join-Path $out 'svcov.log').Replace('\', '/'))' -- "

$direct = (Join-Path $PSScriptRoot '../title-startup/coverage/run-direct.ps1').Replace("'", "''")
function DirectCall([string]$exe, [string]$log) {
    $sa = if ($sitesArg) { " -Sites '" + (Join-Path $out 'sites.txt').Replace('\', '/') + "'" } else { '' }
    "& '$direct' -DrRun '$($drrun.Replace('\', '/'))' -Client '$($clientF.Replace('\', '/'))' -Out '$((Join-Path $out 'svcov.log').Replace('\', '/'))' -App $App -Exe $exe -LogPath $log -TimeoutSec $TimeoutSec$sa$(if ($Rets) { ' -Rets' })"
}
if ($DirectExe) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $exeF = (Resolve-Path $DirectExe).Path
    $ea = @(); if ($DirectArgs.Count) { $ea = @('-ExeArgs', ($DirectArgs -join ',')) }
    $sa = @(); if ($sitesArg) { $sa = @('-Sites', (Join-Path $out 'sites.txt')) }
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot '../title-startup/coverage/run-direct.ps1') -DrRun $drrun -Client $clientF -Out (Join-Path $out 'svcov.log') `
        -App (Split-Path $exeF -Leaf) -Exe $exeF -LogPath (Join-Path $out 'run.log') -TimeoutSec $TimeoutSec @ea @sa
    $rc = $LASTEXITCODE
    Write-Output "direct exit=$rc elapsed=$([int]$sw.Elapsed.TotalSeconds)s capture=$out"
    if (-not $NoResolve) {
        py -3.12 (Join-Path $PSScriptRoot '../census/coverage_resolve.py') resolve (Join-Path $out 'svcov.log.*') --census-dir $censusF --bias $Bias --app (Split-Path $exeF -Leaf) --no-join
    }
    exit $rc
}

# Patch the generated profile immediately before the single CDB launch,
# after the runner has inserted the selected failure snapshot and witnesses.
$text = Get-Content -LiteralPath $runnerF -Raw
$rx = [regex]'(?m)^([ \t]*)&\s+\$cdb[ \t]+'
if ($rx.Matches($text).Count -ne 1) { throw 'runner has no unique `& $cdb` launch; refusing to derive a coverage copy' }
$patchAv = (Join-Path $PSScriptRoot '../title-startup/coverage/patch-av.ps1').Replace("'", "''")
$patchLine = "& '$patchAv' -ProfilePath (Join-Path (Get-Location) 'ps5-menu.cdb')"
if ($Cdb) {
    $derived = $rx.Replace($text, { param($m)
        $indent = $m.Groups[1].Value
        $indent + $patchLine + [Environment]::NewLine + $indent + $prefix + '$cdb '
    })
} else {
    # Replace the whole cdb statement (one line) with a debugger-free drrun launch in the stage directory.
    $line = [regex]'(?m)^([ \t]*)&\s+\$cdb[ \t].*$'
    $derived = $line.Replace($text, { param($m)
        $m.Groups[1].Value + (DirectCall '.\retail.exe' '"../ps5-menu-$Batch.log"')
    })
}
# Keep generated source in the capture directory, but preserve the original source root.
$runnerRoot = (Split-Path $runnerF).Replace("'", "''")
$derived = $derived.Replace('$PSScriptRoot', "'$runnerRoot'")
$derivedF = Join-Path $out 'run-menu-batch.coverage.ps1'
Set-Content -LiteralPath $derivedF -Value $derived -Encoding UTF8

$sw = [Diagnostics.Stopwatch]::StartNew()
& pwsh -NoProfile -ExecutionPolicy Bypass -File $derivedF -Batch $Batch @RunnerArgs
$rc = $LASTEXITCODE
Write-Output "runner exit=$rc elapsed=$([int]$sw.Elapsed.TotalSeconds)s capture=$out"
Remove-Item -LiteralPath $derivedF -Force -ErrorAction SilentlyContinue

if (-not $NoResolve) {
    py -3.12 (Join-Path $PSScriptRoot '../census/coverage_resolve.py') resolve (Join-Path $out 'svcov.log.*') --census-dir $censusF --bias $Bias --app $App $(if ($NoJoin) { '--no-join' })
    if ($LASTEXITCODE) { Write-Warning "coverage_resolve exit $LASTEXITCODE" }
}
exit $rc
