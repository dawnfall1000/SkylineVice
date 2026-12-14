#!/usr/bin/env bash
# Merge accepted card branches into the integration worktree; conflicts in append-only list files
# (installer export/install lists, symbol tables, module registration) are resolved by keeping both
# sides (HEAD first, then theirs). Any other conflicting file stops the run for a manual decision.
# Usage: WT=<integration worktree> bash union_merge.sh <branch>...
# Adjust LISTS for the repo. After the run, the build/stage gate catches duplicated entries.
set -u
cd "${WT:?set WT to the integration worktree}" || exit 1
LISTS='tools/title-startup/installers/abi/attach_ps5_arena.py|tools/title-startup/installers/retail-1.0-symbols.tsv|crates/skylinevice-arena-host/src/lib.rs'
PARSE='tools/title-startup/installers/abi/attach_ps5_arena.py'
for b in "$@"; do
  echo "== $b"
  if ! git merge --no-edit -q "$b" >/dev/null 2>&1; then
    for f in $(git diff --name-only --diff-filter=U); do
      if echo "$f" | grep -qE "^($LISTS)$"; then
        py -3.12 -I - "$f" <<'EOF'
import re, sys
p = sys.argv[1]; s = open(p, encoding='utf-8', newline='').read()
s, n = re.subn(r'<<<<<<< [^\r\n]*\r?\n(.*?)(?:\|\|\|\|\|\|\| [^\r\n]*\r?\n.*?)?=======\r?\n(.*?)>>>>>>> [^\r\n]*\r?\n',
               lambda m: m.group(1) + m.group(2), s, flags=re.S)
open(p, 'w', encoding='utf-8', newline='').write(s); print('  union', p, n)
EOF
        git add "$f"
      else
        echo "  UNRESOLVED $f (decide by hand, then rerun)"; exit 2
      fi
    done
    py -3.12 -I -c "import ast;ast.parse(open('$PARSE',encoding='utf-8').read())" || exit 3
    git commit -q --no-edit || exit 4
  fi
  git merge-base --is-ancestor "$b" HEAD && echo "  in HEAD"
done
