#!/usr/bin/env bash
# Boot with the heartbeat witness; when it reports a stalled frame-end clock, sample the stalled
# thread's stack six times with noninvasive cdb (build pdb loaded loosely).
#   bash stall-sample.sh <prefix> <plan-prefix> [witness-seconds]
# Output: target/<prefix>-sample<N>.txt (one call stack each). Run from anywhere.
cd /d/SkylineVice
# The heartbeat thread is usually a starved idle worker: for a frame-end stall prefer
# stall-dump-all.sh (every thread) and use this only to watch one known thread move.
P=${1:?prefix}; PLAN=${2:?plan prefix}; W=${3:-12}
LOG=target/ps5-kyty-$P.log.err
CDB="/c/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe"
mkdir -p target/stall-sym && cp target/wk-r57/release/skylinevice_arena.pdb target/stall-sym/ 2>/dev/null
( SKYLINEVICE_HEARTBEAT_WITNESS=$W SKYLINEVICE_HEARTBEAT_DUMP_DIR=D:/SkylineVice/target/stall-sym \
  SKYLINEVICE_NATIVE_JOBS=${SKYLINEVICE_NATIVE_JOBS:-1} SHOT_AT=${SHOT_AT:-290} BOOT_SECS=${BOOT_SECS:-300} \
  bash tools/boot/boot-only.sh $P $PLAN > target/$P.out 2>&1 ) &
for i in $(seq 290); do sleep 1; grep -aq "unchanged for $W s" $LOG 2>/dev/null && break; done
TID=$(grep -ao "unchanged for $W s; last native frame end epoch [0-9]* on thread [0-9]*" $LOG | head -1 | awk '{print $NF}')
PID=$(tasklist /FI "IMAGENAME eq kyty_emulator.exe" /FO CSV /NH | head -1 | cut -d'"' -f4)
[ -n "$TID" ] && [ -n "$PID" ] || { echo "no stall seen (pid=$PID tid=$TID)"; wait; exit 1; }
HEX=$(printf '%x' "$TID"); echo "pid=$PID tid=$TID after ${i}s"
for k in 1 2 3 4 5 6; do
  timeout 90 "$CDB" -pv -p $PID -y "D:/SkylineVice/target/stall-sym" -c ".symopt+0x40; ~~[0x$HEX]s; k 40; q" 2>&1 \
    | grep -E '^[0-9a-f]{8}`|Inline' | sed 's/^.\{39\}//' > target/$P-sample$k.txt
  sleep 1
done
wait
