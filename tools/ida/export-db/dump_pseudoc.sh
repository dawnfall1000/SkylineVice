#!/usr/bin/env bash
# Bulk pseudo-C dump over the pooled private IDA copies (target/rdecomp/db/<n>).
#   bash tools/ida/export-db/dump_pseudoc.sh [out_dir] [first_slot] [last_slot]
# Defaults: target/pseudoc, slots 2..7 (slots 0 and 1 stay free for qpool.sh queries).
# Each slot runs one shard and holds the slot's lock directory while it runs. Resumable.
ROOT=$(cd "$(dirname "$0")/../../.." && { pwd -W 2>/dev/null || pwd; })
OUT=${1:-$ROOT/target/pseudoc}; A=${2:-2}; B=${3:-7}; N=$((B - A + 1))
mkdir -p "$OUT"
for n in $(seq "$A" "$B"); do
  d=$ROOT/target/rdecomp/db/$n
  until mkdir "$d/lock" 2>/dev/null; do sleep 5; done
  ( cd "$d" && "/c/Program Files/IDA Professional 9.3/idat.exe" -A -Lpseudoc.log \
      -S"$ROOT/tools/ida/export-db/dump_pseudoc.py $OUT $((n - A)) $N" "$d/retail-ro.i64"; rmdir "$d/lock" ) &
done
wait
echo "shards done: $(ls "$OUT"/done-* 2>/dev/null | wc -l)/$N   files: $(find "$OUT" -name '*.c' | wc -l)   failed: $(cat "$OUT"/failed-*.tsv 2>/dev/null | wc -l)"
