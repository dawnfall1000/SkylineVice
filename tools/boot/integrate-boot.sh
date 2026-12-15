#!/usr/bin/env bash
# One integration cycle: optional merge, stage gate, tests, plan export, unattended boot, summary.
#   tools/boot/integrate-boot.sh <prefix> [branch-or-""] ["test filters"]
# Env: BOOT_FOR (work-list item this boot verifies; logged in target/boot-ledger.tsv), BOOT_SECS (200), SHOT_AT (190, seconds until the title PNG trigger), SKIP_BOOT=1,
#      SKYLINEVICE_PKG (title package), CARGO_TARGET_DIR (default target/wk-r57),
#      SV_INPUT_SCRIPT (default: advance the landing screen).
# Logs: target/<prefix>-gate.txt, target/<prefix>-plan.log, target/ps5-kyty-<prefix>.log[.err]
set -u
ROOT=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
cd "$ROOT"
unset PYTHONPATH PYTHONHOME
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target/wk-r57}
P=${1:?prefix}; BR=${2:-}; TESTS=${3:-}
PKG=${SKYLINEVICE_PKG:-G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg}

wait_lock() { for _ in $(seq 30); do [ -e .git/index.lock ] || return 0; sleep 2; done; rm -f .git/index.lock; }

if [ -n "$BR" ]; then
  wait_lock
  for b in $BR; do
    git merge -q --no-edit "$b" 2>&1 | tail -3
    git merge-base --is-ancestor "$b" HEAD || { echo "merge of $b did not land"; exit 1; }
  done
fi
git log --oneline -1 | cut -c1-90

# A shared target dir reuses stale rlibs across worktrees: force the workspace crates to rebuild.
find crates -name lib.rs -path '*/src/lib.rs' -exec touch {} +

bash tools/boot/stage-gate.sh --label "$P" > "target/$P-gate.txt" 2>&1; tail -1 "target/$P-gate.txt"

# Boot ledger (reminder only): which work-list item this boot verifies (BOOT_FOR) and whether the
# boundary census moved since the last boots. AGENTS.md: boots verify merged work, they do not discover.
COV=$(py -3.12 -B tools/census/boundary_coverage.py "${STOCK_PE:-target/ps5-boot-current/retail.exe}" target/stage/retail.exe 2>&1 | grep -o "'UNCOVERED': [0-9]*" | tail -1 | grep -o '[0-9]*$')
py -3.12 -I tools/boot/boot_ledger.py "$P" "${COV:-?}" "${BOOT_FOR:-}"
grep -q "gates passed" "target/$P-gate.txt" || { echo "gate failed: target/$P-gate.txt"; exit 1; }

export SKYLINEVICE_RUNTIME_SYMBOLS=$ROOT/target/stage/skylinevice_arena.svsym
export SKYLINEVICE_FORMAT_CENSUS=$ROOT/target/census/row252-formats.tsv
export VK_LOADER_LAYERS_DISABLE='~implicit~'
# Each filter is "crate:filter" or just "filter" (arena host).
for t in $TESTS; do
  case "$t" in *:*) crate=${t%%:*}; filt=${t#*:} ;; *) crate=skylinevice-arena-host; filt=$t ;; esac
  echo "test $crate $filt: $(cargo test --locked --release -p "$crate" --lib "$filt" 2>&1 | grep -E 'test result|FAILED|^error|panicked' | head -4)"
done

mkdir -p target/kyty-plan
cp "$CARGO_TARGET_DIR/release/skylinevice_arena.dll" "target/kyty-plan/$P-arena.dll"
export_plan() {
  py -3.12 tools/kyty/export_kyty_plan.py $1 --symbols-dir target/stage _decomp/ps5-retail/eboot.elf \
    target/ps5-boot-current/retail.exe target/stage/retail.exe "target/kyty-plan/$P.svkp" > "target/$P-plan.log" 2>&1
}
# The unmapped .svtext references move with every build: collect them from a first export.
export_plan ""
acc=$(grep -ao '^0x[0-9a-f]* memory reference into None' "target/$P-plan.log" | awk '{printf "--accept-unmapped %s ", substr($1,3)}')
export_plan "$acc" || { echo "plan export failed: target/$P-plan.log"; exit 1; }

[ "${SKIP_BOOT:-0}" = 1 ] && { echo "boot skipped"; exit 0; }
exec bash tools/boot/boot-only.sh "$P" "$P"
