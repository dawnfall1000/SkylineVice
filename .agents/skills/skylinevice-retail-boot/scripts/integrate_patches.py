"""integrate_patches.py WT PATCH...  (env KNOWN_TREES="tree1 tree2 ...", newest first)

Integrate worker patches into the integration worktree WT in the given order. A patch that applies
cleanly goes in with `git apply --index`; otherwise its base tree is detected by probing KNOWN_TREES
(plus the current tree) with a temporary GIT_INDEX_FILE, and its per-file edits are replayed with
patch_replay.py (next to this script). New files are taken from base+patch. Stops on the first failure
and prints the tree after every patch -- record those tree ids: they are the restore points and the
candidate bases for later patches.

A failure mid-patch leaves the files replayed before it modified and staged. Undo them (reverse diff
replay, see patch_replay.py) before rerunning that patch, or its edits are duplicated.
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
WT, *PATCHES = sys.argv[1:]
IDX = os.path.join(os.environ.get('TMPDIR') or os.environ.get('TEMP', '.'), 'integrate-probe-idx')
KNOWN = os.environ.get('KNOWN_TREES', '').split()


def git(*a, env=None, check=True):
    r = subprocess.run(['git', '-C', WT, *a], capture_output=True, text=True, env=env)
    if check and r.returncode:
        raise RuntimeError(f"git {' '.join(a)}: {r.stderr.strip()[:400]}")
    return r


def files_in(patch):
    return [l[6:].strip() for l in open(patch, encoding='utf-8', errors='replace') if l.startswith('+++ b/')]


for p in PATCHES:
    name = os.path.basename(p)
    git('update-index', '-q', '--refresh', check=False)
    if git('apply', '--index', '--check', p, check=False).returncode == 0:
        git('apply', '--index', p)
        print(f'CLEAN   {name}  tree {git("write-tree").stdout.strip()}')
        continue
    env = dict(os.environ, GIT_INDEX_FILE=IDX)
    base = None
    for t in KNOWN + [git('write-tree').stdout.strip()]:
        git('read-tree', t, env=env)
        if git('apply', '--cached', '--check', p, env=env, check=False).returncode == 0:
            base = t
            break
    if not base:
        print(f'NOBASE  {name}: {git("apply", "--index", "--check", p, check=False).stderr.strip()[:300]}')
        sys.exit(1)
    cur = git('write-tree').stdout.strip()
    for f in files_in(p):
        in_base = git('cat-file', '-e', f'{base}:{f}', check=False).returncode == 0
        in_cur = git('cat-file', '-e', f'{cur}:{f}', check=False).returncode == 0
        if not in_base and not in_cur:
            git('read-tree', base, env=env)
            git('apply', '--cached', p, env=env)
            t = git('write-tree', env=env).stdout.strip()
            data = subprocess.run(['git', '-C', WT, 'show', f'{t}:{f}'], capture_output=True).stdout
            os.makedirs(os.path.dirname(os.path.join(WT, f)), exist_ok=True)
            open(os.path.join(WT, f), 'wb').write(data)
            git('add', f)
            continue
        r = subprocess.run([sys.executable, '-B', os.path.join(HERE, 'patch_replay.py'), f, cur, base, p],
                           cwd=WT, capture_output=True, text=True)
        if r.returncode:
            print(f'REPLAYFAIL {name} {f}: {(r.stderr or r.stdout).strip()[:300]}')
            sys.exit(1)
    print(f'REPLAY  {name} (base {base[:8]})  tree {git("write-tree").stdout.strip()}')
