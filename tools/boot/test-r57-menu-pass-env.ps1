# Offline: exercise the profile wrapper with a fake runner, never launch the title.
$ErrorActionPreference = 'Stop'
$path = Join-Path $PSScriptRoot 'r53-w1-boot.ps1'
$ast = [Management.Automation.Language.Parser]::ParseFile($path, [ref]$null, [ref]$null)
$fn = $ast.Find({param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Invoke-WitnessProfileRunner'}, $true)
if (!$fn) { throw 'menu launcher has no scoped renderer-route selection' }
. ([scriptblock]::Create($fn.Extent.Text))
Remove-Item Env:SKYLINEVICE_SV_MENU_PASSES -ErrorAction SilentlyContinue
Invoke-WitnessProfileRunner menu { if ($env:SKYLINEVICE_SV_MENU_PASSES -cne '1') { throw 'native pass route not armed' } }
if (Test-Path Env:SKYLINEVICE_SV_MENU_PASSES) { throw 'route leaked after menu' }
Invoke-WitnessProfileRunner cold1 { if (Test-Path Env:SKYLINEVICE_SV_MENU_PASSES) { throw 'cold1 unexpectedly armed' } }
$env:SKYLINEVICE_SV_MENU_PASSES = 'caller'
try { Invoke-WitnessProfileRunner menu { throw 'simulated runner failure' }; throw 'lost runner error' }
catch { if ($_.Exception.Message -cne 'simulated runner failure') { throw } }
if ($env:SKYLINEVICE_SV_MENU_PASSES -cne 'caller') { throw 'caller setting lost after error' }
Write-Output 'PASS: menu arms native pass route; cold1 unchanged; caller environment restored on success and failure.'
