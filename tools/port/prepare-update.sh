#!/bin/bash
# Prepare a PS5 retail update dump for SkylineVice: eboot.bin (SELF) -> ELF, modules -> ELF, AnyPS5
# relink -> stock PE, PE bias check, then resolve the 1.0 carrier against the new ELF.
# Read-only on the dump. Run only after the dump copy is complete.
# usage: tools/port/prepare-update.sh <dump-dir|game.pkg> <label>      e.g. G:/PS5DumpV1-002 v1002
#   A .pkg is read in place through tools/dump_path.py (sv-pkgfs reader): only eboot.bin and
#   sce_module/*.prx are copied out (to $W/pkg-input-<label>) for the SELF unwrapper.
# env: MAIN (default D:/SkylineVice), W (default $MAIN/target/wk-r73-port)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && { pwd -W 2>/dev/null || pwd; })"
DUMP="${1:?dump dir or .pkg}"; LABEL="${2:?label}"
MAIN="${MAIN:-D:/SkylineVice}"; W="${W:-$MAIN/target/wk-r73-port}"
OUT="$MAIN/_decomp/ps5-retail-$LABEL"            # ELF lives beside the 1.0 one
STAGE="$MAIN/target/ps5-boot-input-$LABEL"        # unwrapped modules for the relinker
PEDIR="$MAIN/target/ps5-boot-$LABEL"              # stock converted PE
UNWRAP="$MAIN/external/AnyPS5/tools/unwrap_self.py"
RELINKER="$MAIN/target/anyps5-current-full/core/relinker/relinker.exe"
log() { echo "[$(date +%H:%M:%S)] $*"; }
die() { log "FAIL: $*"; exit 1; }

# 0. locate the executable. A game .pkg is read through sv-pkgfs (tools/dump_path.py); copy out the
#    executable and the title PRXs only (never write into the package's directory).
case "$DUMP" in *.pkg|*.PKG) IS_PKG=1;; *) [ -f "$DUMP" ] && IS_PKG=1 || IS_PKG=0;; esac
if [ "$IS_PKG" = 1 ]; then
  DP=(py -3 -I "$ROOT/tools/dump_path.py" --dump "$DUMP")
  PKGIN="$W/pkg-input-$LABEL"; mkdir -p "$PKGIN/sce_module"
  "${DP[@]}" stat eboot.bin >/dev/null || die "no eboot.bin in package $DUMP (or sv-pkgfs cannot read it)"
  "${DP[@]}" cat eboot.bin --out "$PKGIN/eboot.bin" || die "read eboot.bin from $DUMP"
  for m in $("${DP[@]}" ls sce_module | tr -d '\r' | grep -i '\.prx$'); do
    "${DP[@]}" cat "sce_module/$m" --out "$PKGIN/sce_module/$m" || die "read sce_module/$m from $DUMP"
  done
  log "package $DUMP: eboot.bin + $(ls "$PKGIN/sce_module" | wc -l) sce_module PRX read via sv-pkgfs into $PKGIN"
  DUMP="$PKGIN"
fi
EBOOT="$(find "$DUMP" -maxdepth 3 -iname eboot.bin 2>/dev/null | head -1)"
if [ -z "$EBOOT" ]; then
  find "$DUMP" -maxdepth 3 -iname '*.pkg' 2>/dev/null | head -5
  die "no eboot.bin under $DUMP (pass the game .pkg itself, or the installed+patched title folder)"
fi
log "eboot: $EBOOT ($(stat -c %s "$EBOOT") bytes)"
magic="$(od -An -tx1 -N4 "$EBOOT" | tr -d ' ')"
mkdir -p "$OUT" "$STAGE/sce_module" "$PEDIR"
case "$magic" in
  4f153d1d) py -3.12 -I "$UNWRAP" "$EBOOT" "$OUT/eboot.elf" || die "unwrap_self eboot";;
  7f454c46) cp "$EBOOT" "$OUT/eboot.elf";;
  5414f5ee)
    # SELF as stored in a FIH game package (read out by sv-pkgfs): same plaintext layout
    # as the dump's 4f153d1d SELF, only the magic differs. Normalize the magic, unwrap, and
    # refuse the result unless it is an ELF (an encrypted body would not unwrap to one).
    py -3.12 -I -c 'import sys; d=bytearray(open(sys.argv[1],"rb").read()); d[:4]=bytes.fromhex("4f153d1d"); open(sys.argv[2],"wb").write(d)' "$EBOOT" "$OUT/eboot.self" || die "normalize pkg SELF magic"
    py -3.12 -I "$UNWRAP" "$OUT/eboot.self" "$OUT/eboot.elf" || die "unwrap_self eboot (pkg SELF)"
    rm -f "$OUT/eboot.self"
    [ "$(od -An -tx1 -N4 "$OUT/eboot.elf" | tr -d ' ')" = 7f454c46 ] || die "pkg SELF did not unwrap to an ELF (encrypted body?)";;
  *) die "eboot magic $magic is neither a decrypted SELF (4f153d1d), a package SELF (5414f5ee) nor ELF (encrypted dump?)";;
esac
sha256sum "$EBOOT" "$OUT/eboot.elf" | tee "$OUT/SHA256SUMS"
NEW_SHA="$(sha256sum "$OUT/eboot.elf" | cut -d' ' -f1)"

# 1. modules the relinker links against (all PRX of the title's sce_module)
for m in "$DUMP"/sce_module/*.prx; do
  [ -f "$m" ] || continue
  py -3.12 -I "$UNWRAP" "$m" "$STAGE/sce_module/$(basename "$m")" || die "unwrap $(basename "$m")"
done
ls -la "$STAGE/sce_module"

# 2. elfmap: scan + resolve the 1.0 carrier (also writes map/<sha>.json)
W="$W" bash "$ROOT/tools/port/run-elfmap.sh" resolve "$OUT/eboot.elf" 2>&1 | tee "$W/resolve-$LABEL.log"
py -3.12 -I "$ROOT/tools/port/report.py" "$W/carrier-1.0.json" "$W/resolved/$NEW_SHA.tsv" --out "$W/$LABEL" \
  | tee "$W/report-$LABEL.txt"

# 3. stock PE with the pinned AnyPS5 relinker, then confirm the VA->RVA bias the table assumes
"$RELINKER" --windows --registry --windows-diagnostics --sce-module-path "$STAGE" "$OUT/eboot.elf" "$PEDIR/retail.exe" \
  > "$PEDIR/relink.log" 2>&1 || die "relinker (see $PEDIR/relink.log)"
sha256sum "$PEDIR/retail.exe" | tee -a "$OUT/SHA256SUMS"
py -3.12 -I "$ROOT/tools/port/pe_bias_check.py" "$OUT/eboot.elf" "$PEDIR/retail.exe" | tee "$W/pe-bias-$LABEL.txt"
log "done: ELF $OUT/eboot.elf ($NEW_SHA), PE $PEDIR/retail.exe, table $W/resolved/$NEW_SHA.tsv"
log "attach (needs hookbind's resolved-table installers): STOCK_PE=$PEDIR/retail.exe ELF=$OUT/eboot.elf tools/boot/stage-gate.sh --label $LABEL"
