# Survey-only CDB launch and report. Run from the prepared stage directory.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Cdb,
    [Parameter(Mandatory)][string]$Command,
    [Parameter(Mandatory)][string]$LogPath,
    [Parameter(Mandatory)][string]$SummaryPath,
    [string]$Exe = '.\retail.exe',
    # Arguments for the debuggee after the image (KytyPS5: --game <app0> ...; tools/boot/run-kyty.ps1).
    [string]$ExeArgs = '',
    [ValidateSet('cap', 'stall', 'highav', 'mixed', 'limit', 'xav', 'tls', 'break')][string]$FixtureMode,
    [ValidateRange(1,120)][int]$StallSeconds = 120,
    [ValidateRange(1,300)][int]$SnapshotSeconds = 90,
    [ValidateRange(0,2147483647)][int]$MinRunSeconds = 0,
    [ValidateRange(0,2147483647)][int]$MaxRunSeconds = 0
)
$ErrorActionPreference = 'Stop'
if ($MaxRunSeconds -and $MaxRunSeconds -lt $MinRunSeconds) {
    throw 'MaxRunSeconds must be zero (unlimited) or at least MinRunSeconds'
}
if (-not ('SkylineSurvey.Native' -as [type])) {
    Add-Type -Namespace SkylineSurvey -Name Native -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll", SetLastError=true)]
public static extern bool DebugBreakProcess(System.IntPtr process);
'@
}
$cwd = (Get-Location).Path
$image = (Resolve-Path -LiteralPath $Exe).Path
$log = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($LogPath)
$summary = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($SummaryPath)
$batch = [IO.Path]::GetFileNameWithoutExtension($summary) -replace '^ps5-survey-', ''
$stallPath = Join-Path ([IO.Path]::GetDirectoryName($summary)) "ps5-stall-$batch.txt"
if (Test-Path -LiteralPath $stallPath) { Remove-Item -LiteralPath $stallPath }

