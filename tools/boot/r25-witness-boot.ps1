# Round-25 witness boot (diagnostic, not a progress boot). Parent/integrator only.
# One normal title startup under the existing r21 runner (cdb only; no DynamoRIO,
# which zeroes ymm upper halves). Run from PowerShell 7:
#   pwsh -NoProfile -File <worktree>/tools/boot/r25-witness-boot.ps1 [-Batch r25-witness] [-Seconds 900]
# Preconditions (the integration cycle produces them):
#   * target/wk-integ-r21/retail.exe attached with --arm-c11-aliases --arm-p2-c11-cont --arm-input
#   * target/wk-integ-r21/skylinevice_arena.dll built from the same tip (includes r25-w1 traces)
#   * no retail.exe running; target/ps5-boot-native-menu-<Batch> absent; pad connected
[CmdletBinding()]
param(
    [string]$Batch = 'r25-witness',
    [ValidateRange(60, 3600)][int]$Seconds = 900,
    [string]$Worktree = 'D:/SkylineVice-wt/r21',
    [switch]$CdbHot
)
$ErrorActionPreference = 'Stop'
Set-Location D:/SkylineVice
$pe = 'D:/SkylineVice/target/wk-integ-r21/retail.exe'
$gen = Join-Path $Worktree 'tools/boot/r25_witness_gen.py'
$cdbProfile = "D:/SkylineVice/target/r25-witness-$Batch.cdb"
$manifest = "D:/SkylineVice/target/r25-witness-manifest-$Batch.tsv"
if (Test-Path "target/ps5-boot-native-menu-$Batch") { throw "stage target/ps5-boot-native-menu-$Batch exists" }
# Use native traces for hot sites with installed owners unless the exact
# debugger-side observations (e.g. post-return AL) are required.
$nativeHot = @()
if (-not $CdbHot) { $nativeHot += '--native-hot' }
py -3.12 -I $gen --pe $pe --out $cdbProfile --manifest $manifest @nativeHot
if ($LASTEXITCODE) { throw 'r25 witness generation reported errors; fix the spec before booting' }

Remove-Item Env:SKYLINEVICE_ROW189_VEHICLE_CUTS -ErrorAction SilentlyContinue
Remove-Item Env:SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET -ErrorAction SilentlyContinue
Remove-Item Env:SV_INPUT_NO_KEYBOARD -ErrorAction SilentlyContinue
Remove-Item Env:SV_INPUT_SCRIPT -ErrorAction SilentlyContinue
Remove-Item Env:APS5_PAD_SCRIPT -ErrorAction SilentlyContinue
Remove-Item Env:APS5_PAD_SCRIPT_LIVE -ErrorAction SilentlyContinue
$env:SKYLINEVICE_TRACE_WITNESS = '1'          # native R25W lines (including migrated hot sites)
$env:SKYLINEVICE_TRACE_RENDERER_FRAMES = '1'  # g2 begin/finish receipts
$env:APS5_TRACE_AUDIOOUT = '1'                # g13 title PCM
$env:APS5_TRACE_AUDIOOUT2 = '1'
$env:APS5_TRACE_AJM = '1'
$env:SV_INPUT_RECORD = "D:/SkylineVice/target/ps5-menu-$Batch.pad-record.txt"
$env:SV_INPUT_TRACE = '1'                      # r45-l3: native sv-input pad/user call trace (SV_INPUT_TRACE lines in .log.err)
# Refuse to boot a PE that kept the stock libScePad path (silent: no sv-input line would ever appear).
py -3.12 -I (Join-Path $Worktree 'tools/boot/r45_input_check.py') pre $pe ./target/wk-integ-r21/skylinevice_arena.dll
if ($LASTEXITCODE) { throw 'staged PE is not armed for native sv-input (attach with --arm-input)' }
# The runner sets SKYLINEVICE_SHOW_WINDOW=1 and VK_LOADER_LAYERS_DISABLE itself.
& ./target/wk-integ-r21/run-menu-batch-r21.ps1 -Batch $Batch -Survey -MinRunSeconds $Seconds -MaxRunSeconds $Seconds `
    -PrebuiltPe ./target/wk-integ-r21/retail.exe -PrebuiltDll ./target/wk-integ-r21/skylinevice_arena.dll `
    -LibsDir ./target/wk-integ-r21/libs -TraceAudio -ExtraCdb $cdbProfile
py -3.12 -I (Join-Path $Worktree 'tools/boot/r25_witness_parse.py') "D:/SkylineVice/target/ps5-menu-$Batch.log" `
    --manifest $manifest `
    --out "D:/SkylineVice/target/census/r25-witness-values-$Batch.tsv"
# r45-l3: what proved (or failed to prove) title pad reads through native sv-input.
py -3.12 -I (Join-Path $Worktree 'tools/boot/r45_input_check.py') post "D:/SkylineVice/target/ps5-menu-$Batch"
