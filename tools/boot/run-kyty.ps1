<#
.SYNOPSIS
Launch the PS5 retail title under the vendored KytyPS5 with skylinevice_arena.dll attached.

.DESCRIPTION
KytyPS5 (tools/kyty/build-kyty.ps1) maps and relocates the retail ELF, LLE-loads the title's
own PRXs from /app0/sce_module (libc.prx, libSceNpCppWebApi.prx: the original SELF files) and
serves the system libraries from its HLE. Before any title code runs, the SkylineVice bridge
verifies and applies the attach plan (tools/kyty/export_kyty_plan.py) and loads the arena DLL,
which owns the window, swapchain and pad input through SDL3 (Kyty's presenter is disabled).

/app0 is a staged view of the original dump (-Dump, default G:/GTAVIPS5): every dump entry is
linked into -App0 and the unwrapped retail ELF the plan was exported from is linked in as
eboot.elf, so Kyty loads exactly that ELF while /app0/sce_module holds the dump's SELF PRXs.
Never point -Dump at an AnyPS5 stage (its sce_module holds converted *.guest.prx PE files).

Logs: target/ps5-kyty-<Prefix>.log (stdout) and .log.err (stderr; arena DLL eprintln).
Kyty's sandbox directories (_TempData, _DownloadData) live in target/kyty-run.

.EXAMPLE
pwsh tools/boot/run-kyty.ps1 -Prefix dry -DryRun
pwsh tools/boot/run-kyty.ps1 -Prefix r72a -TimeoutSeconds 600
pwsh tools/boot/run-kyty.ps1 -Prefix r72s -Survey -Discovery -AgcSink census/agc-cells.tsv
#>
[CmdletBinding()]
param(
    [string]$Prefix = (Get-Date -Format 'MMdd-HHmmss'),
    [string]$Kyty = 'target/kyty/build/kyty_emulator.exe',
    [string]$Plan = 'target/kyty-plan/retail.svkp',
    [string]$Arena = 'target/wk-r57/release/skylinevice_arena.dll',
    [string]$Elf = '_decomp/ps5-retail/eboot.elf',
    [string]$Dump = 'G:/GTAVIPS5',
    [string]$App0 = 'target/kyty-app0',
    [string]$RunDir = 'target/kyty-run',
    # Map, apply and verify the plan, then exit before any title code (no window, no title run).
    [switch]$DryRun,
    # Dry-run image dump for tools/kyty/verify_kyty_plan.py dump.
    [string]$DumpImage = '',
    # Attach the survey debugger (tools/title-startup/ps5-survey.cdb/js) under cdb.
    [switch]$Survey,
    [string]$Cdb = '',
    # Discovery mode: SKYLINEVICE_NULL_SINK=1 (survey stub-and-continue + DLL null sink).
    [switch]$Discovery,
    # SKYLINEVICE_AGC_SINK passthrough (agc-cells.tsv).
    [string]$AgcSink = '',
    # Keep Kyty's own window/VideoOut/GPU (diagnostic; fights the arena's presenter).
    [switch]$KytyPresenter,
    [int]$TimeoutSeconds = 0,
    [string[]]$KytyArgs = @()
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
function Repo([string]$path) { if ([IO.Path]::IsPathRooted($path)) { $path } else { Join-Path $repo $path } }
$Kyty, $Plan, $Arena, $Elf, $App0, $RunDir = ($Kyty, $Plan, $Arena, $Elf, $App0, $RunDir) | ForEach-Object { Repo $_ }
foreach ($file in $Kyty, $Plan, $Arena, $Elf) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "missing $file" }
}
foreach ($prx in 'libc.prx', 'libSceNpCppWebApi.prx') {
    $path = Join-Path $Dump "sce_module/$prx"
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "missing original SELF $path" }
    $magic = [IO.File]::ReadAllBytes($path)[0..1]
    if ($magic[0] -eq 0x4D -and $magic[1] -eq 0x5A) { throw "$path is a converted PE; use the original dump" }
}

