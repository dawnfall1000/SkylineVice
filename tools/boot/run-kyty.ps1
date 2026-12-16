<#
.SYNOPSIS
Launch the PS5 retail title under the vendored KytyPS5 with skylinevice_arena.dll attached.

.DESCRIPTION
KytyPS5 (tools/kyty/build-kyty.ps1) maps and relocates the retail ELF, LLE-loads the title's
own PRXs from /app0/sce_module (libc.prx, libSceNpCppWebApi.prx: the original SELF files) and
serves the system libraries from its HLE. Before any title code runs, the SkylineVice bridge
verifies and applies the attach plan (tools/kyty/export_kyty_plan.py) and loads the arena DLL,
which owns the window, swapchain and pad input through SDL3 (Kyty's presenter is disabled).

/app0 is a staged view of the original dump (-Dump, default SKYLINEVICE_DUMP): every dump entry is
linked into -App0 and the unwrapped retail ELF the plan was exported from is linked in as
eboot.elf, so Kyty loads exactly that ELF while /app0/sce_module holds the dump's SELF PRXs.
Never point -Dump at an AnyPS5 stage (its sce_module holds converted *.guest.prx PE files).

-Pkg <file> (or a SKYLINEVICE_DUMP that names a .pkg) mounts /app0 from the game package in
place (Kyty --pkg, sv-pkgfs; nothing is extracted). -App0 is then an overlay holding only the
eboot.elf hard link (and any file deliberately placed there to replace a package member); Kyty
resolves every other /app0 path, including the LLE-loaded sce_module PRXs, from the package.
-Elf is required with a package (its eboot.bin is a SELF; the plan pins the unwrapped ELF).

-Stock runs the vendored Kyty with its own renderer (window, VideoOut, AGC GPU): no plan, no
arena DLL and none of the SKYLINEVICE_KYTY_* variables (the bridge stays inert without a plan).
This is the ground-truth run for svtrace (docs/howto/kyty-trace.md).

-Trace <dir> enables svtrace in either mode: KYTY_SVTRACE=<dir> plus -TraceChannels,
-TraceFrames, -TraceAt (flip indices) and -TraceProbes (probe spec file). The run also exports
KYTY_SVTRACE_ELF_SHA256, KYTY_SVTRACE_SV_COMMIT, KYTY_SVTRACE_KYTY_PINNED and KYTY_SVTRACE_MODE
for meta.json. Without -Trace every KYTY_SVTRACE* variable is cleared. Request a capture while it
runs with: Add-Content <dir>/control 'capture 2'.

-SaveGame <ASAV file or installed story slot> (or SKYLINEVICE_SAVE_GAME) selects a save for the
title's real Continue flow. -RunDir supplies the user's existing Player/settings profiles;
the actual process runs in a unique target/save-launches/save-* sandbox with only the selected
story entry. Original saves are not changed, and sessions are retained after shutdown/failure.
-PrepareSaveOnly validates and stages without launching anything. See docs/howto/load-savegame.md.

Logs: target/ps5-kyty-<Prefix>.log (stdout) and .log.err (stderr; arena DLL eprintln).
Kyty's sandbox directories (_TempData, _DownloadData) live in target/kyty-run.

.EXAMPLE
pwsh tools/boot/run-kyty.ps1 -Prefix dry -DryRun
pwsh tools/boot/run-kyty.ps1 -Prefix drypkg -DryRun -Pkg G:/PS5DumpV1-002/<title>.pkg -Elf _decomp/ps5-retail/eboot.elf
pwsh tools/boot/run-kyty.ps1 -Prefix r72a -TimeoutSeconds 600
pwsh tools/boot/run-kyty.ps1 -Prefix r72s -Survey -Discovery -AgcSink census/agc-cells.tsv
pwsh tools/boot/run-kyty.ps1 -Prefix stock -Stock -Trace target/svtrace/stock -TraceAt 600 -TimeoutSeconds 300
pwsh tools/boot/run-kyty.ps1 -Prefix sv -Trace target/svtrace/sv -TraceChannels agc,gpu,res -TraceFrames 2
#>
[CmdletBinding()]
param(
    [string]$Prefix = (Get-Date -Format 'MMdd-HHmmss'),
    [string]$Kyty = 'target/kyty/build/kyty_emulator.exe',
    [string]$Plan = '',
    [string]$Arena = 'target/wk-r57/release/skylinevice_arena.dll',
    # FFmpeg 7.x shared DLL directory for native AvPlayer; alternatively SV_FFMPEG_DIR.
    [string]$Ffmpeg = '',
    [string]$Elf = '',
    [string]$Dump = '',
    # Game package mounted in place as /app0 (alternative to -Dump).
    [string]$Pkg = '',
    [string]$App0 = '',
    [string]$RunDir = 'target/kyty-run',
    # Selected ASAV container (or installed SAVEDATASARCxxxx slot directory). The title loads
    # it through its normal Continue path in a private copy of the user's save/profile tree.
    [string]$SaveGame = '',
    # Headless preparation/preflight only: no package, ELF, plan, GPU or title process needed.
    [switch]$PrepareSaveOnly,
    # Map, apply and verify the plan, then exit before any title code (no window, no title run).
    [switch]$DryRun,
    # Dry-run image dump for tools/kyty/verify_kyty_plan.py dump.
    [string]$DumpImage = '',
    # Attach the survey debugger (tools/boot/ps5-survey.cdb/js) under cdb.
    [switch]$Survey,
    [string]$Cdb = '',
    # Run under cdb and execute this cdb script when the arena DLL loads (the ELF is mapped and
    # relocated then, so absolute title breakpoints can be set). The script must end with g.
    [string]$CdbScript = '',
    # Discovery mode: SKYLINEVICE_NULL_SINK=1 (survey stub-and-continue + DLL null sink).
    [switch]$Discovery,
    # SKYLINEVICE_AGC_SINK passthrough (agc-cells.tsv).
    [string]$AgcSink = '',
    # Keep Kyty's own window/VideoOut/GPU (diagnostic; fights the arena's presenter).
    [switch]$KytyPresenter,
    [int]$TimeoutSeconds = 0,
    [string[]]$KytyArgs = @(),
    # Vendored Kyty with its own renderer: no plan, no arena, no SKYLINEVICE_KYTY_* variables.
    [switch]$Stock,
    # svtrace output directory (KYTY_SVTRACE); enables the tracer.
    [string]$Trace = '',
    # KYTY_SVTRACE_CHANNELS (default in Kyty: agc,gpu,probe,res; also shader, image, all; hle is
    # opt-in only, never part of all: docs/howto/kyty-trace.md "HLE import calls").
    [string]$TraceChannels = '',
    # KYTY_SVTRACE_FRAMES: frames per capture (default 2).
    [int]$TraceFrames = 0,
    # KYTY_SVTRACE_AT: flip indices that start a capture, e.g. '600' or '600,1200'.
    [string]$TraceAt = '',
    # KYTY_SVTRACE_PROBES: probe spec file.
    [string]$TraceProbes = ''
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
function Repo([string]$path) { if ([IO.Path]::IsPathRooted($path)) { $path } else { Join-Path $repo $path } }
if (-not $PSBoundParameters.ContainsKey('SaveGame')) { $SaveGame = $env:SKYLINEVICE_SAVE_GAME }
if ($PrepareSaveOnly -and -not $SaveGame) { throw '-PrepareSaveOnly requires -SaveGame or SKYLINEVICE_SAVE_GAME' }
if ($SaveGame -and $Stock) { throw '-SaveGame uses the native input Continue path; omit -Stock' }
function New-SaveLaunch {
    $result = & py -3.12 -B (Join-Path $PSScriptRoot 'prepare_save_launch.py') `
        --save-game (Repo $SaveGame) --run-dir (Repo $RunDir) --output-parent (Join-Path $repo 'target/save-launches')
    if ($LASTEXITCODE -ne 0) { throw 'Save preparation failed; see the save launch error above. No title process was started.' }
    $result | ConvertFrom-Json
}
$saveLaunchEnvironment = @{}
foreach ($name in 'SKYLINEVICE_NATIVE_JOBS', 'SKYLINEVICE_WINDOW', 'SV_INPUT_SCRIPT') {
    $saveLaunchEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
try {
if ($PrepareSaveOnly) {
    New-SaveLaunch | ConvertTo-Json -Depth 6
    return
}
if ($SaveGame -and -not (Test-Path -LiteralPath (Repo $SaveGame))) {
    throw "Save path not found: $SaveGame. Pass an ASAV container (SARCxxxx or memory.dat), not a decoded JSAV."
}
if ($Stock -and ($DryRun -or $DumpImage -or $KytyPresenter -or $Discovery -or $AgcSink -or $CdbScript)) {
    throw '-Stock runs Kyty without the bridge: -DryRun, -DumpImage, -KytyPresenter, -Discovery, -AgcSink and -CdbScript need the plan'
}
. (Join-Path $PSScriptRoot '../dump-path.ps1')
if ($Pkg -and $Dump) { throw 'pass -Dump or -Pkg, not both' }
$Dump = Get-SkylineViceDumpRoot $(if ($Pkg) { $Pkg } else { $Dump })
$fromPackage = Test-SkylineViceDumpPackage $Dump
$env:SKYLINEVICE_DUMP = $Dump
if ($fromPackage -and -not $env:SKYLINEVICE_PKGFS_INDEX) {
    # Explicit sv-pkgfs sidecar (built on first open, revalidated by size/mtime/header hash).
    # Kyty, sv_core::dump and dump_path.py share it; it never lives next to the package.
    $env:SKYLINEVICE_PKGFS_INDEX = Join-Path $repo "target/pkgfs-cache/$([IO.Path]::GetFileName($Dump)).svidx"
    New-Item -ItemType Directory -Force -Path (Split-Path $env:SKYLINEVICE_PKGFS_INDEX) | Out-Null
}
if (-not $Elf -and $fromPackage) { throw "-Elf is required with a package ($Dump): pass the unwrapped retail ELF" }
$Elf = if ($Elf) { Repo $Elf } else { Join-Path $Dump 'eboot.elf' }
if (-not (Test-Path -LiteralPath $Elf -PathType Leaf)) {
    throw "Missing unwrapped ELF $Elf. Unwrap the SKYLINEVICE_DUMP eboot.bin first, or pass -Elf."
}
$elfHash = (Get-FileHash -LiteralPath $Elf -Algorithm SHA256).Hash.ToLowerInvariant()
if (-not $Plan) { $Plan = "target/kyty-plan/$elfHash.svkp" }
if (-not $App0) { $App0 = if ($fromPackage) { "target/kyty-app0/$elfHash-pkg" } else { "target/kyty-app0/$elfHash" } }
$Kyty, $Plan, $Arena, $App0, $RunDir = ($Kyty, $Plan, $Arena, $App0, $RunDir) | ForEach-Object { Repo $_ }
# dump_path.py (PRX checks below) uses the sv-pkgfs build from the arena's cargo target.
if ($fromPackage -and -not $env:SKYLINEVICE_PKGFS_BIN) { $env:SKYLINEVICE_PKGFS_BIN = Split-Path $Arena }
if ($Stock) {
    if (-not (Test-Path -LiteralPath $Kyty -PathType Leaf)) { throw "missing $Kyty" }
} else {
    $symbolSidecar = [IO.Path]::ChangeExtension($Plan, '.svsym')
    $planSummary = [IO.Path]::ChangeExtension($Plan, '.json')
    foreach ($file in $Kyty, $Plan, $Arena, $symbolSidecar, $planSummary) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "missing $file" }
    }
    $metadata = Get-Content -Raw -LiteralPath $planSummary | ConvertFrom-Json
    if ($metadata.elf_sha256 -ne $elfHash) { throw "Plan $Plan does not identify ELF SHA-256 $elfHash" }
    if ((Get-FileHash -LiteralPath $symbolSidecar -Algorithm SHA256).Hash -ne $metadata.symbols_sha256) {
        throw "Symbol sidecar $symbolSidecar does not match $planSummary"
    }
    # The arena DLL loads its title symbols from here; without it every sym! lookup refuses.
    $env:SKYLINEVICE_RUNTIME_SYMBOLS = $symbolSidecar
    # Fail before title startup, not at the first movie, if native codecs were not staged.
    if (-not $DryRun) {
        $codecDir = Join-Path (Split-Path $Arena) 'audio-codecs'
        $codecSource = if ($Ffmpeg) { Repo $Ffmpeg } elseif ($env:SV_FFMPEG_DIR) { $env:SV_FFMPEG_DIR } else { $codecDir }
        & (Join-Path $PSScriptRoot '../kyty/stage-native-audio.ps1') -Source $codecSource -Destination $codecDir
        $env:SV_FFMPEG_DIR = $codecDir
    }
}
foreach ($prx in 'libc.prx', 'libSceNpCppWebApi.prx') {
    $item = Get-SkylineViceDumpItem $Dump "sce_module/$prx"
    $shown = if ($fromPackage) { "$Dump!/sce_module/$prx" } else { Join-Path $Dump "sce_module/$prx" }
    if (-not $item -or $item.IsDir) { throw "missing original SELF $shown" }
    $magic = Read-SkylineViceDumpBytes $Dump "sce_module/$prx" 0 2
    if ($magic[0] -eq 0x4D -and $magic[1] -eq 0x5A) { throw "$shown is a converted PE; use the original dump" }
}

# Prepare only after the executable/plan/assets preflight. Kyty uses cwd/_SaveData: the
# source RunDir is NEVER overwritten or redirected with a junction. Each invocation gets its
# own retained sandbox, including autosaves made by the title after entering the world.
if ($SaveGame) {
    $saveLaunch = New-SaveLaunch
    $RunDir = $saveLaunch.run_dir
    # The stock render-job prologue dereferences the absent console context (08BD2177).
    # A save launch always uses the real native dispatcher, not the diagnostic observe mode.
    $env:SKYLINEVICE_NATIVE_JOBS = '1'
    if (-not $env:SKYLINEVICE_WINDOW) { $env:SKYLINEVICE_WINDOW = 'windowed' }
    if (-not $env:SV_INPUT_SCRIPT) { $env:SV_INPUT_SCRIPT = Join-Path $PSScriptRoot 'input-advance-landing.txt' }
    else { $env:SV_INPUT_SCRIPT = Repo $env:SV_INPUT_SCRIPT }
    if (-not (Test-Path -LiteralPath $env:SV_INPUT_SCRIPT -PathType Leaf)) {
        throw "Missing input script $env:SV_INPUT_SCRIPT. Save sandbox retained at $RunDir; use tools/boot/input-advance-landing.txt."
    }
    Write-Host "save prepared: $($saveLaunch.selected_slot) '$($saveLaunch.display_name)' (not yet decoded by title)"
    Write-Host "private run/save directory: $RunDir; receipt: $($saveLaunch.manifest)"
}

# 1. /app0 view: the dump's entries plus the plan's ELF as eboot.elf. With a package the view is
#    an overlay: eboot.elf only (stale links are removed; real files are deliberate replacements).
New-Item -ItemType Directory -Force -Path $App0, $RunDir | Out-Null
if ($fromPackage) {
    foreach ($entry in Get-ChildItem -LiteralPath $App0 -Force) {
        if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            Remove-Item -LiteralPath $entry.FullName -Force -Recurse:$false
        } elseif ($entry.Name -ne 'eboot.elf') {
            Write-Host "overlay replaces package member: $($entry.Name)"
        }
    }
} else {
    foreach ($entry in Get-ChildItem -LiteralPath $Dump -Force) {
        $link = Join-Path $App0 $entry.Name
        if (Test-Path -LiteralPath $link) { continue }
        if ($entry.PSIsContainer) {
            New-Item -ItemType Junction -Path $link -Target $entry.FullName | Out-Null
        } else {
            New-Item -ItemType SymbolicLink -Path $link -Target $entry.FullName | Out-Null
        }
    }
}
$eboot = Join-Path $App0 'eboot.elf'
if (-not (Test-Path -LiteralPath $eboot) -or (Get-FileHash -LiteralPath $eboot -Algorithm SHA256).Hash -ne $elfHash) {
    Remove-Item -LiteralPath $eboot -Force -ErrorAction SilentlyContinue
    try { New-Item -ItemType HardLink -Path $eboot -Target $Elf | Out-Null }
    catch { Copy-Item -LiteralPath $Elf -Destination $eboot }
}

# 2. Bridge environment (tools/kyty/bridge/sv_kyty_bridge.h); -Stock clears all of it.
if ($Stock) {
    Get-ChildItem env: | Where-Object { $_.Name -like 'SKYLINEVICE_KYTY_*' } |
        ForEach-Object { Remove-Item -LiteralPath "env:$($_.Name)" }
    $env:SKYLINEVICE_RUNTIME_SYMBOLS = $null
} else {
    $env:SKYLINEVICE_KYTY_PLAN = $Plan
    $env:SKYLINEVICE_KYTY_ARENA = $Arena
    $env:SKYLINEVICE_KYTY_DRY_RUN = if ($DryRun) { '1' } else { $null }
    $env:SKYLINEVICE_KYTY_DUMP = if ($DryRun -and $DumpImage) { Repo $DumpImage } else { $null }
    $env:SKYLINEVICE_KYTY_PRESENTER = if ($KytyPresenter) { 'kyty' } else { $null }
    $env:SKYLINEVICE_NULL_SINK = if ($Discovery) { '1' } else { $env:SKYLINEVICE_NULL_SINK }
    if ($AgcSink) { $env:SKYLINEVICE_AGC_SINK = Repo $AgcSink }
    $env:PATH = "$(Split-Path $Arena);$env:PATH"
}

# 2b. svtrace (docs/howto/kyty-trace.md), read by Kyty and, in bridge mode, by the arena.
Get-ChildItem env: | Where-Object { $_.Name -like 'KYTY_SVTRACE*' } |
    ForEach-Object { Remove-Item -LiteralPath "env:$($_.Name)" }
if ($Trace) {
    $traceDir = Repo $Trace
    New-Item -ItemType Directory -Force -Path $traceDir | Out-Null
    $env:KYTY_SVTRACE = $traceDir
    if ($TraceChannels) { $env:KYTY_SVTRACE_CHANNELS = $TraceChannels }
    if ($TraceFrames -gt 0) { $env:KYTY_SVTRACE_FRAMES = "$TraceFrames" }
    if ($TraceAt) { $env:KYTY_SVTRACE_AT = $TraceAt }
    if ($TraceProbes) {
        $probes = Repo $TraceProbes
        if (-not (Test-Path -LiteralPath $probes -PathType Leaf)) { throw "missing probe spec $probes" }
        $env:KYTY_SVTRACE_PROBES = (Resolve-Path -LiteralPath $probes).Path
    }
    $env:KYTY_SVTRACE_MODE = if ($Stock) { 'stock' } else { 'bridge' }
    $env:KYTY_SVTRACE_ELF_SHA256 = $elfHash
    $svCommit = git -C $repo rev-parse HEAD 2>$null
    if ($LASTEXITCODE -eq 0 -and $svCommit) { $env:KYTY_SVTRACE_SV_COMMIT = $svCommit }
    $pinnedFile = Join-Path $repo 'third_party/KytyPS5/PINNED'
    if (Test-Path -LiteralPath $pinnedFile) {
        $pinnedCommit = (Get-Content -LiteralPath $pinnedFile | Where-Object { $_ -match '^commit ' }) -replace '^commit ', ''
        if ($pinnedCommit) { $env:KYTY_SVTRACE_KYTY_PINNED = $pinnedCommit }
    }
    Write-Host "svtrace: $traceDir (mode $env:KYTY_SVTRACE_MODE; capture on demand: Add-Content '$traceDir/control' 'capture 2')"
}

$arguments = @('--game', "`"$eboot`"", '--no-splash')
if ($fromPackage) { $arguments += @('--pkg', "`"$Dump`"") }
$arguments += $KytyArgs
$log = Join-Path $repo "target/ps5-kyty-$Prefix.log"
Write-Host "KytyPS5: $Kyty $($arguments -join ' ')"
if ($Stock) {
    Write-Host "STOCK Kyty (own renderer, no plan/arena); logs $log(.err)"
} else {
    Write-Host "plan $Plan; arena $Arena; logs $log(.err)$(if ($DryRun) { '; DRY RUN' })"
}

# Only the plain runner can observe its own Kyty child after launch.
$heartbeatStacks = $env:SKYLINEVICE_HEARTBEAT_STACKS -eq '1' -and !$Survey -and !$CdbScript
if ($heartbeatStacks) {
    . (Join-Path $PSScriptRoot 'heartbeat-stacks.ps1')
}
if ($Survey -or $CdbScript -or $heartbeatStacks) {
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
}

if ($CdbScript) {
    # 3c. Trace launch: plain cdb, caller's script armed at arena load. Output (cdb, title stdout
    #     and arena stderr) goes to the one log.
    $script = (Resolve-Path -LiteralPath (Repo $CdbScript)).Path.Replace('\', '/')
    $root = Join-Path $RunDir 'ps5-kyty-trace-root.cdb'
    $module = [IO.Path]::GetFileNameWithoutExtension($Arena)
    Set-Content -LiteralPath $root -Encoding ascii -Value @("sxe -c `"`$`$><$script`" ld:$module", 'g')
    $cdbArgs = @('-G', '-cf', "`"$root`"", "`"$Kyty`"") + $arguments
    $process = Start-Process -FilePath $Cdb -ArgumentList $cdbArgs -WorkingDirectory $RunDir -PassThru -NoNewWindow `
        -RedirectStandardOutput $log -RedirectStandardError "$log.err"
    $exited = if ($TimeoutSeconds -gt 0) { $process.WaitForExit($TimeoutSeconds * 1000) } else { $process.WaitForExit(); $true }
    if (-not $exited) {
        Write-Host "timeout after $TimeoutSeconds s; stopping cdb and Kyty"
        # Kill only this debugger's process tree, never another worker's title session.
        & taskkill.exe /PID $process.Id /T /F | Out-Host
    }
    return
}

if ($Survey) {
    # 3a. Survey debugger: stage the profile and script beside a root profile, run through the
    #     standard survey runner (it parses the log and writes the summary).
    $titleStartup = Join-Path $repo 'tools/boot'  # survey profile, script and runner live in tools/boot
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

# 3b. Plain launch. Never reuse command files across boots of the same prefix.
$drawLaunch = @{}
if ($env:SV_DRAW_BREAK) {
    if ($Prefix -cnotmatch '\A[A-Za-z0-9_.-]+\z' -or $Prefix -in '.', '..') { throw 'Invalid draw break prefix' }
    $id = [Guid]::NewGuid().ToString('N')
    $root = Join-Path $repo "target/draw-breaks/$Prefix"
    $dir = [IO.Directory]::CreateDirectory((Join-Path $root $id))
    $temp = Join-Path $root "$id.tmp"
    [IO.File]::WriteAllText($temp, $id)
    [IO.File]::Move($temp, (Join-Path $root 'current.txt'), $true)
    $drawLaunch.Environment = @{ SV_DRAW_BREAK_DIR = $dir.FullName }
    Write-Host "Draw break session $id filter $env:SV_DRAW_BREAK"
}
$process = Start-Process @drawLaunch -FilePath $Kyty -ArgumentList $arguments -WorkingDirectory $RunDir -PassThru -NoNewWindow `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$exited = if ($heartbeatStacks) {
    Wait-KytyHeartbeatStacks -Process $process -Log $log -Cdb $Cdb -TimeoutSeconds $TimeoutSeconds
} elseif ($TimeoutSeconds -gt 0) {
    $process.WaitForExit($TimeoutSeconds * 1000)
} else {
    $process.WaitForExit()
    $true
}
if (-not $exited) {
    Write-Host "timeout after $TimeoutSeconds s; stopping Kyty"
    Stop-Process -Id $process.Id -Force
    $process.WaitForExit()
}
Write-Host "exit code $($process.ExitCode)"
if ($SaveGame) {
    Write-Host "save session retained: $RunDir (original save unchanged)"
    if ($process.ExitCode -ne 0 -and $exited) {
        Write-Warning "Title exited before a clean shutdown. Inspect $log and $log.err; save preflight is not proof of body decode or in-game readiness. Session receipt: $($saveLaunch.manifest)"
    }
}
Get-Content -LiteralPath $log, "$log.err" -ErrorAction SilentlyContinue | Select-String -SimpleMatch 'SkylineVice' | Select-Object -Last 20 |
    ForEach-Object { $_.Line }
exit $process.ExitCode
} finally {
    # Also restore on debugger/survey return and errors when called with & in an existing
    # PowerShell session. A later normal launch must not inherit our scripted Continue input.
    if ($SaveGame) {
        foreach ($name in $saveLaunchEnvironment.Keys) {
            [Environment]::SetEnvironmentVariable($name, $saveLaunchEnvironment[$name], 'Process')
        }
    }
}
