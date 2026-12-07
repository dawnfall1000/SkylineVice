#!/usr/bin/env bash
# Test for bvh-convert. Local only: needs the dump (SKYLINEVICE_DUMP) for the concat scan; never copies packs.
# usage: crates/skylinevice-bvh-convert/test_bvh_convert.sh [concat.rpf]
set -euo pipefail
cd "$(dirname "$0")/../.."
T=target/wk-bvh/target
cargo build --offline --release --manifest-path crates/skylinevice-bvh-convert/Cargo.toml --target-dir "$T" >/dev/null
B="$T/release/bvh-convert.exe"
[ "$("$B" selftest)" = "sha256(abc)=ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" ] && echo "sha256 ok"
if [[ -n ${1:-} ]]; then
  PACK=$1
elif [[ -n ${SKYLINEVICE_DUMP:-} ]]; then
  PACK="$SKYLINEVICE_DUMP/pack/shared_minigame000_bvh4/shared_minigame000_bvh4_concat.rpf"
else
  echo "skipped BVH archive fixture: set SKYLINEVICE_DUMP or pass concat.rpf" >&2
  exit 0
fi
OUT=target/wk-bvh/samples/test; rm -rf "$OUT"; mkdir -p "$OUT"
"$B" scan-concat "$PACK" 12 "$OUT" | tee "$OUT/scan.log"
grep -q "members: 12" "$OUT/scan.log"; ! grep -q FAIL "$OUT/scan.log"
for f in "$OUT"/m_*.bin; do "$B" convert "$f" "${f%.bin}.bvhn" >/dev/null; done
python -I - "$OUT" <<'PY'
import sys,glob,hashlib,struct
for f in sorted(glob.glob(sys.argv[1]+'/m_*.bvhn')):
    d=open(f,'rb').read(); src=open(f[:-5]+'.bin','rb').read()
    assert d[:4]==b'BVHN' and struct.unpack_from('<H',d,4)[0]==1
    assert d[16:48]==hashlib.sha256(src).digest(), 'source hash'
    assert d[-32:]==hashlib.sha256(d[:-32]).digest(), 'content hash'
    n=struct.unpack_from("<I",d,56)[0]; ll=struct.unpack_from("<I",d,60)[0]
    t=96+ll; tags=[(d[t+32*i:t+32*i+4].decode(),struct.unpack_from('<I',d,t+32*i+4)[0]) for i in range(n)]
    assert dict(tags)['TRIS']==0 and dict(tags)['RAWP']==1
    # bounds section decodes to finite floats, min<=max
    o=[struct.unpack_from('<QQ',d,t+32*i+8) for i in range(n)][1]
    b=struct.unpack_from('<6f',d,o[0]); assert all(x==x and abs(x)<1e6 for x in b) and all(b[i]<=b[3+i] for i in range(3))
print('bvhn ok')
PY
# optional extra samples extracted by the BVH8 worker (tiny single-geometry blobs)
ls target/wk-bvh8/samples/shared_minigame000_bvh4-e15-*.bin >/dev/null 2>&1 && "$B" parse target/wk-bvh8/samples/shared_minigame000_bvh4-e15-*.bin | tail -3
echo PASS
