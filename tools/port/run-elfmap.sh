#!/bin/bash
# sv-elfmap pipeline: build, scan the 1.0 ELF, census, carry, then resolve the carrier against a target ELF.
# usage:
#   tools/port/run-elfmap.sh selftest                 # 1.0 identity + synthetic shifted copy (exit 1 on any miss)
#   tools/port/run-elfmap.sh resolve <target.elf>     # e.g. the 1.002 ELF; writes $W/resolved/<sha>.tsv
# env: W (work dir, default D:/SkylineVice/target/wk-r73-port), OLD_ELF, SITES (stage-audit app-windows TSV)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && { pwd -W 2>/dev/null || pwd; })"
W="${W:-D:/SkylineVice/target/wk-r73-port}"
OLD_ELF="${OLD_ELF:-D:/SkylineVice/_decomp/ps5-retail/eboot.elf}"
MAIN="${MAIN:-D:/SkylineVice}"
SITES="${SITES:-$MAIN/target/stage/cycles/r72main/r72main-app-windows.tsv}"
OLD_SHA=8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$W/cargo}" CARGO_NET_OFFLINE=true
E="$CARGO_TARGET_DIR/release/elfmap.exe"
mkdir -p "$W"
log() { echo "[$(date +%H:%M:%S)] $*"; }

build() {
  cargo build --release --locked --manifest-path "$ROOT/crates/sv-elfmap/Cargo.toml" >"$W/build.log" 2>&1 \
    || { tail -30 "$W/build.log"; exit 3; }
}

carry() {
  "$E" scan "$OLD_ELF" --out "$W/map"
  py -3.12 -I "$ROOT/tools/port/census_hardcoded.py" --repo "$ROOT" --map "$W/map/$OLD_SHA.funcs.tsv" \
    --elf "$OLD_ELF" --out "$W/census"
  cp "$SITES" "$W/sites-app-windows.tsv"
  local names=(--names "$MAIN/IDA-Names-PS5-Retail.md")
  while IFS= read -r f; do names+=(--names "$f"); done < <(find "$MAIN/target/rmap" -name names.tsv -not -path '*/raw/*' | sort)
  "$E" carry "$OLD_ELF" --out "$W/carrier-1.0.json" "${names[@]}" --sites "$W/sites-app-windows.tsv" \
    --keys "$W/census/census-keys.tsv" 2>&1 | grep -v '^names '
}

case "${1:-}" in
  selftest)
    build; carry
    log "identity: resolve the 1.0 carrier against the 1.0 ELF"
    "$E" resolve "$W/carrier-1.0.json" "$OLD_ELF" --out "$W/resolved" --old-elf "$OLD_ELF" 2>&1 | tee "$W/selftest-identity.txt"
    "$E" check "$W/resolved/$OLD_SHA.tsv" --identity --json "$W/resolved/$OLD_SHA.json" 2>&1 | head -1 | tee -a "$W/selftest-identity.txt"
    py -3.12 -I "$ROOT/tools/port/report.py" "$W/carrier-1.0.json" "$W/resolved/$OLD_SHA.tsv" --expect identity \
      --out "$W/selftest/identity" | tee -a "$W/selftest-identity.txt"
    TEXTEND=$(awk 'NR==2' /dev/null; echo 8F692DC)
    AT=$(awk -F'\t' 'NR>1 && $3=="eh" && strtonum("0x"$1) >= 0x4000000 {print $1; exit}' "$W/map/$OLD_SHA.funcs.tsv")
    PAD=1230
    mkdir -p "$W/selftest"
    for variant in shifted mutated; do
      log "$variant: insert 0x$PAD bytes at 0x$AT and re-link${variant/shifted/}"
      extra=()
      if [ "$variant" = mutated ]; then
        { cut -f1 "$W/census/census-keys.tsv" | tail -n +2
          awk -F'\t' 'NR>1 {printf "%08X\n", strtonum("0x"$1) - 0x10000}' "$W/sites-app-windows.tsv"; } > "$W/selftest/hook-keys.txt"
        extra=(--mutate-keys "$W/selftest/hook-keys.txt" --mutate-every 10)
      fi
      "$E" synth-shift "$OLD_ELF" "$W/selftest/eboot-$variant.elf" --at "$AT" --pad "$PAD" "${extra[@]}" 2>&1 | tee "$W/selftest-$variant.txt"
      NEW_SHA=$(sha256sum "$W/selftest/eboot-$variant.elf" | cut -d' ' -f1)
      "$E" resolve "$W/carrier-1.0.json" "$W/selftest/eboot-$variant.elf" --out "$W/selftest" --old-elf "$OLD_ELF" 2>&1 | tee -a "$W/selftest-$variant.txt"
      "$E" check "$W/selftest/$NEW_SHA.tsv" --shift "$AT:$PAD:$TEXTEND" --json "$W/selftest/$NEW_SHA.json" 2>&1 | head -1 | tee -a "$W/selftest-$variant.txt"
      py -3.12 -I "$ROOT/tools/port/report.py" "$W/carrier-1.0.json" "$W/selftest/$NEW_SHA.tsv" --expect "$AT:$PAD:$TEXTEND" \
        --out "$W/selftest/$variant" | tee -a "$W/selftest-$variant.txt"
    done
    ;;
  resolve)
    T="${2:?target elf}"
    build
    [ -f "$W/carrier-1.0.json" ] || carry
    "$E" scan "$T" --out "$W/map"
    "$E" resolve "$W/carrier-1.0.json" "$T" --out "$W/resolved" --old-elf "$OLD_ELF"
    ;;
  *) sed -n 2,6p "$0"; exit 2;;
esac
