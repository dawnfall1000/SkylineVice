#!/bin/bash
# Offline stage gate (no boot): build arena DLL -> attach -> stage_audit -> llvm-readobj -> check_loader.
# usage: tools/boot/stage-gate.sh [--stage <dir>] [--symbols <table>] --label <name>
# env: CARGO_TARGET_DIR (default D:/SkylineVice/target/wk-r57), CARGO_BUILD_JOBS (default: all cores), STOCK_PE, STOCK_PE_SHA256, ELF, LLVM_READOBJ.
# Shared CARGO_TARGET_DIR: path crates hash identically across worktrees, so arena sources are touched
# before the build to keep another worktree's stale rlib from being reused.
set -u
# Windows form (D:/...): stage paths are handed to native py/cargo, which do not understand /d/...
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && { pwd -W 2>/dev/null || pwd; })"
stage=target/stage; label=; symbols=
while [ $# -gt 0 ]; do
  case "$1" in
    --stage) stage="$2"; shift 2;;
    --symbols) symbols="$2"; shift 2;;
    --label) label="$2"; shift 2;;
    *) echo "unknown arg $1" >&2; exit 2;;
  esac
done
[ -n "$label" ] || { echo "usage: $0 [--stage <dir>] --label <name>" >&2; exit 2; }
cd "$ROOT" || exit 1
case "$stage" in ?:*) ;; /*) stage="$(cygpath -m "$stage" 2>/dev/null || echo "$stage")";; *) stage="$ROOT/$stage";; esac
W="$stage"; S="$W/cycles/$label"
mkdir -p "$S"
log() { echo "[$(date +%H:%M:%S)] $*" | tee -a "$S/cycle.txt"; }
STOCK_PE="${STOCK_PE:-D:/SkylineVice/target/ps5-boot-current/retail.exe}"
ELF="${ELF:-D:/SkylineVice/_decomp/ps5-retail/eboot.elf}"
symbol_args=(--elf "$ELF")
[ -n "$symbols" ] && symbol_args+=(--symbols "$symbols")
[ -n "${STOCK_PE_SHA256:-}" ] && symbol_args+=(--stock-pe-sha256 "$STOCK_PE_SHA256")
# CARGO_BUILD_JOBS is left to cargo's default (all cores); set it in the environment to cap the build.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-D:/SkylineVice/target/wk-r57}" \
  CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_NET_OFFLINE=true
if [ -z "${LLVM_READOBJ:-}" ]; then
  LLVM_READOBJ="$(command -v llvm-readobj || true)"
  [ -n "$LLVM_READOBJ" ] || LLVM_READOBJ="$(ls "$LOCALAPPDATA"/Microsoft/WinGet/Packages/MartinStorsjo.LLVM-MinGW.UCRT_*/llvm-mingw-*/bin/llvm-readobj.exe 2>/dev/null | tail -1)"
  [ -n "$LLVM_READOBJ" ] || { log "llvm-readobj not found (set LLVM_READOBJ)"; exit 7; }
fi
export PATH="$(dirname "$LLVM_READOBJ"):$PATH"
find crates -name '*.rs' -exec touch {} +
if ! cargo build --locked --release -p skylinevice-arena-host > "$S/build.log" 2>&1; then
  log "BUILD FAILED"; grep -E "^error" -A6 "$S/build.log" | head -40 | tee -a "$S/cycle.txt"; exit 3; fi
log "build ok"
cp "$CARGO_TARGET_DIR/release/skylinevice_arena.dll" "$W/skylinevice_arena.dll"
[ -f "$W/retail.exe" ] && mv -f "$W/retail.exe" "$S/retail-previous.exe"
if ! py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py "$STOCK_PE" "$W/retail.exe" \
     "${symbol_args[@]}" --arm-c11-aliases --arm-p2-c11-cont --arm-input > "$S/attach.log" 2>&1; then
  log "ATTACH FAILED"; tail -15 "$S/attach.log" | tee -a "$S/cycle.txt"; exit 4; fi
log "attach ok"
if ! py -3.12 -B tools/boot/stage_audit.py "$W/retail.exe" "$label" armed "${symbol_args[@]}" --stock-pe "$STOCK_PE" --out "$S" > "$S/audit.log" 2>&1; then
  log "AUDIT FAILED"; tail -15 "$S/audit.log" | tee -a "$S/cycle.txt"; exit 5; fi
grep -E "mismatches|unresolved" "$S/audit.log" | tee -a "$S/cycle.txt"
"$LLVM_READOBJ" --coff-imports "$W/retail.exe" > "$W/pe-armed-imports.txt" && \
  "$LLVM_READOBJ" --coff-exports "$W/skylinevice_arena.dll" > "$W/dll-exports.txt" || { log "READOBJ FAILED"; exit 6; }
if ! py -3.12 -B tools/boot/check_loader.py "$W" --stock-pe "$STOCK_PE" > "$S/loader.log" 2>&1; then
  log "LOADER CHECK FAILED"; tail -10 "$S/loader.log" | tee -a "$S/cycle.txt"; exit 6; fi
grep -E "unresolved|DLL exports" "$S/loader.log" | tee -a "$S/cycle.txt"
if grep -qE "unresolved armed: \[[^]]" "$S/loader.log"; then log "UNRESOLVED IMPORTS"; exit 6; fi
git rev-parse HEAD > "$S/head.txt"; git write-tree > "$S/tree.txt"
log "gates passed, boot skipped"
