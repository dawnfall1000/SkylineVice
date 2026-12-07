# Round-53 w1 witness driver (diagnostic, parent only): ONE reading pass = one boot per profile of the SAME unchanged build.
#   pwsh -NoProfile -File <worktree>/tools/boot/r53-w1-boot.ps1 [-Prefix r53w1] [-Seconds 600] [-Only cold1,hot]
#   pwsh -NoProfile -File <worktree>/tools/boot/r53-w1-boot.ps1 -PrepareOnly     # generate + loader-verify, no boot
# What it does (stops at the first failure):
#   1. refuses to start while any retail.exe or cdb.exe runs, or a target stage dir for this prefix exists;
#   2. hashes the staged PE and arena DLL (they must stay byte-identical for every boot of the pass);
#   3. generates the profiles for exactly that PE (r53_w1_profiles.py) and proves they load and parse
#      (r53_w1_verify.py: cdb stops at the loader break, nothing of the title runs);
#   4. for each profile: the r25 witness environment, the pad-script variables cleared, then
#      run-menu-batch-r21.ps1 -Batch <Prefix>-<profile> with -ExtraCdb <profile>,<the five small extras>;
#      the hashes are re-checked after every boot;
#   5. merges everything keyed by (pkg, site_elf, tag) with r53_w1_merge.py.
# The five extras (loaded in every profile): r50-r4 audio, r51-s6 command span, r52-u6 UI textures (+ scaleform store
# load), r51-s10 pad. A controller must be connected for the pad witness; the title needs the same user input as a
# normal witness boot.
[CmdletBinding()]
param(
    [string]$Prefix = 'r53w1',
    [ValidateRange(60, 3600)][int]$Seconds = 600,
    [string]$Worktree = 'D:/SkylineVice-wt/r53-w1',
    [string]$Stage = 'D:/SkylineVice/target/wk-integ-r21',
    [string]$ProfilesDir = 'D:/SkylineVice/target/wk-r53-w1/profiles',
    [string[]]$Only = @(),
    [string[]]$MenuFragment = @(),
    [string]$LibsOverrideDir = '',   # private dir of provider aliases hard-linked over the stage libs (stock never written)
    [switch]$NativeHot,
    [switch]$PrepareOnly
)
$ErrorActionPreference = 'Stop'
function Invoke-WitnessProfileRunner([string]$ProfileName, [scriptblock]$Run, [string]$MenuCaptureDir = '') {
    if ($ProfileName -ne 'menu') { & $Run; return }
    $names = @('SKYLINEVICE_SV_MENU_PASSES')
    if ($MenuCaptureDir) {
        $names += 'SKYLINEVICE_CAPTURE_TITLE_FRAME', 'SKYLINEVICE_CAPTURE_TITLE_EPOCH',
                  'SKYLINEVICE_CAPTURE_TITLE_PNG', 'SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE'
    }
    $previous = @{}
    foreach ($name in $names) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
    }
    try {
        $env:SKYLINEVICE_SV_MENU_PASSES = '1'
        Write-Host 'menu: enabled mounted sv-shader/binder routes for the title process'
        if ($MenuCaptureDir) {
            # A fresh directory is created, never the PNG or trigger. The title
            # must arm its manual one-shot before the operator places the signal.
            New-Item -ItemType Directory -Path $MenuCaptureDir -ErrorAction Stop | Out-Null
            Remove-Item Env:SKYLINEVICE_CAPTURE_TITLE_FRAME, Env:SKYLINEVICE_CAPTURE_TITLE_EPOCH -ErrorAction SilentlyContinue
            $env:SKYLINEVICE_CAPTURE_TITLE_PNG = Join-Path $MenuCaptureDir 'menu.png'
            $env:SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE = Join-Path $MenuCaptureDir 'menu.trigger'
            Write-Host "menu PNG: $env:SKYLINEVICE_CAPTURE_TITLE_PNG"
            Write-Host "manual trigger: $env:SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE"
            Write-Host 'Do not create the trigger until the title reports the PNG armed and the operator sees the actionable menu.'
        }
        & $Run
    } finally {
        foreach ($name in $names) {
            $value = $previous[$name]
            if ($null -eq $value) { Remove-Item "Env:$name" -ErrorAction SilentlyContinue }
            else { Set-Item "Env:$name" $value }
        }
    }
}
Set-Location D:/SkylineVice
$pe = "$Stage/retail.exe"
$dll = "$Stage/skylinevice_arena.dll"
$tools = Join-Path $Worktree 'tools/boot'
$row252 = Join-Path $Worktree 'tools/title-startup/ps5-row252-placement-witness.js'

foreach ($name in 'retail', 'cdb') {
    if (Get-Process -Name $name -ErrorAction SilentlyContinue) { throw "$name.exe is running; stop it before the witness pass" }
}
$hash0 = @{ pe = (Get-FileHash $pe -Algorithm SHA256).Hash; dll = (Get-FileHash $dll -Algorithm SHA256).Hash }
Write-Host "PE  sha256 $($hash0.pe)"
Write-Host "DLL sha256 $($hash0.dll)"

