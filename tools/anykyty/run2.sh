#!/usr/bin/env bash
# Boot the AnyKyty-converted PPSA38500. Import tracing requires an explicit option.
usage() {
  echo 'usage: run2.sh [--dry-run] [--gpu-faults] [--log-imports] [--psvi DLL [--trace-spans]] [name [seconds [play|measure|sites|imports|sample|full]]]' >&2
  exit 2
}

dry_run=0
gpu_faults=0
log_imports=0
trace_spans=0
psvi=
while (( $# )); do
  case $1 in
    --dry-run) (( !dry_run )) || usage; dry_run=1; shift ;;
    --gpu-faults) (( !gpu_faults )) || usage; gpu_faults=1; shift ;;
    --log-imports) (( !log_imports )) || usage; log_imports=1; shift ;;
    --trace-spans) (( !trace_spans )) || usage; trace_spans=1; shift ;;
    --psvi)
      [[ -z $psvi && $# -ge 2 ]] || usage
      psvi=$2
      dll_path=${psvi//\\//}
      [[ $dll_path =~ ^[a-zA-Z]:/([^/:[:cntrl:]]+/)*[^/:[:cntrl:]]+\.[dD][lL][lL]$ ]] || usage
      shift 2
      ;;
    *) break ;;
  esac
done
if (( log_imports )); then
  (( $# <= 2 )) || usage
  mode=imports
else
  (( $# <= 3 )) || usage
  mode=${3-play}
fi
N=${1-run2}
T=${2-1800}
# Keep files under the run directory and avoid Windows device aliases.
[[ $N =~ ^[a-zA-Z0-9_][a-zA-Z0-9_.-]*$ && $N != *. ]] || usage
stem=${N%%.*}
case ${stem^^} in CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9]) usage ;; esac
# The loop below evaluates T as arithmetic.
[[ $T =~ ^(0|[1-9][0-9]{0,8})$ ]] || usage

export APS5_PAD_INPUT_FILE='G:/gta6-run/pad' ANYPS5_OVERLAY=1
unset KYTY_GPU_BREADCRUMBS KYTY_HANG_SNAPSHOT_DIR
if (( gpu_faults )); then
  export KYTY_GPU_BREADCRUMBS=1 KYTY_HANG_SNAPSHOT_DIR="G:/gta6-run/$N.gpu-faults"
fi
unset KYTY_PSVI_SPANS
if (( trace_spans )); then
  [[ -n $psvi ]] || usage
  export KYTY_PSVI_SPANS="G:/gta6-run/$N.psvi-spans.tsv"
fi
if [[ -n $psvi ]]; then
  if (( !dry_run )) && [[ ! -f $dll_path ]]; then
    printf 'PSVI observer DLL not found at %s\n' "$psvi" >&2
    exit 1
  fi
  export KYTY_PSVI="$psvi" KYTY_PSVI_MODE=observe
else
  unset KYTY_PSVI KYTY_PSVI_MODE KYTY_PSVI_CONFIG
fi
trace_sites() {
  export APS5_TRACE_CALLS="${1-libSceAgc,libSceAgcDriver,libSceVideoOut,libSceAmpr}"
  export APS5_TRACE_CALLS_FILE="G:/gta6-run/$N.calls"
}
# Zero still enables the stack sampler. Only an absent variable disables it.
unset APS5_TRACE_CALLS APS5_TRACE_CALLS_FILE APS5_TRACE_ARGS APS5_STACK_SAMPLE_MS KYTY_FRAME_PROFILE_GPU_EVERY
unset APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK
export KYTY_FRAME_PROFILE=off
case $mode in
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

if (( dry_run )); then
  for key in APS5_PAD_INPUT_FILE ANYPS5_OVERLAY APS5_TRACE_CALLS APS5_TRACE_CALLS_FILE APS5_TRACE_ARGS \
             APS5_STACK_SAMPLE_MS KYTY_FRAME_PROFILE KYTY_FRAME_PROFILE_GPU_EVERY \
             APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK \
             KYTY_GPU_BREADCRUMBS KYTY_HANG_SNAPSHOT_DIR \
             KYTY_PSVI KYTY_PSVI_MODE KYTY_PSVI_CONFIG KYTY_PSVI_SPANS; do
    printf '%s=%s\n' "$key" "${!key-<unset>}"
  done
  exit 0
fi

cd /g/gta6-run || exit 1
if (( gpu_faults )); then
  mkdir -p -- "$KYTY_HANG_SNAPSHOT_DIR" || exit 1
fi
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
