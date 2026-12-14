#!/usr/bin/env bash
# Probe-free frame-end stall reader. Boots a plan, waits for the real stall (heartbeat
# 'unchanged for 17 s'), then reads scheduler counters, the audio epoch and every row of the
# frame scheduler C354748 live with cdb, twice, 3 s apart. Trust sample 1: the title watchdog
# (~30 s after the last frame) can reset the batch before later samples.
# Row layout: +0x50 invoke, +0xDC hash, +0xE0 phase, +0xF0 state (2 = waiting on predecessors,
# remaining counter bytes +203/+204; successor list count +114, records from +120).
# Usage: bash stall-live-state.sh <prefix> [plan]   (run from D:/SkylineVice)
set -u
cd /d/SkylineVice
P=${1:?prefix}; PLAN=${2:-$P}
LOG=target/ps5-kyty-$P.log.err
OUT=target/$P-livestate.txt
CDB="/c/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe"
( SV_INPUT_SCRIPT=D:/SkylineVice/tools/boot/input-advance-landing.txt SKYLINEVICE_HEARTBEAT_WITNESS=12 \
  SKYLINEVICE_NATIVE_JOBS=1 SHOT_AT=380 BOOT_SECS=400 \
  bash tools/boot/boot-only.sh $P $PLAN > target/$P.out 2>&1 ) &
for i in $(seq 390); do
  sleep 1
  grep -aq "unchanged for 17 s" $LOG 2>/dev/null && break
done
PID=$(tasklist /FI "IMAGENAME eq kyty_emulator.exe" /FO CSV /NH | head -1 | cut -d'"' -f4)
case "$PID" in (*[!0-9]*|"") echo "no title process (earlier stop?): see target/$P.out"; wait; exit 1;; esac
Q='r $t0=poi(0x90E7BB860); .printf "audio epoch\n"; dd @$t0+0x1548 L1; r $t1=poi(0x90C354748); .printf "sched outer +48, rows left +b0, count/table\n"; dd @$t1+0x48 L1; dd @$t1+0xb0 L1; dd @$t1+0x3c L1; r $t3=poi(@$t1+0x40); .for (r $t4=0; @$t4 < dwo(@$t1+0x3c); r $t4=@$t4+1) { r $t5=poi(@$t3+@$t4*8); .printf "ROW %d %p inv=%p hash=%x ph=%x st=%x pred=%x rem=%x succ=%x\n", @$t4, @$t5, poi(@$t5+0x50), dwo(@$t5+0xdc), by(@$t5+0xe0), dwo(@$t5+0xf0), by(@$t5+0xc9), by(@$t5+0xcc), by(@$t5+0x72); db @$t5+0x50 L0xb0 }; ~3s; k 12;'
: > $OUT
for k in 1 2; do
  echo "== sample $k" >> $OUT
  # no output filter: a marker-based sed filter silently dropped everything once
  timeout 120 "$CDB" -pv -p $PID -c "$Q q" >> $OUT 2>&1
  sleep 3
done
echo "pid=$PID after ${i}s; rows: $(grep -ac '^ROW' $OUT)"
wait