$nativeArgs = @()
if ($NativeHot) { $nativeArgs += '--native-hot' }
$selected = @($Only -split ',' | Where-Object { $_ })
$verifyArgs = @()
if ($selected.Count) { $verifyArgs = @('--only', ($selected -join ',')) }
$profileArgs = @('--row252-js', $row252) + $nativeArgs
if ($selected -contains 'menu') {
    if ($selected.Count -ne 1) { throw 'menu is a single-boot profile; select it alone' }
    $profileArgs = @('--menu')
    foreach ($fragment in $MenuFragment) {
        $profileArgs += @('--menu-fragment', (Resolve-Path -LiteralPath $fragment).Path)
    }
} elseif ($MenuFragment.Count) {
    throw '-MenuFragment requires -Only menu'
}
py -3.12 -I (Join-Path $tools 'r53_w1_profiles.py') --pe $pe --outdir $ProfilesDir @profileArgs
if ($LASTEXITCODE) { throw 'profile generation failed' }
py -3.12 -I (Join-Path $tools 'r53_w1_verify.py') --stage $Stage --profiles $ProfilesDir --report "$ProfilesDir/verify-report.tsv" @verifyArgs
if ($LASTEXITCODE) { throw 'a profile failed the loader-break verification; nothing was booted' }
$profiles = @(Get-Content (Join-Path $ProfilesDir 'profiles.txt') | Where-Object { $_ })
if ($Only.Count) { $profiles = @($profiles | Where-Object { $_ -in ($Only -split ',') }) }
if (!$profiles.Count) { throw 'no profiles selected' }
if ($PrepareOnly) { Write-Host "prepared: $($profiles -join ', ')"; return }

$extras = @(Get-Content (Join-Path $ProfilesDir 'extras.txt') | Where-Object { $_ })
foreach ($p in $profiles) {
    if (Test-Path "target/ps5-boot-native-menu-$Prefix-$p") { throw "stage target/ps5-boot-native-menu-$Prefix-$p exists" }
}
py -3.12 -I (Join-Path $tools 'r45_input_check.py') pre $pe $dll
if ($LASTEXITCODE) { throw 'staged PE is not armed for native sv-input (attach with --arm-input)' }

$libsOverride = @{}
if ($LibsOverrideDir) { $libsOverride.LibsOverrideDir = (Resolve-Path -LiteralPath $LibsOverrideDir).Path }
foreach ($p in $profiles) {
    $batch = "$Prefix-$p"
    Write-Host "=== boot $batch ($Seconds s) ==="
    foreach ($v in 'SKYLINEVICE_ROW189_VEHICLE_CUTS', 'SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET', 'SV_INPUT_NO_KEYBOARD',
                   'SV_INPUT_SCRIPT', 'APS5_PAD_SCRIPT', 'APS5_PAD_SCRIPT_LIVE') {
        Remove-Item "Env:$v" -ErrorAction SilentlyContinue
    }
    $env:SKYLINEVICE_TRACE_WITNESS = '1'          # native R25W lines (migrated hot sites)
    $env:SKYLINEVICE_TRACE_RENDERER_FRAMES = '1'
    $env:APS5_TRACE_AUDIOOUT = '1'
    $env:APS5_TRACE_AUDIOOUT2 = '1'
    $env:APS5_TRACE_AJM = '1'
    $env:SV_INPUT_RECORD = "D:/SkylineVice/target/ps5-menu-$batch.pad-record.txt"
    $env:SV_INPUT_TRACE = '1'
    $menuCaptureDir = ''
    if ($p -eq 'menu' -and $selected -contains 'menu') {
        $menuCaptureDir = Join-Path 'D:/SkylineVice/target' ('menu-png-' + [guid]::NewGuid().ToString('N'))
    }
    Invoke-WitnessProfileRunner $p {
        & ./target/wk-integ-r21/run-menu-batch-r21.ps1 -Batch $batch -Survey -MinRunSeconds $Seconds -MaxRunSeconds $Seconds `
            -PrebuiltPe $pe -PrebuiltDll $dll -LibsDir "$Stage/libs" @libsOverride -TraceAudio `
            -ExtraCdb (@("$ProfilesDir/$p.cdb") + $extras)
    } $menuCaptureDir
    $now = @{ pe = (Get-FileHash $pe -Algorithm SHA256).Hash; dll = (Get-FileHash $dll -Algorithm SHA256).Hash }
    if ($now.pe -ne $hash0.pe -or $now.dll -ne $hash0.dll) { throw "the staged build changed during $batch; the pass is not one build" }
    py -3.12 -I (Join-Path $tools 'r25_witness_parse.py') "D:/SkylineVice/target/ps5-menu-$batch.log" `
        --manifest "$ProfilesDir/$p.manifest.tsv" --out "D:/SkylineVice/target/census/r53-w1-values-$p.tsv"
    py -3.12 -I (Join-Path $tools 'r45_input_check.py') post "D:/SkylineVice/target/ps5-menu-$batch"
}
py -3.12 -I (Join-Path $tools 'r53_w1_merge.py') --prefix $Prefix --profiles $ProfilesDir
