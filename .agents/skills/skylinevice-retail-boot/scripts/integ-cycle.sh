#!/bin/bash
# Parent-only integration cycle for a round worktree: merge branches, build the arena DLL,
# attach the PE, audit byte ranges, check imports/exports, run the map gate, then boot once.
# Usage: integ-cycle.sh LABEL [BRANCH...]      (NO_BOOT=1 runs the gates only)
# Expects in $W: audit_rN.py, check_loader.py, map_gate.py (copy of scripts/map_gate.py),
# boot-<round>-menu1.ps1 (runner call with -PrebuiltPe/-PrebuiltDll/-LibsDir) written by the round's integrator.
# The map gate and pending IDA queues produce REMINDERS, never refusals (user preference):
# they are repeated as the last lines of the output on every exit path, because the parent
# reads results with tail/grep and a reminder in the middle of the output is never seen.
set -u
label="$1"; shift
ROUND=${ROUND:-r21}
WT=D:/SkylineVice-wt/$ROUND
W=D:/SkylineVice/target/wk-integ-$ROUND
S=$W/cycles/$label
mkdir -p "$S"
cd "$WT" || exit 1
log() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$S/cycle.txt"; }
: > "$S/reminders.txt"
remind() { echo "REMINDER: $*" >> "$S/reminders.txt"; log "REMINDER: $*"; }
trap '[ -s "$S/reminders.txt" ] && { echo "===== reminders ====="; cat "$S/reminders.txt"; } | tee -a "$S/cycle.txt"' EXIT

for b in "$@"; do
  if ! git merge -q --no-edit "$b" > "$S/merge-$(basename "$b").txt" 2>&1; then
    U=$(git diff --name-only --diff-filter=U)
    if [ -n "$U" ]; then log "CONFLICT merging $b: $U"; exit 2; fi
  fi
  log "merged $b -> $(git log --oneline -1 | cut -c1-60)"
done

export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=D:/SkylineVice/target/wk-$ROUND CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_NET_OFFLINE=true
cargo build --locked --release -p skylinevice-arena-host > "$S/build.log" 2>&1 || { log "BUILD FAILED"; grep -E "^error" -A6 "$S/build.log" | head -40; exit 3; }
# Clean auto-merges can still break test-profile code: compile the lib tests too.
cargo test --locked --release -p skylinevice-arena-host --lib --no-run > "$S/build-tests.log" 2>&1 || { log "TEST-PROFILE BUILD FAILED"; grep -E "^error" -A6 "$S/build-tests.log" | head -40; exit 3; }
log "build ok"
cp "$CARGO_TARGET_DIR/release/skylinevice_arena.dll" "$W/skylinevice_arena.dll"

export PYTHONPATH=$WT/tools/title-startup
[ -f "$W/retail.exe" ] && mv -f "$W/retail.exe" "$S/retail-previous.exe"
py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe "$W/retail.exe" --arm-c11-aliases --arm-p2-c11-cont --arm-input > "$S/attach.log" 2>&1 || { log "ATTACH FAILED"; tail -15 "$S/attach.log"; exit 4; }
py -3.12 -B "$W/audit_$ROUND.py" "$W/retail.exe" "$label" armed > "$S/audit.log" 2>&1 || { log "AUDIT FAILED"; tail -15 "$S/audit.log"; exit 5; }
grep -E "mismatches|unresolved" "$S/audit.log" | tee -a "$S/cycle.txt"
R=$(command -v llvm-readobj)
"$R" --coff-imports "$W/retail.exe" > "$W/pe-armed-imports.txt" && "$R" --coff-exports "$W/skylinevice_arena.dll" > "$W/dll-exports.txt"
py -3.12 "$W/check_loader.py" > "$S/loader.log" 2>&1 || { log "LOADER CHECK FAILED"; tail -10 "$S/loader.log"; exit 6; }
grep -E "unresolved|DLL exports" "$S/loader.log" | tee -a "$S/cycle.txt"
grep -qE "unresolved armed: \[[^]]" "$S/loader.log" && { log "UNRESOLVED IMPORTS"; exit 6; }

git rev-parse HEAD > "$S/head.txt"
q=$(ls D:/SkylineVice/target/ida-queue-*.json 2>/dev/null | wc -l)
[ "$q" -gt 0 ] && remind "$q IDA queue file(s) not yet applied to the canonical retail.i64; run the single-writer batch with this integration"
[ "${NO_BOOT:-0}" = "1" ] && { log "gates passed, boot skipped"; exit 0; }

# Map-first gate: a reminder, not a refusal.
if ! py -3.12 "$W/map_gate.py" > "$S/map-gate.log" 2>&1; then
  remind "menu-path gate map incomplete; this boot is not map-first: $(head -1 "$S/map-gate.log")"
else head -1 "$S/map-gate.log" | tee -a "$S/cycle.txt"; fi

cd /d/SkylineVice
tasklist | grep -qi "^retail.exe" && { log "a retail.exe is already running, not booting"; exit 7; }
batch="$ROUND-$label"
rm -rf "target/ps5-boot-native-menu-$batch"
sed "s/-Batch $ROUND-menu1/-Batch $batch/; s/ps5-menu-$ROUND-menu1/ps5-menu-$batch/" "$W/boot-$ROUND-menu1.ps1" > "$S/boot.ps1"
log "booting $batch"
pwsh -NoProfile -File "$S/boot.ps1" > "target/ps5-menu-$batch.driver.txt" 2>&1
log "boot finished"
tail -1 "target/ps5-menu-$batch.driver.txt" | tee -a "$S/cycle.txt"
cut -c1-180 "target/ps5-survey-$batch.tsv" 2>/dev/null | head -12 | tee -a "$S/cycle.txt"
grep -c "presented image" "target/ps5-menu-$batch.log.err" | sed 's/^/presented frames: /' | tee -a "$S/cycle.txt"
