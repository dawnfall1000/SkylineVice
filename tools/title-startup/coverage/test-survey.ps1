param(
    [string]$Cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe',
    [string[]]$Cases = @('bad-witness', 'stall', 'stall-many', 'stall-progress', 'stall-min', 'stall-max', 'stall-partial', 'highav', 'mixed', 'limit', 'xav', 'tls', 'continue', 'cap', 'break')
)
$ErrorActionPreference = 'Stop'
$tools = Join-Path $PSScriptRoot '../../boot'
$root = (Resolve-Path (Join-Path $tools '../..')).Path
$stage = Join-Path $root 'target/wk-survey-boot'
New-Item -ItemType Directory -Force $stage | Out-Null
clang -O0 -fno-omit-frame-pointer (Join-Path $PSScriptRoot 'survey-fixture.c') -o (Join-Path $stage 'retail.exe')
if ($LASTEXITCODE) { throw 'Fixture compile failed' }
Copy-Item (Join-Path $tools 'ps5-survey.cdb'), (Join-Path $tools 'ps5-survey.js') $stage
# Stage an address-only variant for the synthetic TLS layout.
$exportText = (& llvm-readobj --coff-exports (Join-Path $stage 'retail.exe')) -join "`n"
if ($LASTEXITCODE) { throw 'Fixture export lookup failed' }
function Get-FixtureRva([string]$name) {
    $match = [regex]::Match($exportText, ('Name: ' + $name + '\s+RVA: (0x[0-9A-Fa-f]+)'))
    if (-not $match.Success) { throw "Fixture export missing: $name" }
    $match.Groups[1].Value
}
$fixtureJs = Get-Content -Raw (Join-Path $stage 'ps5-survey.js')
$fixtureJs = $fixtureJs.Replace('0x0dcebca0', (Get-FixtureRva 'fixture_scheduler'))
$fixtureJs.Replace('0x0f621028', (Get-FixtureRva 'fixture_tls_index')).Replace('0x019986af', (Get-FixtureRva 'fixture_frame_input')) |
    Set-Content (Join-Path $stage 'ps5-survey-tls.js')
(Get-Content -Raw (Join-Path $stage 'ps5-survey.cdb')).Replace('ps5-survey.js', 'ps5-survey-tls.js') |
    Set-Content (Join-Path $stage 'ps5-survey-tls.cdb')
@('bp /1 @$exentry ".echo FIXTURE_ENTRY;gc"'; 'sxe -c ".echo BASELINE_UNEXPECTED;q" ii';
  'sxe -c ".echo BASELINE_UNEXPECTED;q" av'; '$$><ps5-survey.cdb'; 'g') | Set-Content (Join-Path $stage 'fixture.cdb')
(Get-Content -Raw (Join-Path $stage 'fixture.cdb')).Replace('ps5-survey.cdb', 'ps5-survey-tls.cdb') |
    Set-Content (Join-Path $stage 'fixture-tls.cdb')
$progressBreakpoint = 'bp retail+{0} ".printf \"STALL_GROUP n=%d sched=1 graph_pending=%x event_word=0\\n\", @rdx, @rcx;gc"' -f (Get-FixtureRva 'fixture_frame_input')
@('.reload /f retail.exe'; '$$><ps5-survey-tls.cdb';
    'bp /1 @$exentry ".echo FIXTURE_ENTRY;gc"'; $progressBreakpoint; 'g') | Set-Content (Join-Path $stage 'fixture-progress.cdb')
# Intentionally exceed the snapshot budget after publishing the first records.
(Get-Content -Raw (Join-Path $stage 'ps5-survey-tls.js')).Replace('const scheduler = stallScheduler(img);',
    'const scheduler = stallScheduler(img); const until = Date.now() + 10000; while (Date.now() < until) {}') |
    Set-Content (Join-Path $stage 'ps5-survey-partial.js')
(Get-Content -Raw (Join-Path $stage 'ps5-survey-tls.cdb')).Replace('ps5-survey-tls.js', 'ps5-survey-partial.js') |
    Set-Content (Join-Path $stage 'ps5-survey-partial.cdb')
