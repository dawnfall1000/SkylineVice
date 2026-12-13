#!/usr/bin/env bash
# Unattended title boot of an exported plan, with a summary of how it ended.
#   tools/boot/boot-only.sh <prefix> <plan-name>      (plan: target/kyty-plan/<plan-name>.svkp + -arena.dll)
# Env: BOOT_SECS (200), SHOT_AT (190), SKYLINEVICE_NATIVE_JOBS (1), SKYLINEVICE_PKG, SV_INPUT_SCRIPT, TRACE_DIR + TRACE_PROBES (svtrace probes),
#      TRACE_CHANNELS (svtrace channels with TRACE_DIR, default probe; e.g. probe,hle for the HLE import-call tracer).
set -u
ROOT=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
cd "$ROOT"
P=${1:?prefix}; PLAN=${2:-$P}
PKG=${SKYLINEVICE_PKG:-G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg}
export SV_INPUT_SCRIPT=${SV_INPUT_SCRIPT:-$ROOT/tools/boot/input-advance-landing.txt}
export SKYLINEVICE_PKGFS_BIN=${SKYLINEVICE_PKGFS_BIN:-$ROOT/target/wk-r57/release}
export SKYLINEVICE_WINDOW=windowed
# Render jobs must go through the native dispatcher: the stock per-job prologue writes the
# console renderer context, which does not exist (fault at ELF 08BD2177). Set 0/observe to override.
export SKYLINEVICE_NATIVE_JOBS=${SKYLINEVICE_NATIVE_JOBS:-1}
export SKYLINEVICE_CAPTURE_TITLE_PNG=$ROOT/target/$P-frame.png
export SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE=$ROOT/target/$P-frame.trigger
rm -f "target/$P-frame.png" "target/$P-frame.trigger"
( sleep "${SHOT_AT:-190}"; touch "target/$P-frame.trigger" ) &

trace=()
[ -n "${TRACE_DIR:-}" ] && trace=(-Trace "$TRACE_DIR" -TraceChannels "${TRACE_CHANNELS:-probe}" -TraceProbes "${TRACE_PROBES:-}")
pwsh -NoProfile -File tools/boot/run-kyty.ps1 -Prefix "$P" -TimeoutSeconds "${BOOT_SECS:-200}" "${trace[@]}" \
  -Plan "target/kyty-plan/$PLAN.svkp" -Arena "target/kyty-plan/$PLAN-arena.dll" -Pkg "$PKG" \
  -Elf _decomp/ps5-retail/eboot.elf > "target/$P-run.txt" 2>&1

L=target/ps5-kyty-$P.log
echo "bink frames: $(grep -a -c bink_frame_upload "$L.err")   log lines: $(wc -l < "$L.err")   effects served: $(grep -a -c 'effect registry: served' "$L.err")"
echo "--- refusals"
py -3.12 -B tools/boot/world_draw_report.py "$L.err"
grep -a -n 'refus\|rejected' "$L.err" | grep -v 'provider refused\|observed' | tail -4 | cut -c1-700
echo "--- last SkylineVice lines"
grep -a 'SkylineVice' "$L.err" | grep -a -v 'postgroup\|sf-hal' | tail -3 | cut -c1-500
echo "--- fault"
grep -a 'Unhandled host' "$L" | head -1
sed -n '/Guest fault context/,/code (pc/p' "$L" | cut -c1-140 | head -7
pc=$(grep -a -o 'Unhandled host exception.*pc=0x[0-9a-f]*' "$L" | head -1 | grep -o '0x[0-9a-f]*$')
if [ -n "$pc" ]; then
  unset PYTHONPATH PYTHONHOME
  echo "--- thunk at $pc (if it is ours)"
  stage=()
  if [ -n "${SKYLINEVICE_RUNTIME_SYMBOLS:-}" ]; then
    stage=(--stage "$(dirname "$SKYLINEVICE_RUNTIME_SYMBOLS")/retail.exe")
  fi
  py -3.12 tools/boot/thunk-at.py "$pc" --plan "target/kyty-plan/$PLAN.svkp" "${stage[@]}" | tail -6
fi
ls -la "target/$P-frame.png" 2>/dev/null | cut -c1-100
