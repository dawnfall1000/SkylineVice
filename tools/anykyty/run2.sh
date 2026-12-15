#!/usr/bin/env bash
# Boot the AnyKyty-converted PPSA38500. Omit the mode for the original
# import trace with inherited stack sampling and frame profiler settings.
usage() {
  echo 'usage: run2.sh [--dry-run] [name [seconds [play|measure|sites|imports|sample|full]]]' >&2
  exit 2
}

dry_run=0
if [[ ${1-} == --dry-run ]]; then dry_run=1; shift; fi
(( $# <= 3 )) || usage
N=${1-run2}
T=${2-1800}
# Keep files under the run directory and avoid Windows device aliases.
[[ $N =~ ^[a-zA-Z0-9_][a-zA-Z0-9_.-]*$ && $N != *. ]] || usage
stem=${N%%.*}
case ${stem^^} in CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9]) usage ;; esac
# The loop below evaluates T as arithmetic.
[[ $T =~ ^(0|[1-9][0-9]{0,8})$ ]] || usage

export APS5_PAD_INPUT_FILE='G:/gta6-run/pad' ANYPS5_OVERLAY=1
trace_sites() {
  export APS5_TRACE_CALLS="${1-libSceAgc,libSceAgcDriver,libSceVideoOut,libSceAmpr}"
  export APS5_TRACE_CALLS_FILE="G:/gta6-run/$N.calls"
}
if (( $# < 3 )); then
  trace_sites
else
  # Zero still enables the stack sampler. Only an absent variable disables it.
  unset APS5_TRACE_CALLS APS5_TRACE_CALLS_FILE APS5_TRACE_ARGS APS5_STACK_SAMPLE_MS KYTY_FRAME_PROFILE_GPU_EVERY
  unset APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK
  export KYTY_FRAME_PROFILE=off
  case $3 in
    play) ;;
    measure) export KYTY_FRAME_PROFILE=1 KYTY_FRAME_PROFILE_GPU_EVERY=0 ;;
    sites) trace_sites ;;
    imports) trace_sites all; export APS5_TRACE_ARGS=1 ;;
    sample)
      trace_sites
      export APS5_STACK_SAMPLE_MS=20 APS5_STACK_SAMPLE_KIB=16 APS5_STACK_THREADS_PER_TICK=8
      ;;
    full)
      trace_sites
      export APS5_STACK_SAMPLE_MS=5 KYTY_FRAME_PROFILE=1
      ;;
    *) usage ;;
  esac
fi

if (( dry_run )); then
  for key in APS5_PAD_INPUT_FILE ANYPS5_OVERLAY APS5_TRACE_CALLS APS5_TRACE_CALLS_FILE APS5_TRACE_ARGS \
             APS5_STACK_SAMPLE_MS KYTY_FRAME_PROFILE KYTY_FRAME_PROFILE_GPU_EVERY \
             APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK; do
    printf '%s=%s\n' "$key" "${!key-<unset>}"
  done
  exit 0
fi

cd /g/gta6-run || exit 1
: > pad || exit 1
./app.exe > "$N.log" 2>&1 &
PID=$!
echo "pid $PID"
for ((s=0; s<T; s+=10)); do
  kill -0 $PID 2>/dev/null || break
  sleep 10
done
if kill -0 $PID 2>/dev/null; then echo "still running after ${T}s"; else wait $PID; echo "exited code $?"; fi
tail -3 "$N.log"
