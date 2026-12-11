"""Extract selected *local* SGD5 CS wrappers for offline analysis only.
Matches startup_effect_db.rs framing. Never commit generated .sga payloads.
"""
import argparse
import hashlib
import json
import struct
from pathlib import Path
p = argparse.ArgumentParser()
p.add_argument('archive')
p.add_argument('output')
a = p.parse_args()
with Path(a.archive).open('rb') as f:
    f.seek(0x40000)
    b = f.read(0x0E900DBF)
at = 0
def raw(n):
    global at
    assert 0 <= n <= len(b)-at
    z = b[at:at+n]
    at += n
    return z
def word(): return struct.unpack('<I', raw(4))[0]
def sized(): return raw(word())
assert raw(4) == b'SGD5'
raw(8)
for _ in range(word()): sized()
sized()
out = Path(a.output)
out.mkdir(parents=True, exist_ok=True)
manifest = {'slice_sha256': hashlib.sha256(b).hexdigest(), 'slice_size': len(b), 'stages': []}
wanted = {33, 36, 47, 48, 49, 50, 51, 53, 2640, 2644, 2645, 2646}
for fam in range(6):
    count = word()
    for ordinal in range(count):
        n = raw(raw(1)[0])[:-1].decode('ascii')
        flags = raw(1)[0]
        start = at+4
        wrapper = sized()
        key = raw(8).hex()
        meta = raw(0x90)
        sized()
        if fam != 5 or ordinal not in wanted: continue
        assert wrapper[:8] == b'sgaProg\0'
        hl, cl = struct.unpack_from('<II', wrapper, 8)
        code = wrapper[16+hl:16+hl+cl]
        assert len(code) == cl
        path = out / f'cs-{ordinal}.sga'
        path.write_bytes(wrapper)
        manifest['stages'].append(dict(family=fam, ordinal=ordinal, name=n,
            flags=flags, key=key, wrapper_slice_offset=start, wrapper_size=len(wrapper),
            wrapper_sha256=hashlib.sha256(wrapper).hexdigest(), code_bytes=cl,
            code_sha256=hashlib.sha256(code).hexdigest(), metadata_hex=meta.hex()))
(out / 'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
print(json.dumps(manifest, indent=2))
