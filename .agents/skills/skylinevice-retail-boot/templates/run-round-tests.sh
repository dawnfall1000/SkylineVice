#!/bin/bash
# Parent-only serial test matrix for an integration round. Copy to target/wk-integ-rN/run-tests.sh,
# fill the t lines from the integrator report (CPU-only first, then SDL, then GPU/window), run it as a
# background process with notify, then read tests/summary.txt.
ROUND=rN
cd /d/SkylineVice-wt/$ROUND || exit 1
export PYTHONPATH=D:/SkylineVice-wt/$ROUND/tools/title-startup CARGO_BUILD_JOBS=4 \
  CARGO_TARGET_DIR=D:/SkylineVice/target/wk-$ROUND \
  SKYLINEVICE_FORMAT_CENSUS=D:/SkylineVice/target/census/row252-formats.tsv
E=D:/SkylineVice/_decomp/ps5-retail/eboot.elf          # ELF
B=D:/SkylineVice/target/ps5-boot-current/retail.exe     # unpatched baseline PE
A=D:/SkylineVice/target/wk-integ-$ROUND/retail.exe      # staged attach PE
LOG=D:/SkylineVice/target/wk-integ-$ROUND/tests; rm -rf $LOG; mkdir -p $LOG
n=0
# t NAME CMD...: one log per test, one summary line with rc and the last result line.
t() { n=$((n+1)); local name="$1"; shift; local f="$LOG/$(printf %02d $n)-$name.log"; "$@" > "$f" 2>&1; local rc=$?
  printf "%-3s %-34s rc=%-3s %s\n" "$n" "$name" "$rc" "$(grep -aE 'test result:|passed|failed|FAIL|Error|error\[' "$f" | tail -1 | cut -c1-110)" | tee -a $LOG/summary.txt; }
# A. CPU-only
# t A1-example cargo test --locked --release -p sv-frame some_module -- --test-threads=1
# t A2-example py -3.12 tools/title-startup/tests/prim/test_ps5_example.py
# B. SDL (no GPU): own target dir, SDL3's CMake step collides with a shared one
# CARGO_TARGET_DIR=D:/SkylineVice/target/wk-$ROUND-sdl t B1-sv-input cargo test -p sv-input --release --locked
# C. GPU / window, strictly one at a time
# t C1-example cargo test --locked --release -p skylinevice-arena-host --lib some_gpu_test -- --exact
echo DONE >> $LOG/summary.txt
