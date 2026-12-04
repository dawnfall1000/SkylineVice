"""r37-d1: run the current r21 installer set in memory (GPU-free) and dump patch windows."""
import sys, json, pickle, time
from pathlib import Path
wt = Path('D:/SkylineVice-wt/r37-d1')
sys.path.insert(0, str(wt / 'tools/title-startup'))
import census_join as cj
t = time.time()
stage = cj.Stage(Path('D:/SkylineVice'))
out = Path('D:/SkylineVice/target/wk-r37-d1')
json.dump([[lo - cj.BIAS, hi - cj.BIAS, f, line] for lo, hi, f, line in stage.patch_windows], open(out / 'windows.json', 'w'))
(out / 'stage.bin').write_bytes(bytes(stage.new.data))
print('stage sha', stage.stage_sha, 'old', stage.old_sha, 'windows', len(stage.patch_windows), time.time() - t)
