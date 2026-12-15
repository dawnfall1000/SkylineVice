#!/usr/bin/env bash
# Only exercise the dry-run path. No game install or pad file required.
set -eu
launcher="$(dirname "$0")/run2.sh"
dry_run() { bash "$launcher" --dry-run "$@"; }

export APS5_TRACE_CALLS=stale APS5_TRACE_CALLS_FILE=stale APS5_STACK_SAMPLE_MS=0
unset APS5_TRACE_ARGS APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK
export ANYPS5_OVERLAY=0 KYTY_FRAME_PROFILE=custom KYTY_FRAME_PROFILE_GPU_EVERY=9
export KYTY_PSVI='C:/stale.dll' KYTY_PSVI_MODE=drive KYTY_PSVI_CONFIG='{}'
export KYTY_PSVI_SPANS='C:/stale.tsv'
export KYTY_GPU_BREADCRUMBS=1 KYTY_HANG_SNAPSHOT_DIR='C:/stale'
imports='libSceAgc,libSceAgcDriver,libSceVideoOut,libSceAmpr'
trace_file='G:/gta6-run/run-1.test.calls'
absent='<unset>'

check_mode() {
  local expected actual
  expected="APS5_PAD_INPUT_FILE=G:/gta6-run/pad
ANYPS5_OVERLAY=1
APS5_TRACE_CALLS=$1
APS5_TRACE_CALLS_FILE=$2
APS5_TRACE_ARGS=${9-$absent}
APS5_STACK_SAMPLE_MS=$3
KYTY_FRAME_PROFILE=$4
KYTY_FRAME_PROFILE_GPU_EVERY=$5
APS5_STACK_SAMPLE_KIB=${7-$absent}
APS5_STACK_THREADS_PER_TICK=${8-$absent}
KYTY_GPU_BREADCRUMBS=$absent
KYTY_HANG_SNAPSHOT_DIR=$absent
KYTY_PSVI=$absent
KYTY_PSVI_MODE=$absent
KYTY_PSVI_CONFIG=$absent
KYTY_PSVI_SPANS=$absent"
  set -- "${6-}"
  if [[ -z $1 ]]; then set --; fi
  actual=$(dry_run run-1.test 30 "$@")
  if [[ $actual != "$expected" ]]; then
    printf 'unexpected settings for %s\n%s\n' "${1-default}" "$actual" >&2
    exit 1
  fi
}

export APS5_TRACE_ARGS=1 APS5_STACK_SAMPLE_KIB=99 APS5_STACK_THREADS_PER_TICK=99
check_mode "$absent" "$absent" "$absent" off "$absent"
check_mode "$absent" "$absent" "$absent" off "$absent" play
check_mode "$absent" "$absent" "$absent" 1 0 measure
check_mode "$imports" "$trace_file" "$absent" off "$absent" sites
check_mode "$imports" "$trace_file" 20 off "$absent" sample 16 8
check_mode "$imports" "$trace_file" 5 1 "$absent" full
export APS5_TRACE_ARGS=0
check_mode all "$trace_file" "$absent" off "$absent" imports "$absent" "$absent" 1
unset KYTY_GPU_BREADCRUMBS KYTY_HANG_SNAPSHOT_DIR
faults=$(dry_run --gpu-faults run-1.test 30 measure)
[[ $faults == *"KYTY_GPU_BREADCRUMBS=1
KYTY_HANG_SNAPSHOT_DIR=G:/gta6-run/run-1.test.gpu-faults"* ]]
[[ $faults == *"KYTY_FRAME_PROFILE=1"* && $faults == *"APS5_TRACE_CALLS=$absent"* ]]
combined=$(dry_run --gpu-faults --log-imports run-1.test 30)
[[ $combined == *"APS5_TRACE_CALLS=all"* && $combined == *"KYTY_GPU_BREADCRUMBS=1"* ]]
flag_settings=$(dry_run --log-imports run-1.test 30)
mode_settings=$(dry_run run-1.test 30 imports)
[[ $flag_settings == "$mode_settings" ]] || {
  echo '--log-imports differs from imports mode' >&2
  exit 1
}
for dll in 'G:/PSVI observer/psvi_ffi.dll' 'd:\Program Files\PSVI\observer.DlL'; do
  settings=$(dry_run --psvi "$dll" run-1.test 30)
  [[ $settings == *"KYTY_PSVI=$dll
KYTY_PSVI_MODE=observe
KYTY_PSVI_CONFIG={}
KYTY_PSVI_SPANS=$absent" ]]
  [[ $settings == *"APS5_TRACE_CALLS=$absent"* ]]
  combined=$(dry_run --psvi "$dll" --log-imports run-1.test 30)
  [[ $combined == *"APS5_TRACE_CALLS=all"* && $combined == *"KYTY_PSVI=$dll"* ]]
  [[ $combined == "$(bash "$launcher" --log-imports --dry-run --psvi "$dll" run-1.test 30)" ]]
  spans=$(dry_run --psvi "$dll" --trace-spans run-1.test 30)
  [[ $spans == *"KYTY_PSVI_SPANS=G:/gta6-run/run-1.test.psvi-spans.tsv" ]]
  [[ $spans == *"APS5_TRACE_CALLS=$absent"* ]]
  both=$(dry_run --trace-spans --log-imports --psvi "$dll" run-1.test 30)
  [[ $both == *"KYTY_PSVI_SPANS=G:/gta6-run/run-1.test.psvi-spans.tsv" ]]
  [[ $both == *"APS5_TRACE_CALLS=all"* && $both == *"APS5_TRACE_CALLS_FILE=$trace_file"* ]]
done
unset KYTY_PSVI_CONFIG
[[ $(dry_run --psvi C:/observer.DLL run 30 measure) == *"KYTY_PSVI_CONFIG=$absent
KYTY_PSVI_SPANS=$absent" ]]
unset APS5_TRACE_ARGS APS5_STACK_SAMPLE_KIB APS5_STACK_THREADS_PER_TICK
unset APS5_STACK_SAMPLE_MS KYTY_FRAME_PROFILE KYTY_FRAME_PROFILE_GPU_EVERY
check_mode "$absent" "$absent" "$absent" off "$absent"

reject() {
  local status=0
  dry_run "$@" >/dev/null 2>&1 || status=$?
  if (( status != 2 )); then
    printf 'expected usage error for %s, got %s\n' "$*" "$status" >&2
    exit 1
  fi
}
for label in '' ../other 'a\b' 'C:run' 'run name' 'NUL' 'com1.log' 'run.'; do
  reject "$label" 30 play
done
reject run '1+1' play
reject run 30 unknown
reject run 30 play extra
reject --gpu-faults --gpu-faults
reject --gpu-faults ../other 30
reject run 30 --gpu-faults
reject --psvi
reject --trace-spans
reject --trace-spans --log-imports run 30
reject --psvi C:/observer.dll --trace-spans --trace-spans
reject --trace-spans --psvi C:/observer.dll ../other 30
reject --psvi C:/observer.dll run 30 --trace-spans
reject --psvi C:/first.dll --psvi C:/second.dll
reject --psvi --log-imports
reject run --psvi C:/observer.dll
for dll in '' relative.dll 'C:relative.dll' '/tmp/observer.dll' '1:/observer.dll' 'C:/observer.exe' 'C:/.dll' 'C:/folder/.dll' 'C:/observer.dll.bak'; do
  reject --psvi "$dll"
done
for mode in play measure sites imports sample full; do
  reject --log-imports run 30 "$mode"
done
echo 'run2 dry-run checks passed'