# 1. /app0 view: the dump's entries plus the plan's ELF as eboot.elf.
New-Item -ItemType Directory -Force -Path $App0, $RunDir | Out-Null
foreach ($entry in Get-ChildItem -LiteralPath $Dump -Force) {
    $link = Join-Path $App0 $entry.Name
    if (Test-Path -LiteralPath $link) { continue }
    if ($entry.PSIsContainer) {
        New-Item -ItemType Junction -Path $link -Target $entry.FullName | Out-Null
    } else {
        New-Item -ItemType SymbolicLink -Path $link -Target $entry.FullName | Out-Null
    }
}
$eboot = Join-Path $App0 'eboot.elf'
$elfHash = (Get-FileHash -LiteralPath $Elf -Algorithm SHA256).Hash
if (-not (Test-Path -LiteralPath $eboot) -or (Get-FileHash -LiteralPath $eboot -Algorithm SHA256).Hash -ne $elfHash) {
    Remove-Item -LiteralPath $eboot -Force -ErrorAction SilentlyContinue
    try { New-Item -ItemType HardLink -Path $eboot -Target $Elf | Out-Null }
    catch { Copy-Item -LiteralPath $Elf -Destination $eboot }
}

# 2. Bridge environment (tools/kyty/bridge/sv_kyty_bridge.h).
$env:SKYLINEVICE_KYTY_PLAN = $Plan
$env:SKYLINEVICE_KYTY_ARENA = $Arena
$env:SKYLINEVICE_KYTY_DRY_RUN = if ($DryRun) { '1' } else { $null }
$env:SKYLINEVICE_KYTY_DUMP = if ($DryRun -and $DumpImage) { Repo $DumpImage } else { $null }
$env:SKYLINEVICE_KYTY_PRESENTER = if ($KytyPresenter) { 'kyty' } else { $null }
$env:SKYLINEVICE_NULL_SINK = if ($Discovery) { '1' } else { $env:SKYLINEVICE_NULL_SINK }
if ($AgcSink) { $env:SKYLINEVICE_AGC_SINK = Repo $AgcSink }
$env:PATH = "$(Split-Path $Arena);$env:PATH"

$arguments = @('--game', "`"$eboot`"", '--no-splash') + $KytyArgs
$log = Join-Path $repo "target/ps5-kyty-$Prefix.log"
Write-Host "KytyPS5: $Kyty $($arguments -join ' ')"
Write-Host "plan $Plan; arena $Arena; logs $log(.err)$(if ($DryRun) { '; DRY RUN' })"

if ($Survey) {
    # 3a. Survey debugger: stage the profile and script beside a root profile, run through the
    #     standard survey runner (it parses the log and writes the summary).
    if (-not $Cdb) {
        $Cdb = @("${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe", "$env:ProgramFiles\Windows Kits\10\Debuggers\x64\cdb.exe") |
            Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $Cdb) {
            # WinDbg from the Store installs cdb inside its versioned package directory.
            # (WindowsApps itself cannot be listed; ask the package manager for the location.)
            $windbg = Get-AppxPackage Microsoft.WinDbg -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($windbg) {
                $candidate = Join-Path $windbg.InstallLocation 'amd64\cdb.exe'
                if (Test-Path -LiteralPath $candidate) { $Cdb = $candidate }
            }
        }
        if (-not $Cdb) { throw 'cdb.exe not found (pass -Cdb)' }
    }
    $titleStartup = Join-Path $repo 'tools/title-startup'
    Copy-Item (Join-Path $titleStartup 'ps5-survey.cdb'), (Join-Path $titleStartup 'ps5-survey.js') -Destination $RunDir -Force
    Set-Content -LiteralPath (Join-Path $RunDir 'ps5-kyty-root.cdb') -Value @('$$><ps5-survey.cdb', 'g') -Encoding ascii
    Push-Location $RunDir
    try {
        & (Join-Path $titleStartup 'ps5-survey-run.ps1') -Cdb $Cdb -Command '$$>a<ps5-kyty-root.cdb' `
            -LogPath $log -SummaryPath (Join-Path $repo "target/ps5-survey-kyty-$Prefix.txt") `
            -Exe $Kyty -ExeArgs ($arguments -join ' ') -MaxRunSeconds $TimeoutSeconds
    } finally { Pop-Location }
    return
}

# 3b. Plain launch.
$process = Start-Process -FilePath $Kyty -ArgumentList $arguments -WorkingDirectory $RunDir -PassThru -NoNewWindow `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$exited = if ($TimeoutSeconds -gt 0) { $process.WaitForExit($TimeoutSeconds * 1000) } else { $process.WaitForExit(); $true }
if (-not $exited) {
    Write-Host "timeout after $TimeoutSeconds s; stopping Kyty"
    Stop-Process -Id $process.Id -Force
    $process.WaitForExit()
}
Write-Host "exit code $($process.ExitCode)"
Get-Content -LiteralPath $log, "$log.err" -ErrorAction SilentlyContinue | Select-String -SimpleMatch 'SkylineVice' | Select-Object -Last 20 |
    ForEach-Object { $_.Line }
exit $process.ExitCode
