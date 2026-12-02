# Run an executable under drrun -late with the svcov client and NO debugger. Kills the process tree after -TimeoutSec.
# Called from the derived runner (cwd = stage dir) or directly for the synthetic test.
param(
    [Parameter(Mandatory)][string]$DrRun, [Parameter(Mandatory)][string]$Client, [Parameter(Mandatory)][string]$Out,
    [Parameter(Mandatory)][string]$Exe, [string]$App = 'retail.exe', [string]$Sites = '', [switch]$Rets,
    [int]$TimeoutSec = 240, [Parameter(Mandatory)][string]$LogPath, [string[]]$ExeArgs = @()
)
$ErrorActionPreference = 'Stop'
$a = @('-late', '-c', $Client, '-app', $App)
if ($Sites) { $a += @('-sites', $Sites) }
if ($Rets) { $a += '-rets' }
$a += @('-out', $Out, '--', $Exe) + $ExeArgs
$qa = $a | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
$p = Start-Process -FilePath $DrRun -ArgumentList $qa -PassThru -NoNewWindow `
    -RedirectStandardOutput $LogPath -RedirectStandardError ($LogPath + '.err')
$sw = [Diagnostics.Stopwatch]::StartNew()
if (-not $p.WaitForExit($TimeoutSec * 1000)) {
    "COVERAGE_TIMEOUT after $TimeoutSec s; killing process tree" | Add-Content -LiteralPath $LogPath
    & taskkill.exe /PID $p.Id /T /F *> $null
    $p.WaitForExit(15000) | Out-Null
    # drrun -late may leave the app alive if drrun itself already exited
    Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($App)) -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and (Split-Path $_.Path -Leaf) -ieq $App -and $_.StartTime -ge (Get-Date).AddSeconds(-$TimeoutSec - 60) } |
        Stop-Process -Force -ErrorAction SilentlyContinue
}
$rc = if ($p.HasExited) { $p.ExitCode } else { -1 }
"COVERAGE_DIRECT_EXIT code=0x{0:X} elapsed={1}s" -f $rc, [int]$sw.Elapsed.TotalSeconds | Add-Content -LiteralPath $LogPath
exit $rc
