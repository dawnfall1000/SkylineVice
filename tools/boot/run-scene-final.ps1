param([int]$Pass)
$ErrorActionPreference = 'Stop'
$stage = Join-Path (Get-Location) "target/ps5-boot-native-startup-scene-final-pass$Pass"
New-Item -ItemType Directory $stage | Out-Null
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
foreach ($dir in 'app0','libs') { New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null }
Copy-Item target/ps5-boot-native-startup-scene-tail/ps5-boundary-guards.cdb $stage
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 (Join-Path $PSScriptRoot '../../tools/title-startup/installers/abi/attach_ps5_arena.py') target/ps5-boot-current/retail.exe "$stage/retail.exe"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item (Join-Path $PSScriptRoot 'ps5-native.cdb') $stage
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$env:VK_LOADER_LAYERS_DISABLE = '~implicit~'
Push-Location $stage
& $cdb -cf ps5-native.cdb .\retail.exe *> "../ps5-startup-scene-final-pass$Pass.log"
Pop-Location
