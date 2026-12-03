param(
    [string]$Cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe',
    [int]$Trials = 3
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$stage = Join-Path "$env:LOCALAPPDATA/hermes/cache/scratch" ('cheap-witness-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $stage | Out-Null
Push-Location $stage
try {
@'
#include <windows.h>
#include <stdio.h>
#include <stdint.h>
#define EXPORT __declspec(dllexport)
EXPORT unsigned frame[3] = {5, 1, 3}, adm = 4, ring[2] = {1, 2};
static uint64_t graph[24], row[32], spin[4];
EXPORT void *scheduler = graph;
static volatile LONG started, go, stop, sink;
#define SITE(n) EXPORT __declspec(noinline) void n(void *p) { sink += p != 0; }
SITE(admit) SITE(begin_return) SITE(job_start) SITE(job_retire) SITE(group_return) SITE(stage_enter)
static DWORD WINAPI worker(LPVOID arg) {
    uint64_t n = 0;
    InterlockedIncrement(&started);
    while (!go) YieldProcessor();
    while (!stop) { ++n; YieldProcessor(); }
    spin[(uintptr_t)arg] = n;
    return 0;
}
static LONGLONG qpc(void) { LARGE_INTEGER q; QueryPerformanceCounter(&q); return q.QuadPart; }
int main(void) {
    enum { N = 2000 };
    HANDLE threads[4]; LARGE_INTEGER frequency;
    QueryPerformanceFrequency(&frequency);
    for (unsigned i = 0; i < 4; ++i) if (!(threads[i] = CreateThread(0, 0, worker, (void *)(uintptr_t)i, 0, 0))) return 2;
    while (started != 4) YieldProcessor();
    LONGLONG call = 0, start = qpc();
    InterlockedExchange(&go, 1);
    for (unsigned i = 0; i < N; ++i) {
        LONGLONG t = qpc();
        admit(0);
        LONGLONG end = qpc();
        call += end - t;
        while (qpc() - end < frequency.QuadPart / 2000) YieldProcessor();
    }
    LONGLONG elapsed = qpc() - start;
    InterlockedExchange(&stop, 1);
    WaitForMultipleObjects(4, threads, TRUE, INFINITE);
    job_start(0); job_retire(0);
    job_retire(row);
    row[0x80 / 8] = (uintptr_t)graph;
    job_start(row); job_retire(row);
    begin_return(0); group_return(0); stage_enter(0);
    printf("CHEAP_FIXTURE_OK attempts=%d call_us=%.3f elapsed_ms=%.3f spins=%llu\n", N,
        1e6 * call / frequency.QuadPart / N, 1e3 * elapsed / frequency.QuadPart,
        (unsigned long long)(spin[0] + spin[1] + spin[2] + spin[3]));
    return 0;
}
'@ | Set-Content fixture.c -Encoding ascii
    & clang -O2 -fno-optimize-sibling-calls -fno-omit-frame-pointer fixture.c -o retail.exe
    if ($LASTEXITCODE) { throw 'Fixture compile failed' }
    $exp = (& llvm-readobj --coff-exports retail.exe) -join "`n"
    if ($LASTEXITCODE) { throw 'Fixture export lookup failed' }
    function Rva($symbol) {
        $m = [regex]::Match($exp, "Name: $symbol\s+RVA: (0x[0-9a-fA-F]+)")
        if (!$m.Success) { throw "Missing fixture symbol $symbol" }
        'retail+' + $m.Groups[1].Value
    }
    $map = [ordered]@{
        'retail+0x0114C923' = (Rva admit); 'retail+0x0114C928' = (Rva begin_return)
        'retail+0x08ACEF71' = (Rva job_start); 'retail+0x007A61BC' = (Rva job_retire)
        'retail+0x044AC70B' = (Rva group_return); 'retail+0x044A8840' = (Rva stage_enter)
        'retail+0xE7CB964' = (Rva frame); 'retail+0xE7CB968' = ((Rva frame) + '+4'); 'retail+0xE7CB96C' = ((Rva frame) + '+8')
        'retail+0xAFBEDF0' = (Rva adm); 'retail+0xE3C53A0' = (Rva ring); 'retail+0xE3C53A4' = ((Rva ring) + '+4')
        'retail+0xDCEBCA0' = (Rva scheduler)
    }
    function Remap([string]$text) {
        foreach ($key in $map.Keys) { $text = $text.Replace($key, $map[$key]) }
        $text.Replace('@r13','@rcx').Replace('@rdi','@rcx')
    }
    $bundle = Get-Content -Raw (Join-Path $root 'target/census/cheap-witness.cdb')
    foreach ($line in ($bundle -split '\r?\n')) {
        if ($line -notmatch '^(?:\$\$[^;]*|bp (?:/1 )?retail\+0x[0-9a-f]+ .+; gc"|\.echo CHEAP_WITNESS_ARMED|)$' -or $line -match '\bq\b') {
            throw "Unexpected cheap witness syntax: $line"
        }
    }
    # Historical stall-witness admission command. Only fixture addresses are remapped.
    $old = @'
r @$t15 = 0
bp retail+0x0114C923 "r @$t15 = @$t15 + 1; r @$t16 = 1; r @$t17 = @$tid; .printf \"STALL_ADMIT n=%d tid=%x epoch=%x slot=%x slots=%x adm=%x ring=%x/%x\\n\", @$t15, @$tid, dwo(retail+0xE7CB964), dwo(retail+0xE7CB968), dwo(retail+0xE7CB96C), dwo(retail+0xAFBEDF0), dwo(retail+0xE3C53A0), dwo(retail+0xE3C53A4); .if ((@$t15 & 0x3f) == 1) { .if ($vvalid(poi(retail+0xDCEBCA0)+0x48,0x6c)) { .printf \"STALL_GROUP n=%d sched=%p graph_pending=%x event_word=%x\\n\", @$t15, poi(retail+0xDCEBCA0), dwo(poi(retail+0xDCEBCA0)+0xb0), dwo(poi(retail+0xDCEBCA0)+0x48) } .else { .printf \"STALL_GROUP n=%d sched=%p cleared\\n\", @$t15, poi(retail+0xDCEBCA0) } }; gc"
'@
    '.echo BASELINE_ARMED' | Set-Content baseline.cdb -Encoding ascii
    Remap $old | Set-Content old.cdb -Encoding ascii
    Remap $bundle | Set-Content cheap.cdb -Encoding ascii
    foreach ($trial in 1..$Trials) {
        $order = @('baseline','old','cheap'); if ($trial % 2 -eq 0) { [array]::Reverse($order) }
        foreach ($mode in $order) {
            $command = '-c "$$><' + $mode + '.cdb;bl;g" -G retail.exe'
            $p = Start-Process $Cdb -ArgumentList $command -WorkingDirectory $stage -PassThru -NoNewWindow `
                -RedirectStandardOutput "$stage/$trial-$mode.log" -RedirectStandardError "$stage/$trial-$mode.err"
            if (!$p.WaitForExit(60000)) { $p.Kill($true); throw "Timed out: $mode" }
            $log = Get-Content -Raw "$trial-$mode.log"
            $receipt = [regex]::Match($log, '(?m)^CHEAP_FIXTURE_OK attempts=2000 .*')
            $oldHits = [regex]::Matches($log, '(?m)^STALL_ADMIT n=').Count
            $newHits = [regex]::Matches($log, '(?m)^STALL_ADMIT_FIRST tid=').Count
            if ($p.ExitCode -ne 0 -or !$receipt.Success -or $log -match 'Syntax error|Memory access error|Unable to insert breakpoint') { throw "Fixture failed: $stage/$trial-$mode.log" }
            if ($mode -eq 'old' -and ($oldHits -ne 2000 -or [regex]::Matches($log,'(?m)^STALL_GROUP ').Count -ne 32)) { throw 'Old breakpoint did not fire as expected' }
            if ($mode -eq 'cheap') {
                if ($newHits -ne 1 -or $log -notmatch '(?m)^CHEAP_WITNESS_ARMED' -or $log -notmatch '(?m)^STALL_BEGIN_RET_FIRST tid=' -or
                    $log -notmatch '(?m)^MENU_MAIN_THREAD_RETURN ' -or $log -notmatch '(?m)^MENU_LIFECYCLE_STAGE3_ENTER_04498840 ' -or
                    [regex]::Matches($log,'(?m)^BLK_START ').Count -ne 1 -or [regex]::Matches($log,'(?m)^BLK_RETIRE ').Count -ne 2 -or
                    $log -notmatch '(?m)^BLK_RETIRE .*pending=unreadable' -or $log -notmatch '(?m)^BLK_RETIRE .*pending=0\s*$') { throw "Cheap witness guard, marker or hit-count failure: $stage/$trial-$mode.log" }
            }
            "$trial $mode $($receipt.Value.Trim()) old_hits=$oldHits cheap_hits=$newHits"
        }
    }
} finally { Pop-Location; "Fixture artifacts: $stage" }
