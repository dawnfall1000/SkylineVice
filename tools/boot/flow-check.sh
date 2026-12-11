#!/usr/bin/env bash
# Startup-flow check: one unattended boot with an audio peak sampler, a 0.4 s progress log and a
# thread dump when the log stops moving.
#   BOOT_SECS=70 SHOT_AT=10 bash tools/boot/flow-check.sh <prefix> <plan-name>
# Outputs (target/): <prefix>.out (boot-only summary), <prefix>-progress.tsv (ms since the process
# appeared, intro frames uploaded, stderr log lines), <prefix>-audio.tsv, <prefix>-stall.txt (only
# when the stderr log stood still for STALL_MS, default 10000, before the intro finished: all
# thread stacks from a non-invasive cdb attach).
# Run one boot at a time and nothing else heavy next to it: a parallel build slows the intro to
# 15-20 fps, and the audio sampler follows the process name, not one pid.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
cd "$ROOT"
P=${1:?prefix}; PLAN=${2:-$P}
BOOT_SECS=${BOOT_SECS:-70}; export BOOT_SECS
CDB=${CDB:-C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe}
while tasklist | grep -qi kyty_emulator; do sleep 1; done
rm -f "target/ps5-kyty-$P.log.err" "target/$P-stall.txt"
bash tools/boot/boot-only.sh "$P" "$PLAN" > "target/$P.out" 2>&1 &
sleep 1
pwsh -NoProfile -File tools/boot/audio-peak.ps1 -Seconds $((BOOT_SECS + 5)) -IntervalMs 250 \
  -Out "target/$P-audio.tsv" > "target/$P-audio.log" 2>&1 &
: > "target/$P-progress.tsv"
t0=""; last=-1; lastt=0; dumped=0
for i in $(seq $((BOOT_SECS * 2 + 40))); do
  if [ -z "$t0" ]; then tasklist 2>/dev/null | grep -qi kyty_emulator && t0=$(date +%s%3N); fi
  if [ -n "$t0" ]; then
    now=$(( $(date +%s%3N) - t0 ))
    n=$(grep -a -c bink_frame_upload "target/ps5-kyty-$P.log.err" 2>/dev/null); n=${n:-0}
    l=$(wc -l < "target/ps5-kyty-$P.log.err" 2>/dev/null); l=${l:-0}
    printf '%s\t%s\t%s\n' "$now" "$n" "$l" >> "target/$P-progress.tsv"
    if [ "$l" != "$last" ]; then last=$l; lastt=$now; fi
    if [ $dumped = 0 ] && [ "$l" -gt "${STALL_MIN_LINES:-200}" ] && [ $((now - lastt)) -gt "${STALL_MS:-10000}" ] && [ "$n" -lt 450 ]; then
      dumped=1
      pid=$(tasklist | grep -i kyty_emulator | sort -k5 | tail -1 | awk '{print $2}')
      echo "stall at $now ms, log lines $l, intro frames $n, pid $pid" > "target/$P-stall.txt"
      "$CDB" -pv -p "$pid" -y "$ROOT/target/wk-r57/release" -c "~*k 40;qd" >> "target/$P-stall.txt" 2>&1
    fi
    [ "$i" -gt 20 ] && ! tasklist | grep -qi kyty_emulator && break
  fi
  sleep 0.4
done
wait
head -1 "target/$P.out"
grep -a 'Unhandled host' "target/ps5-kyty-$P.log" | head -1 | cut -c1-100
[ -e "target/$P-stall.txt" ] && head -1 "target/$P-stall.txt"
echo "intro frames by second:"
awk -F'\t' '{b=int($1/1000); n[b]=$2; if(b>mx)mx=b} END{for(i=0;i<=mx;i+=2) printf "%d:%s ", i, n[i]; print ""}' "target/$P-progress.tsv"
echo "audio peak by second:"
tr ',' '.' < "target/$P-audio.tsv" | tr -d '\r' | awk -F'\t' 'NR>1{b=int($1/1000); if($3>m[b])m[b]=$3; if(b>mx)mx=b} END{for(i=0;i<=mx;i++) printf "%d:%.2f ", i, m[i]; print ""}'
