<#
.SYNOPSIS
Inspect or resume a cooperative world draw pause on a running Kyty boot.
.DESCRIPTION
Wait prints the next unsignalled hit. Step resumes to the next matching
draw skip. Continue resumes without further pauses for this boot. Pass
the reported ticket when signalling to avoid resuming a newer pause.
.EXAMPLE
pwsh tools/boot/draw-break.ps1 -Prefix world -Action wait -TimeoutSeconds 120
.EXAMPLE
pwsh tools/boot/draw-break.ps1 -Prefix world -Action step -Ticket 1234-1
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateScript({ $_ -cmatch '\A[A-Za-z0-9_.-]+\z' -and $_ -notin '.', '..' })]
    [string]$Prefix,
    [ValidateSet('status', 'wait', 'step', 'continue')]
    [string]$Action = 'status',
    [ValidateRange(1, 86400)]
    [int]$TimeoutSeconds = 90,
    [ValidatePattern('\A[0-9]+-[0-9]+\z')]
    [string]$Ticket
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$Action = $Action.ToLowerInvariant()
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../../target/draw-breaks/$Prefix"))
$current = Join-Path $root 'current.txt'

function Read-DrawText([string]$Path) {
    # Allow atomic replacement of hit.txt or current.txt during a read.
    if (![IO.File]::Exists($Path)) { return $null }
    $stream = [IO.File]::Open($Path, 'Open', 'Read', [IO.FileShare]'ReadWrite, Delete')
    try {
        $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::UTF8)
        try { return $reader.ReadToEnd().TrimEnd() }
        finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
}

function Get-DrawPause {
    $session = Read-DrawText $current
    if ($null -eq $session) { return $null }
    if ($session -cnotmatch '\A[0-9a-f]{32}\z') { throw 'Invalid draw break session ID.' }
    $directory = Join-Path $root $session
    $hit = Read-DrawText (Join-Path $directory 'hit.txt')
    if ($null -eq $hit) { return $null }
    $parts = $hit -split '\r?\n', 2
    if ($parts.Count -ne 2 -or $parts[0] -cnotmatch '\A([0-9]+)-[0-9]+\z') {
        throw 'Invalid draw break hit.'
    }
    $ownerId = [int]$Matches[1]
    $base = Join-Path $directory $parts[0]
    $done = Read-DrawText "$base.done"
    $state = if ($null -ne $done) { "resumed ($done)" }
        elseif ($ownerId -le 0 -or !(Get-Process -Id $ownerId -ErrorAction SilentlyContinue)) { 'exited' }
        elseif ([IO.File]::Exists("$base.step")) { 'step requested' }
        elseif ([IO.File]::Exists("$base.continue")) { 'continue requested' }
        else { 'paused' }
    [pscustomobject]@{
        OwnerId = $ownerId
        Session = $session
        Ticket = $parts[0]
        Details = $parts[1]
        State = $state
        Base = $base
    }
}

$timer = [Diagnostics.Stopwatch]::StartNew()
do {
    $pause = Get-DrawPause
    if ($null -ne $pause -and $Ticket -and $pause.Ticket -cne $Ticket) {
        throw "Stale ticket $Ticket. Current ticket is $($pause.Ticket)."
    }
    if ($Action -ne 'wait' -or ($null -ne $pause -and $pause.State -eq 'paused')) { break }
    if ($null -ne $pause) {
        if ($pause.State -in 'resumed (continue)', 'resumed (timeout)') {
            throw "Draw pauses disarmed for $Prefix after $($pause.Ticket)."
        }
        if (!(Get-Process -Id $pause.OwnerId -ErrorAction SilentlyContinue)) {
            throw "Draw process exited after $($pause.Ticket)."
        }
    }
    if ($timer.Elapsed.TotalSeconds -ge $TimeoutSeconds) {
        throw "No pending draw pause for $Prefix within $TimeoutSeconds seconds."
    }
    Start-Sleep -Milliseconds 100
} while ($true)

if ($null -eq $pause) {
    if ($Action -ne 'status') { throw "No draw pause for $Prefix." }
    Write-Output "No draw hit for $Prefix."
    return
}

if ($Action -in 'step', 'continue') {
    # Both commands share this lock. Recheck the live hit after acquiring
    # it so simultaneous controllers cannot send contradictory signals.
    $lock = [IO.File]::Open("$($pause.Base).lock", 'OpenOrCreate', 'Write', 'None')
    try {
        $live = Get-DrawPause
        if ($null -eq $live -or $live.Base -cne $pause.Base -or $live.State -ne 'paused' -or
            (Read-DrawText $current) -cne $pause.Session) {
            throw "Draw hit $($pause.Ticket) is no longer waiting for a signal."
        }
        [IO.File]::Open("$($pause.Base).$Action", 'CreateNew', 'Write', 'None').Dispose()
        $pause.State = "$Action requested"
    } finally { $lock.Dispose() }
}
Write-Output "session=$($pause.Session) ticket=$($pause.Ticket) state=$($pause.State)"
Write-Output $pause.Details