(Get-Content -Raw (Join-Path $stage 'fixture-tls.cdb')).Replace('ps5-survey-tls.cdb', 'ps5-survey-partial.cdb') |
    Set-Content (Join-Path $stage 'fixture-partial.cdb')
function Check($condition, [string]$message) { if (-not $condition) { throw $message } }
$runner = Join-Path $tools 'ps5-survey-run.ps1'
Push-Location $stage
try {
    foreach ($case in $Cases) {
        if ($case -eq 'bad-witness') {
            @('$$ Leading comment'; '.echo GOOD_WITNESS_FINISHED') | Set-Content good-fixture-witness.cdb
            @('.echo BAD_WITNESS_ENTERED'; 'bp (@@masm(1+)'; '.echo BAD_WITNESS_FINISHED') | Set-Content bad-fixture-witness.cdb
            @('.echo FIXTURE_PROFILE'; '$$><good-fixture-witness.cdb'; '$$><bad-fixture-witness.cdb'; 'g') | Set-Content fixture-bad.cdb
            $failure = $null
            try {
                & $runner -Cdb $Cdb -Command '$$>a<fixture-bad.cdb 0x0 0x0' -LogPath bad-witness.log `
                    -SummaryPath bad-witness.tsv -FixtureMode stall -StallSeconds 2
            } catch { $failure = $_.Exception.Message }
            $log = Get-Content -Raw bad-witness.log
            Check ($log -match 'BAD_WITNESS_ENTERED' -and $log -notmatch '(?m)^SURVEY_READY') 'Bad witness did not reproduce unarmed profile'
            Check ($failure -match '(?i)aborted at .*bad-fixture-witness\.cdb; last loaded include: .*good-fixture-witness\.cdb;' -and
                $failure -match 'last echo: BAD_WITNESS_ENTERED;' -and $failure -match '(?i)syntax error|operand|expression') 'Missing failing include, echo, or CDB error in runner diagnostic'
            Check ($log -match '(?m)^SURVEY_INCLUDE_END .*good-fixture-witness\.cdb' -and
                $log -notmatch '(?m)^SURVEY_INCLUDE_END .*bad-fixture-witness\.cdb') 'Incorrect include completion marker'
            Write-Output "PASS $case"
            # With a following valid survey include CDB can recover. Do not silently
            # treat that as a successful load of the broken witness.
            @('$$><good-fixture-witness.cdb'; '$$><bad-fixture-witness.cdb'; '$$><ps5-survey.cdb'; 'g') |
                Set-Content fixture-bad-recovered.cdb
            $result = & $runner -Cdb $Cdb -Command '$$>a<fixture-bad-recovered.cdb 0x0 0x0' -LogPath bad-witness-recovered.log `
                -SummaryPath bad-witness-recovered.tsv -FixtureMode stall -StallSeconds 2 3>&1
            $warning = @($result | Where-Object { $_ -is [Management.Automation.WarningRecord] }) -join "`n"
            Check ($warning -match 'Survey armed but an include did not finish: .*bad-fixture-witness\.cdb;.*BAD_WITNESS_ENTERED;.*Syntax error' -and
                ((Get-Content -Raw bad-witness-recovered.log) -match '(?m)^SURVEY_READY pid=')) 'Missing diagnostic for a recovered bad include'
            Write-Output 'PASS bad-witness-recovered'
            continue
        }
        $options = @{ Cdb=$Cdb; Command='$$>a<fixture.cdb 0x0 0x0'; LogPath="$case.log"; SummaryPath="$case.tsv"; StallSeconds=15 }
        if ($case -ne 'continue') { $options.FixtureMode = if ($case -like 'stall*') { 'stall' } else { $case } }
        if ($case -like 'stall*') { $options.StallSeconds = 2 }
        if ($case -eq 'tls' -or $case -like 'stall*') { $options.Command = '$$>a<fixture-tls.cdb 0x0 0x0' }
        $fixtureMode = $env:SKYLINE_SURVEY_FIXTURE_STALL
        $env:SKYLINE_SURVEY_FIXTURE_STALL = if ($case -eq 'stall-many') { '2' } elseif ($case -in 'stall-progress','stall-max') { '3' } else { '1' }
        if ($case -in 'stall-progress','stall-max') { $options.Command = '$$>a<fixture-progress.cdb 0x0 0x0' }
        if ($case -eq 'stall-min') { $options.MinRunSeconds = 4 }
        if ($case -eq 'stall-max') { $options.MaxRunSeconds = 3 }
        if ($case -eq 'stall-partial') {
            $options.Command = '$$>a<fixture-partial.cdb 0x0 0x0'
            $options.SnapshotSeconds = 3
        }
        try { & $runner @options } finally { $env:SKYLINE_SURVEY_FIXTURE_STALL = $fixtureMode }
        $log = Get-Content -Raw "$case.log"
        $events = @(Get-Content "$case.log" | Where-Object { $_.StartsWith('SURVEY ') } | ForEach-Object { $_.Substring(7) | ConvertFrom-Json })
        $rows = @(Import-Csv "$case.tsv" -Delimiter "`t")
        Check ($log -match 'FIXTURE_ENTRY' -and $log -notmatch 'BASELINE_UNEXPECTED') 'Witness or survey exception override failed'
        switch ($case) {
            continue {
                Check ($log -match 'SURVEY_FIXTURE_OK' -and $log -notmatch 'SURVEY_STOP') 'Fixture did not survive all skips'
                Check ($events.Count -eq 15 -and $rows.Count -eq 5) 'Unexpected event/site totals'
                Check ((($events | Where-Object full).kind -join ',') -eq 'ud2,av,av,int41,int41') 'Wrong full records or kinds'
                Check (($events[1].fault -match '0010$') -and ($events[2].fault -match '0018$') -and $events[2].zero -eq 'eax') 'Fault data or load destination wrong'
                Check ((@($events | Where-Object { -not $_.priorSkip }).seq -join ',') -eq '1,11') 'Thread taint wrong'
                Check ((($rows | ForEach-Object { $_.count }) -join ',') -eq '3,3,3,3,3') 'Summary counts wrong'
                Check ([bool]$rows[0].'first caller') 'No caller recovered'
                Check ((@($events[0].returns | Where-Object { $_ }).Count -eq 3) -and (@($events[0].registers.PSObject.Properties).Count -eq 6)) 'Missing snapshot fields'
                $rva = [Convert]::ToInt32($events[0].site.Substring(2), 16)
                $elf = $events[0].elf
                $mapped = if ($elf.StartsWith('-')) { -[Convert]::ToInt32($elf.Substring(3), 16) } else { [Convert]::ToInt32($elf.Substring(2), 16) }
                Check ($mapped -eq ($rva - 0x10000)) 'PE RVA to ELF VA drift'
            }
            cap {
                Check ($events.Count -eq 300 -and $rows.Count -eq 1 -and $rows[0].count -eq 300) 'Event cap wrong'
                Check ($events[-1].action -eq 'stop' -and $log -match 'event-cap') 'Missing event-cap reason'
            }
            stall {
                Check ($events.Count -eq 0 -and $rows.Count -eq 0) 'Stall produced unexpected events'
                Check ($log -match '(?m)^SURVEY_READY pid=' -and $log -match '(?m)^SURVEY_INCLUDE_END .*ps5-survey-tls\.cdb') 'Commented survey include did not arm and finish'
                Check ($log -match 'SURVEY_WATCHDOG seconds=2 outcome=watchdog-breakpoint') 'Watchdog did not stop via CDB'
                $snapshot = Get-Content -Raw ps5-stall-stall.txt
                Check ($snapshot -match '(?s)STALL_SNAPSHOT BEGIN.*STALL_SNAPSHOT END' -and
                    $log -match '(?s)STALL_SNAPSHOT END.*SURVEY_STOP.*quit:') 'Snapshot was not completed before quit'
                Check ($snapshot -match 'STALL_SNAPSHOT STACK.*\[elf (?:va=|return=)' -and
                    $snapshot -match 'STALL_SNAPSHOT TLS .*"status":"claimed"' -and
                    $snapshot -match 'STALL_SNAPSHOT PENDING_ROW .*"hash":"0x1234abcd".*"jobContext":"0x[1-9a-f]' -and
                    $snapshot -match 'STALL_SNAPSHOT FRAME_INPUT .*"returnsElf":\["') 'Missing stack mapping, TLS claim, pending row/job or frame-input callers'
                Check ($snapshot -match 'STALL_SNAPSHOT SCHEDULER .*"pending":1') 'Wrong startup pending count'
                $sidecar = @(Get-Content ps5-stall-stall.txt)
                $inLog = @(Get-Content stall.log | Where-Object { $_.StartsWith('STALL_SNAPSHOT ') })
                Check (($sidecar -join "`n") -ceq ($inLog -join "`n")) 'Sidecar and debugger log differ'
                $null = $log -match 'SURVEY_READY pid=([a-f0-9]+)'
                Check (-not (Get-Process -Id ([Convert]::ToInt32($Matches[1],16)) -ErrorAction SilentlyContinue)) 'Target still alive after watchdog'
            }
            'stall-many' {
                $sidecar = @(Get-Content ps5-stall-stall-many.txt)
                $wait = [regex]::Match((Get-Content -Raw stall-many.log.err), 'FIXTURE_WAIT tid=(0x[0-9a-f]+) handle=(0x[0-9a-f]+)')
                Check ($wait.Success) 'Fixture did not enter its single-object wait'
                Check ($sidecar[1] -match '^STALL_SNAPSHOT SCHEDULER .*"graph_pending":1.*"event_word":0.*"sched":"0x[1-9a-f]') 'Startup group state was not captured first'
                $early = $sidecar | Select-Object -First 16
                Check (($early -match '^STALL_SNAPSHOT STACK .*ntdll!NtWaitForSingleObject').Count -eq 1) 'The blocked thread stack did not appear first'
                $waitLine = $early | Where-Object { $_ -match '^STALL_SNAPSHOT WAIT ' } | Select-Object -First 1
                Check ($waitLine -and $waitLine.Contains($wait.Groups[1].Value) -and $waitLine.Contains('"handle":"' + $wait.Groups[2].Value + '"')) 'Missing live wait TID or wrong object handle'
                $short = @($sidecar | Where-Object { $_ -match '^STALL_SNAPSHOT THREAD ' })
                Check ($short.Count -eq 80) 'Unselected thread summary did not hit exactly the 80-line cap'
                Check (@($sidecar -match '^STALL_SNAPSHOT STACK_THREAD ').Count -eq 2) 'Expected full stacks only for the claimed main and the unclaimed title spinner'
                Check ($log -match 'SURVEY_WATCHDOG seconds=2 outcome=watchdog-breakpoint' -and $sidecar[-1] -match '^STALL_SNAPSHOT END .*"errors":0') 'Crowded snapshot did not complete'
            }
            'stall-progress' {
                Check ($log -match 'STALL_GROUP n=1[6-9] .*graph_pending=11') 'Repeated stable STALL_GROUP records not seen'
                Check ($log -match 'outcome=watchdog-breakpoint trigger=idle run_seconds=([0-9]+)' -and
                    [int]$Matches[1] -ge 5 -and [int]$Matches[1] -lt 9) 'Changed pending did not extend the idle deadline or stable pending extended it'
            }
            'stall-min' {
                Check ($log -match 'outcome=watchdog-breakpoint trigger=idle run_seconds=4\b') 'MinRunSeconds did not defer the idle watchdog'
            }
            'stall-max' {
                Check ($log -match 'outcome=watchdog-breakpoint trigger=max-run run_seconds=3\b' -and
                    @([regex]::Matches($log, '(?m)^STALL_GROUP .*graph_pending=([0-9a-f]+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique).Count -gt 3) 'MaxRunSeconds did not bound a progressing fixture'
            }
            'stall-partial' {
                $sidecar = @(Get-Content ps5-stall-stall-partial.txt)
                Check ($sidecar[0] -match '^STALL_SNAPSHOT BEGIN ' -and $sidecar[1] -match '^STALL_SNAPSHOT SCHEDULER ' -and
                    @($sidecar -match '^STALL_SNAPSHOT END ').Count -eq 0) 'First snapshot lines were not retained after forced cleanup'
                Check ($log -match 'outcome=watchdog-forced-cleanup trigger=idle') 'Forced cleanup receipt not appended'
            }
            highav {
                Check ($log -match 'SURVEY_FIXTURE_OK' -and $events.Count -eq 2) 'Non-null read and write AVs must resume'
                Check ($events[0].zero -eq 'eax' -and -not $events[1].zero) 'Non-null scalar read/write handling wrong'
                Check ((@($events | Where-Object { $_.lowConfidence -and $_.action -eq 'skip' }).Count -eq 2) -and
                       (@($rows | Where-Object { $_.lowConfidence -eq 'true' -and $_.'instruction bytes' -and $_.'elf VA' }).Count -eq 2)) 'AV confidence, bytes or ELF VA missing'
            }
            mixed {
                Check ($log -match 'SURVEY_FIXTURE_OK' -and (($events.kind -join ',') -eq 'ud2,av')) 'UD2 then AV did not resume'
                Check ($events[0].instructionBytes -eq '0f0b' -and $events[0].guardMessage.bytes -eq '5355525645592066') 'UD2 bytes or spilled diagnostic missing'
                Check ($events[1].priorSkip -and $events[1].lowConfidence -and $events[1].consecutiveAVs -eq 1) 'UD2-to-AV provenance wrong'
                Check ($events[0].frameSource -eq 'cdb-k' -and $events[0].returns[0] -and
                       $events[1].rbpFrames[0].return -and $events[0].returns[0] -ne $events[1].returns[0]) 'Current-frame recovery or unwind fallback wrong'
            }
            limit {
                Check ($events.Count -eq 12 -and $log -match 'av-streak') 'Did not stop at five distinct consecutive AV sites'
                Check ($events[5].consecutiveAVs -eq 6 -and $events[5].distinctAVSites -eq 1 -and $events[5].action -eq 'skip' -and $events[5].returns[0]) 'Repeated AVs or per-event frames handled incorrectly'
                Check ($events[7].consecutiveAVs -eq 1 -and $events[-1].distinctAVSites -eq 5 -and $events[-1].action -eq 'stop') 'AV streak did not reset or stop correctly'
            }
            xav {
                Check ($events.Count -eq 1 -and $events[0].action -eq 'stop' -and $events[0].access -eq 8 -and $log -match 'execute-av') 'Execute AV did not stop explicitly'
            }
            tls {
                Check ($log -match 'SURVEY_FIXTURE_OK' -and $events.Count -eq 2 -and $rows.Count -eq 1) 'Synthetic TLS claim fixture did not finish'
                Check ($events[0].claimStatus -eq 'claimed' -and $events[0].claim.phase -eq 3 -and
                       $events[0].claim.state -eq 0 -and $null -eq $events[0].claim.index) 'Uncounted TLS claim was lost'
                Check ($events[1].claimStatus -eq 'claimed' -and $events[1].claim.index -eq 0 -and
                       $events[1].claim.context -eq $events[0].claim.context) 'Repeated site TLS claim or counted-table enrichment wrong'
                Check ($rows[0].'row/job' -match '^row=0x[0-9a-f]+:hash=0x1234abcd:job=0x[0-9a-f]+$') 'First verified TLS claim missing from TSV'
            }
            break { Check ($events.Count -eq 1 -and $events[0].kind -eq 'other' -and $events[0].action -eq 'stop') 'Unexpected result for raw int3' }
        }
        Write-Output "PASS $case"
    }
} finally { Pop-Location }