# Instrument copies only. A marker inside the include detects a swallowed tail
# even when the parent resumes without a CDB error. Preserve root $$>a< args.
$copies = [Collections.Generic.List[string]]::new()
$echoes = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$active = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
$nonce = [guid]::NewGuid().ToString('N')
function Copy-SurveyProfile([string]$path, [bool]$isRoot) {
    $source = (Resolve-Path -LiteralPath $path).Path
    if (-not $active.Add($source)) { throw "Recursive survey include: $source" }
    $name = ".survey-$nonce-$($copies.Count).cdb"
    $copy = Join-Path $cwd $name
    $copies.Add($copy)
    $label = $source.Replace('\','/')
    $lines = foreach ($line in [IO.File]::ReadAllLines($source)) {
        if ($line -match '^\s*\.echo\s+([^;]+?)\s*$') { $null = $echoes.Add($Matches[1]) }
        if ($line -match '^\s*\$\$><\s*([^;]+?)\s*$') {
            $include = $Matches[1].Trim('"')
            if (Test-Path -LiteralPath $include -PathType Leaf) {
                $child = Copy-SurveyProfile $include $false
                '$$><' + $child
                continue
            }
            ".echo SURVEY_INCLUDE_BEGIN $include"
        }
        # Discovery boots (SKYLINEVICE_NULL_SINK=1): switch the survey into stub-and-continue mode
        # right after it loads, independent of any DLL symbol lookup.
        if ($line -match '^\s*\.scriptload\s+ps5-survey\.js\s*$' -and $env:SKYLINEVICE_NULL_SINK -eq '1') {
            $line
            'dx @$ps5SurveyDiscovery()'
            continue
        }
        # Share an existing one-shot witness without installing a second breakpoint.
        # Do not add JS work to an explicitly recurring external breakpoint.
        if ($line -match '^(\s*b[pu](?:\d+)?\s+/1\s+retail\+(?:0x)?0*19986af\s+")(.*)$') {
            $Matches[1] + 'dx @$ps5SurveyFrame();' + $Matches[2]
        } else { $line }
    }
    if (-not $isRoot) { $lines = @(".echo SURVEY_INCLUDE_BEGIN $label"; $lines; ".echo SURVEY_INCLUDE_END $label") }
    [IO.File]::WriteAllLines($copy, [string[]]$lines, [Text.Encoding]::ASCII)
    $null = $active.Remove($source)
    $name
}

# Start-Process takes a native argument string. The staged -c invocation has no quotes.
if ($Command.Contains('"') -or $Command -notmatch '^(\$\$>a<)(\S+)(.*)$') { throw 'Expected an unquoted survey profile and its $$>a< arguments' }
$prefix, $profile, $arguments = $Matches[1], $Matches[2], $Matches[3]
try {
    $instrumented = Copy-SurveyProfile $profile $true
    $launchCommand = $prefix + $instrumented + $arguments
} catch {
    foreach ($copy in $copies) { Remove-Item -LiteralPath $copy -ErrorAction SilentlyContinue }
    throw
}
$argLine = '-c "' + $launchCommand + '" "' + $image + '"'
if ($ExeArgs) { $argLine += ' ' + $ExeArgs }
if ($FixtureMode) { $argLine += ' ' + $FixtureMode }
$cdbProcess = Start-Process -FilePath $Cdb -ArgumentList $argLine -WorkingDirectory $cwd -PassThru `
    -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$sites = @{}
$pidWitness = 0
$seq = 0
$quitReason = $null
$buffer = ''
$snapshotWriter = $null
$snapshotEnded = $null
$includeStack = [Collections.Generic.List[string]]::new()
$lastLoaded = $null
$lastLoadedAtError = $null
$completedIncludes = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$lastIncomplete = $null
$lastEcho = $null
$firstError = $null
$errorInclude = $null
$errorEcho = $null
$initialCommandSeen = $false
$clock = [Diagnostics.Stopwatch]::StartNew()
$lastProgress = 0.0
$readyAt = $null
$lastGraphPending = $null
$interrupted = $null
$watchdogTrigger = $null
$interruptRunSeconds = $null
$forced = $false
$target = $null
$timeout = $false
$stream = $null
$reader = $null
try {
    $stream = [IO.File]::Open($log, 'Open', 'Read', [IO.FileShare]'ReadWrite,Delete')
    $reader = [IO.StreamReader]::new($stream)
    $chunk = [char[]]::new(65536)
    while ($true) {
        $done = $cdbProcess.HasExited
        # A chatty witness can continuously extend the log. Bound a read so
        # watchdog deadlines are checked even if stdout never reaches EOF.
        $read = $reader.Read($chunk, 0, $chunk.Length)
        $buffer += [string]::new($chunk, 0, $read)
        $lines = $buffer.Split("`n")
        $buffer = $lines[-1]
        for ($i = 0; $i -lt ($lines.Length - 1); ++$i) {
            $line = $lines[$i].TrimEnd("`r")
            if ($line -match 'cdb: Reading initial command .*\$\$>a<') {
                $initialCommandSeen = $true
            } elseif ($initialCommandSeen) {
                if ($line -match '^SURVEY_INCLUDE_BEGIN (.+)$') {
                    $includeStack.Add($Matches[1])
                    $lastEcho = $line
                } elseif ($line -match '^SURVEY_INCLUDE_END (.+)$') {
                    $lastLoaded = $Matches[1]
                    $null = $completedIncludes.Add($lastLoaded)
                    $lastEcho = $line
                    $index = $includeStack.LastIndexOf($lastLoaded)
                    if ($index -ge 0) {
                        if ($includeStack.Count -gt $index + 1) { $lastIncomplete = $includeStack[-1] }
                        $includeStack.RemoveRange($index, $includeStack.Count - $index)
                    }
                } elseif (-not $pidWitness -and $echoes.Contains($line)) {
                    $lastEcho = $line
                } elseif (-not $pidWitness -and -not $firstError -and $line -match '^\s*(?:\S+>\s+)?(?:Syntax error|[A-Za-z ]*error\s*:|Bad (?:register|expression)|Extra character|Missing |Unable to (?:resolve|open|read|load|find|insert)|Cannot |Could not |Unknown command|Ambiguous |Operand |No runnable debuggees|Breakpoint .* (?:invalid|error))') {
                    $firstError = $line.Trim()
                    $errorInclude = if ($includeStack.Count) { $includeStack[-1] } else { $profile }
                    $errorEcho = $lastEcho
                    $lastLoadedAtError = $lastLoaded
                }
            }
            if ($line.StartsWith('STALL_SNAPSHOT ')) {
                if (-not $snapshotWriter) {
                    $snapshotWriter = [IO.StreamWriter]::new($stallPath, $false, [Text.UTF8Encoding]::new($false))
                    $snapshotWriter.AutoFlush = $true
                }
                $snapshotWriter.WriteLine($line)
                if ($line.StartsWith('STALL_SNAPSHOT END ')) { $snapshotEnded = $clock.Elapsed.TotalSeconds }
            } elseif ($line -match '^SURVEY_READY pid=([a-f0-9]+)$') {
                $pidWitness = [Convert]::ToInt32($Matches[1], 16)
                $readyAt = $lastProgress = $clock.Elapsed.TotalSeconds
            } elseif ($pidWitness -and $line -match '^STALL_GROUP\b.*?\bgraph_pending=(?:0x)?([0-9a-f]+)(?=\s|$)') {
                $pending = [Convert]::ToUInt32($Matches[1], 16)
                if ($null -eq $lastGraphPending -or $pending -ne $lastGraphPending) {
                    $lastGraphPending = $pending
                    $lastProgress = $clock.Elapsed.TotalSeconds
                }
            } elseif ($line.StartsWith('SURVEY ')) {
                $event = $line.Substring(7) | ConvertFrom-Json
                if ($event.seq -ne (++$seq)) { throw "Nonconsecutive survey event at index $seq" }
                if ($event.full) {
                    if ($sites.ContainsKey($event.site)) { throw "Duplicate survey detail for $($event.site)" }
                    $sites[$event.site] = [pscustomobject]@{
                        site = $event.site; kind = $event.kind; count = 0; seq = $seq
                        firstCaller = $event.returns[0]; row = $event.row
                        lowConfidence = $false; instructionBytes = $event.instructionBytes; elf = $event.elf
                    }
                    $lastProgress = $clock.Elapsed.TotalSeconds
                }
                if (-not $sites.ContainsKey($event.site)) { throw "Survey repeat lacks first event: $($event.site)" }
                if (-not $sites[$event.site].row -and $event.row) { $sites[$event.site].row = $event.row }
                if ($event.lowConfidence) { $sites[$event.site].lowConfidence = $true }
                if (-not $sites[$event.site].instructionBytes -and $event.instructionBytes) {
                    $sites[$event.site].instructionBytes = $event.instructionBytes
                }
                ++$sites[$event.site].count
            } elseif ($line.StartsWith('SURVEY_STALL_CONTINUE ')) {
                # Discovery boot: the stall snapshot is written and the title resumed; re-arm the idle timer.
                $timeout = $false
                $snapshotEnded = $null
                $target = $null
                $lastProgress = $clock.Elapsed.TotalSeconds
            } elseif ($line.StartsWith('SURVEY_STOP ')) {
                if (-not $forced) { $quitReason = ($line.Substring(12) | ConvertFrom-Json).reason }
            }
        }
        if ($done) {
            if ($read -eq 0) { break }
            continue
        }
        $now = $clock.Elapsed.TotalSeconds
        $run = if ($null -ne $readyAt) { $now - $readyAt } else { $now }
        $maxReached = $pidWitness -and $MaxRunSeconds -and $run -ge $MaxRunSeconds
        $idle = (-not $pidWitness -or $run -ge $MinRunSeconds) -and ($now - $lastProgress) -ge $StallSeconds
        if (-not $timeout -and ($maxReached -or $idle)) {
            $timeout = $true
            $interrupted = $now
            $watchdogTrigger = if ($maxReached) { 'max-run' } else { 'idle' }
            $interruptRunSeconds = [int][Math]::Floor($run)
            if ($pidWitness) {
                $candidate = Get-Process -Id $pidWitness -ErrorAction SilentlyContinue
                if ($candidate -and $candidate.Path -ieq $image -and $candidate.StartTime -ge $cdbProcess.StartTime) {
                    $target = $candidate
                    $null = [SkylineSurvey.Native]::DebugBreakProcess($target.Handle)
                }
            }
        } elseif ($timeout -and $(if ($null -ne $snapshotEnded) { ($now - $snapshotEnded) -ge 5 }
                else { ($now - $interrupted) -ge $(if ($pidWitness) { $SnapshotSeconds } else { 5 }) })) {
            # End is the normal barrier. Only force cleanup when capture or the
            # debugger's own quit has exceeded its separate grace period.
            $forced = $true
            $quitReason = 'watchdog-forced-cleanup'
            & taskkill.exe /PID $cdbProcess.Id /T /F *> $null
            if ($target -and -not $target.HasExited) { $target.Kill() }
            if (-not $cdbProcess.WaitForExit(5000)) { break }
            continue # Drain complete records remaining in stdout after exit.
        }
        if ($read -lt $chunk.Length) { Start-Sleep -Milliseconds 100 }
    }
} finally {
    if (-not $cdbProcess.HasExited) { & taskkill.exe /PID $cdbProcess.Id /T /F *> $null }
    $null = $cdbProcess.WaitForExit(5000)
    if ($target) {
        $null = $target.WaitForExit(5000)
        $target.Dispose()
    }
    $encoding = if ($reader) { $reader.CurrentEncoding } else { [Text.Encoding]::Unicode }
    if ($reader) { $reader.Dispose() } elseif ($stream) { $stream.Dispose() }
    $cdbProcess.Dispose()
    if ($snapshotWriter) {
        $snapshotWriter.Dispose()
        Write-Output "Stall snapshot -> $stallPath"
    }
    foreach ($copy in $copies) { Remove-Item -LiteralPath $copy -ErrorAction SilentlyContinue }
    $rows = $sites.Values | Sort-Object -Property @{Expression='count';Descending=$true}, seq
    @("site`tkind`tcount`tfirst caller`trow/job`tlowConfidence`tinstruction bytes`telf VA"; foreach ($row in $rows) {
        "$($row.site)`t$($row.kind)`t$($row.count)`t$($row.firstCaller)`t$($row.row)`t$($row.lowConfidence.ToString().ToLowerInvariant())`t$($row.instructionBytes)`t$($row.elf)"
    }) | Set-Content -LiteralPath $summary -Encoding utf8
}
if ($timeout) {
    $receipt = "SURVEY_WATCHDOG seconds=$StallSeconds outcome=$quitReason trigger=$watchdogTrigger run_seconds=$interruptRunSeconds"
    # CDB or a descendant may still hold a redirected handle briefly after exit.
    for ($attempt = 0; ; ++$attempt) {
        try { [IO.File]::AppendAllText($log, "$receipt`r`n", $encoding); break }
        catch [IO.IOException] {
            $win32 = $_.Exception.GetBaseException().HResult -band 0xffff
            if ($win32 -notin 32,33) { throw }
            if ($attempt -ge 25) {
                Write-Warning "CDB log is still locked after cleanup. $receipt"
                break
            }
            Start-Sleep -Milliseconds 200
        }
    }
}
if (-not $pidWitness) {
    $suspect = if ($errorInclude) { $errorInclude } elseif ($includeStack.Count) { $includeStack[-1] } elseif ($lastIncomplete) { $lastIncomplete } else { $profile }
    $echoAtFailure = if ($errorEcho) { $errorEcho } elseif ($lastEcho) { $lastEcho } else { '(none)' }
    if (-not $lastLoaded) { $lastLoaded = '(none)' }
    if (-not $firstError) { $firstError = '(none; check for a swallowed command or an early continue)' }
    throw "Survey profile did not arm; aborted at $suspect; last loaded include: $lastLoaded; last echo: $echoAtFailure; first CDB error after the initial command: $firstError. See $log and $log.err"
}
if ($timeout -and $pidWitness -and $null -eq $snapshotEnded) {
    Write-Warning "Survey watchdog did not complete the debugger snapshot ($quitReason); see $log"
}
if (($errorInclude -and -not $completedIncludes.Contains($errorInclude)) -or $includeStack.Count -or $lastIncomplete) {
    $suspect = if ($errorInclude) { $errorInclude } elseif ($includeStack.Count) { $includeStack[-1] } else { $lastIncomplete }
    $loaded = if ($lastLoadedAtError) { $lastLoadedAtError } else { '(none before the error)' }
    Write-Warning "Survey armed but an include did not finish: $suspect; last loaded include: $loaded; last echo: $errorEcho; first CDB error: $firstError. See $log"
}
if ($quitReason -eq 'profile-error') { throw "Survey debugger script failed; see $log" }
Write-Output "Survey: $seq events, $($sites.Count) sites -> $summary"
