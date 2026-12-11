#!/usr/bin/env bash
# Boot an exported plan; when the heartbeat witness reports a frame-end stall, sample the stalled
# render thread (host stack + raw stack words for guest return addresses) with a noninvasive cdb.
#   tools/boot/stall-sample.sh <prefix> <plan> [samples=4]
# Output: target/<prefix>-sample<k>.txt (k frames + guest return words, ELF VA = word - 0x900000000).
set -u
ROOT=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
cd "$ROOT"
P=${1:?prefix}; PLAN=${2:?plan}; N=${3:-4}
LOG=target/ps5-kyty-$P.log.err
CDB="/c/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe"
SYM=$ROOT/target/$P-sym; mkdir -p "$SYM" "target/$P-dump"
cp target/wk-r57/release/skylinevice_arena.pdb "$SYM/" 2>/dev/null
rm -f "$LOG"
( SKYLINEVICE_HEARTBEAT_WITNESS=6 SKYLINEVICE_HEARTBEAT_PAUSE=1 SKYLINEVICE_HEARTBEAT_DUMP_DIR=$ROOT/target/$P-dump \
  SHOT_AT=${SHOT_AT:-290} BOOT_SECS=${BOOT_SECS:-240} bash tools/boot/boot-only.sh "$P" "$PLAN" > "target/$P.out" 2>&1 ) &
for i in $(seq "${BOOT_SECS:-240}"); do
  sleep 1
  grep -aq "unchanged for 6 s" "$LOG" 2>/dev/null && break
  [ "$i" -gt 20 ] && ! tasklist | grep -qi kyty_emulator && break
done
TID=$(grep -ao "unchanged for 6 s; last native frame end epoch [0-9]* on thread [0-9]*" "$LOG" | head -1 | awk '{print $NF}')
PID=$(tasklist /FI "IMAGENAME eq kyty_emulator.exe" /FO CSV /NH | head -1 | cut -d'"' -f4)
if [ -z "$TID" ]; then echo "no stall witnessed after ${i}s"; wait; exit 1; fi
HEX=$(printf '%x' "$TID")
echo "pid=$PID tid=$TID ($HEX) after ${i}s"
for k in $(seq "$N"); do
  timeout 120 "$CDB" -pv -p "$PID" -y "$SYM" -c ".symopt+0x40; ~~[0x$HEX]s; k 60; .echo ---words; dps @rsp L500; q" > "target/$P-raw$k.txt" 2>&1
  { sed -n '/Child-SP/,/---words/p' "target/$P-raw$k.txt" | cut -c1-220
    echo "--- guest return words (ELF VA)"
    sed -n '/---words/,$p' "target/$P-raw$k.txt" | grep -o '00000009`[0-9a-f]\{8\}' | sed 's/00000009`//' | tr '\n' ' '
    echo
    echo "--- arena words"
    sed -n '/---words/,$p' "target/$P-raw$k.txt" | grep -i 'arena\|skylinevice' | cut -c1-200 | head -60
  } > "target/$P-sample$k.txt"
  sleep 2
done
# every thread once: guest words per thread (who else is parked where)
timeout 300 "$CDB" -pv -p "$PID" -y "$SYM" -c ".symopt+0x40; ~*k 12; q" > "target/$P-allthreads.txt" 2>&1
wait
