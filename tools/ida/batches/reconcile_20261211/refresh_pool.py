"""Refresh query slots only after acquiring their qpool locks; verify every copy."""
import json
from pathlib import Path
import shutil
import time

from publish_canonical import ROOT, D, DB, sha

pin = json.loads((D/'pins.json').read_text(encoding='utf-8'))['post_verify']
assert sha(DB) == pin
pool = ROOT/'target/rdecomp/db'
remaining = list(range(2,8))+[0,1]  # Leave the preferred query slots free until last.
receipts = {}
deadline = time.monotonic() + 180
while remaining and time.monotonic() < deadline:
    for i in remaining[:]:
        slot = pool/str(i)
        lock = slot/'lock'
        try:
            lock.mkdir()
        except FileExistsError:
            continue
        try:
            dest = slot/'retail-ro.i64'
            assert dest.is_file()
            assert not [p for p in slot.glob('retail-ro.*') if p.suffix.lower() in ('.id0','.id1','.id2','.nam','.til','.dmp')]
            temp = slot/'retail-ro.reconcile_20261211.tmp'
            assert not temp.exists()
            try:
                shutil.copyfile(DB, temp)
                assert sha(temp) == pin
                temp.replace(dest)
                assert sha(dest) == pin
            finally:
                temp.unlink(missing_ok=True)
            receipts[str(i)] = pin
            remaining.remove(i)
        finally:
            lock.rmdir()
    if remaining:
        time.sleep(2)
(D/'pool-done.json').write_text(json.dumps(receipts,indent=2,sort_keys=True)+'\n',encoding='utf-8')
assert not remaining, ('still locked',remaining)
print(f'{len(receipts)} slots refreshed to {pin}')
