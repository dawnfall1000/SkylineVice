# Build svcov.dll (DynamoRIO client) with MSVC. Output: target/tools/svcov/svcov.dll
param([string]$DrRoot = (Join-Path (Get-Location) 'target/tools/dynamorio'),
      [string]$Out = (Join-Path (Get-Location) 'target/tools/svcov'))
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'svcov.c'
$vc = Get-ChildItem 'C:/Program Files/Microsoft Visual Studio/*/*/VC/Auxiliary/Build/vcvars64.bat' | Select-Object -Last 1
if (-not $vc) { throw 'MSVC vcvars64.bat not found' }
New-Item -ItemType Directory -Force $Out | Out-Null
$dr = (Resolve-Path $DrRoot).Path
$bat = Join-Path $Out 'build.bat'
@"
@echo off
call "$($vc.FullName)" >nul
cd /d "$Out"
cl /nologo /LD /O2 /GS- /DWINDOWS /DX86_64 /DWIN64 /I"$dr\include" /I"$dr\ext\include" "$src" /Fe:svcov.dll /link /LIBPATH:"$dr\lib64\release" /LIBPATH:"$dr\ext\lib64\release" dynamorio.lib drmgr.lib /FORCE:MULTIPLE /DEBUG:NONE
"@ | Set-Content $bat -Encoding ascii
& cmd.exe /c $bat
if (-not (Test-Path (Join-Path $Out 'svcov.dll'))) { throw 'svcov.dll build failed' }
Write-Output (Join-Path $Out 'svcov.dll')
