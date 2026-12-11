"""Run every tests/**/test_*.py with its defaults under the PARENT_ONLY subprocess guard (no cargo/rustc/GPU/title).

Usage (from the repo root): py -3.12 tools/title-startup/tests/run_gpu_free.py [timeout_s] [name-substring ...]
Writes target/gpu-free-results.json and prints pass count plus the last line of each failure.
Tests run in parallel, one interpreter each: SV_TEST_JOBS sets the worker count (default: logical CPU count).
Inputs resolve through ROOT = repo root: _decomp/ps5-retail/eboot.elf, target/ps5-boot-current/retail.exe (stock),
target/wk-integ-r21/retail.exe (integrated stage). In a worktree, junction those into the worktree first.
"""
import concurrent.futures as cf, glob, json, os, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
files = sorted(glob.glob(str(HERE / '**/test_*.py'), recursive=True))
timeout = int(sys.argv[1]) if len(sys.argv) > 1 else 120
sel = sys.argv[2:]
if sel:
    files = [f for f in files if any(s in f for s in sel)]
sep = os.pathsep
env = dict(os.environ, PYTHONPATH=str(HERE.parent) + sep + str(HERE / 'guard'), PYTHONIOENCODING='utf-8')


def run(f):
    try:
        p = subprocess.run(['py', '-3.12', '-B', f], cwd=ROOT, env=env, capture_output=True, text=True,
                           timeout=timeout, encoding='utf-8', errors='replace')
        return f, p.returncode, (p.stdout + p.stderr).strip().splitlines()[-2:]
    except subprocess.TimeoutExpired:
        return f, 'TIMEOUT', []


jobs = int(os.environ.get('SV_TEST_JOBS') or os.cpu_count() or 4)
with cf.ThreadPoolExecutor(jobs) as ex:
    res = list(ex.map(run, files))
out = {os.path.relpath(f, HERE).replace('\\', '/'): [rc, tail] for f, rc, tail in res}
(ROOT / 'target').mkdir(exist_ok=True)
(ROOT / 'target/gpu-free-results.json').write_text(json.dumps(out, indent=1), encoding='utf-8')
print(sum(v[0] == 0 for v in out.values()), 'pass of', len(out))
for k, v in out.items():
    if v[0] != 0:
        print(k, v[0], '|', (v[1][-1] if v[1] else '')[:160])
