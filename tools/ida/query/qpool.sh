#!/usr/bin/env bash
# Run a read-only IDA query on one of the pooled private DB copies (several agents share the pool).
#   bash tools/ida/query/qpool.sh <out.txt> d:<addr> x:<addr> ...     (d: decompile function at addr, x: xrefs to addr)
# Pool: target/rdecomp/db/<n>/retail-ro.i64 ; a slot is held by a lock directory while idat runs.
ROOT=$(cd "$(dirname "$0")/../../.." && { pwd -W 2>/dev/null || pwd; })
out=$1; shift
while :; do
  for n in 0 1 2 3 4 5 6 7; do
    d=$ROOT/target/rdecomp/db/$n
    if mkdir "$d/lock" 2>/dev/null; then
      ( cd "$d" && "/c/Program Files/IDA Professional 9.3/idat.exe" -A -Lq.log -S"$ROOT/tools/ida/query/q.py $out $*" "$d/retail-ro.i64" )
      rc=$?; rmdir "$d/lock"; exit $rc
    fi
  done
  sleep $((RANDOM % 5 + 2))
done
