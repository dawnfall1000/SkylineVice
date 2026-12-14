#!/usr/bin/env bash
# Boot the AnyKyty-converted PPSA38500 with AGC call-site tracing.
# usage: run2.sh <name> [seconds]
N=${1:-run2}; T=${2:-1800}
cd /g/gta6-run || exit 1
PAD='G:/gta6-run/pad'; : > /g/gta6-run/pad
export APS5_PAD_INPUT_FILE=$PAD ANYPS5_OVERLAY=1
export APS5_TRACE_CALLS=libSceAgc,libSceAgcDriver,libSceVideoOut,libSceAmpr
export APS5_TRACE_CALLS_FILE="G:/gta6-run/$N.calls"
./app.exe > /g/gta6-run/$N.log 2>&1 &
PID=$!
echo "pid $PID"
for ((s=0; s<T; s+=10)); do
  kill -0 $PID 2>/dev/null || break
  sleep 10
done
if kill -0 $PID 2>/dev/null; then echo "still running after ${T}s"; else wait $PID; echo "exited code $?"; fi
tail -3 /g/gta6-run/$N.log
