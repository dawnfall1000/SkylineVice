"""patch_replay.py FILE CUR_TREE BASE_TREE PATCH...

Rebuild FILE from CUR_TREE, then replay each patch's own edits (difflib opcodes between BASE_TREE and
BASE_TREE+patch), applied bottom-up. Each edit is anchored on the unique base context preceding it; when
that context is not unique (a sibling patch changed the area), it falls back to the unique base context
that FOLLOWS the edit. Use when several worker patches append blocks at the same anchor and git
merge-file interleaves them. To UNDO a patch's edits from a file, pass a reverse diff
(`git diff THEIRS_TREE BASE_TREE -- FILE > rev.patch`) with BASE_TREE=THEIRS_TREE.
Run from the integration worktree root; writes FILE (CRLF) and stages it. Exits non-zero, writing nothing,
when an edit has no unique anchor (resolve that one by hand).
"""
import difflib, os, subprocess, sys, tempfile

f, cur_tree, base_tree, *patches = sys.argv[1:]
idx = os.path.join(tempfile.gettempdir(), 'patch-replay-idx')


def git(*a, env=None):
    return subprocess.run(['git', *a], capture_output=True, check=True, env=env).stdout


def blob(tree, path):
    return git('show', f'{tree}:{path}').decode('utf-8').replace('\r\n', '\n').split('\n')


def place(cur, base, theirs, op):
    tag, i1, i2, j1, j2 = op
    old = base[i1:i2]
    for ctx in (6, 4, 3, 2):
        pre = base[max(0, i1 - ctx):i1]
        hits = [k for k in range(len(pre), len(cur) - len(old) + 1)
                if cur[k - len(pre):k] == pre and cur[k:k + len(old)] == old]
        if len(hits) == 1:
            cur[hits[0]:hits[0] + len(old)] = theirs[j1:j2]
            return True
        post = base[i2:i2 + ctx]
        if post:
            hits = [k for k in range(0, len(cur) - len(old) - len(post) + 1)
                    if cur[k:k + len(old)] == old and cur[k + len(old):k + len(old) + len(post)] == post]
            if len(hits) == 1:
                cur[hits[0]:hits[0] + len(old)] = theirs[j1:j2]
                return True
    return False


cur = blob(cur_tree, f)
for p in patches:
    env = dict(os.environ, GIT_INDEX_FILE=idx)
    git('read-tree', base_tree, env=env)
    git('apply', '--cached', p, env=env)
    theirs_tree = git('write-tree', env=env).decode().strip()
    base, theirs = blob(base_tree, f), blob(theirs_tree, f)
    ops = [o for o in difflib.SequenceMatcher(None, base, theirs, autojunk=False).get_opcodes() if o[0] != 'equal']
    for op in reversed(ops):
        if not place(cur, base, theirs, op):
            sys.exit(f'{os.path.basename(p)}: no unique anchor for {op[0]} base[{op[1]}:{op[2]}] in {f}')
    print(f'{os.path.basename(p)}: replayed {len(ops)} edit(s) into {f}')
open(f, 'w', encoding='utf-8', newline='').write('\r\n'.join(cur))
git('add', f)
