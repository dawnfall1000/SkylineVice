#!/usr/bin/env bash
# Boot with the heartbeat witness at 12 s; when the frame-end clock has been frozen for 17 s,
# dump every thread of the live title (noninvasive cdb): host stack + deep guest word scan.
#   bash stall-dump-all.sh <prefix> <plan-prefix>
# Output: target/<prefix>-threads.txt (=== thread N blocks). Name guest words with names.tsv
# (ELF VA = word - 0x900000000). Indices are looped one by one: '~*e' prints only one thread
# in noninvasive mode.
cd /d/SkylineVice
P=${1:?prefix}; PLAN=${2:?plan prefix}
LOG=target/ps5-kyty-$P.log.err
CDB="/c/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe"
( SKYLINEVICE_HEARTBEAT_WITNESS=12 SKYLINEVICE_NATIVE_JOBS=${SKYLINEVICE_NATIVE_JOBS:-1} \
  SHOT_AT=${SHOT_AT:-380} BOOT_SECS=${BOOT_SECS:-400} \
  bash tools/boot/boot-only.sh $P $PLAN > target/$P.out 2>&1 ) &
for i in $(seq 390); do sleep 1; grep -aq "unchanged for 17 s" $LOG 2>/dev/null && break; done
grep -aq "unchanged for 17 s" $LOG || { echo "no stall seen"; grep -a -E "bink|Unhandled" target/$P.out; wait; exit 1; }
PID=$(tasklist /FI "IMAGENAME eq kyty_emulator.exe" /FO CSV /NH | head -1 | cut -d'"' -f4)
case "$PID" in ''|*[!0-9]*) echo "title gone (pid=$PID)"; wait; exit 1;; esac
echo "pid=$PID after ${i}s"
CMDS=""
for t in $(seq 0 140); do CMDS="$CMDS~${t}s; .printf \"=== thread ${t}\\n\"; r rip; k 25; dps @rsp L3000; "; done
timeout 600 "$CDB" -pv -p $PID -c "$CMDS q" > target/$P-threads.txt 2>&1
echo "dump lines $(wc -l < target/$P-threads.txt)"
wait
