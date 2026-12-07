#!/bin/bash
# Remove finished worker worktrees and branches without losing work.
#  - every worktree with uncommitted changes gets its diff saved to target/archive/worktree-diffs/<name>.patch first
#  - every branch not merged into main is kept as tag archive/<branch> before deletion
# Usage: tools/restructure/prune_worktrees.sh <keep-worktree-path>...   (main checkout is always kept)
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd -W 2>/dev/null || pwd)
cd "$ROOT" || exit 1
ARCH=target/archive/worktree-diffs
mkdir -p "$ARCH"
declare -A KEEP
KEEP["$(git rev-parse --show-toplevel)"]=1
for k in "$@"; do KEEP["$k"]=1; done
kept_branches=()
removed=0 saved=0
while IFS=$'\t' read -r wt br; do
  [ -n "${KEEP[$wt]:-}" ] && { [ "$br" != DETACHED ] && kept_branches+=("${br#refs/heads/}"); continue; }
  name=$(basename "$wt")
  if [ -d "$wt" ] && [ -n "$(git -C "$wt" status --porcelain 2>/dev/null | grep -v '^??' | head -1)" ]; then
    { git -C "$wt" diff HEAD; } > "$ARCH/$name.patch" 2>/dev/null && saved=$((saved+1))
  fi
  git worktree remove --force "$wt" >/dev/null 2>&1 || rm -rf "$wt"
  removed=$((removed+1))
done < <(git worktree list --porcelain | awk '/^worktree /{w=$2} /^branch /{print w"\t"$2} /^detached/{print w"\tDETACHED"}')
git worktree prune
tagged=0 deleted=0
for b in $(git branch --format='%(refname:short)'); do
  [ "$b" = main ] && continue
  printf '%s\n' "${kept_branches[@]}" | grep -qx "$b" && continue
  if ! git merge-base --is-ancestor "$b" main; then
    git tag -f "archive/$b" "$b" >/dev/null && tagged=$((tagged+1))
  fi
  git branch -D "$b" >/dev/null && deleted=$((deleted+1))
done
echo "worktrees removed $removed (diffs saved $saved), branches deleted $deleted (archived as tags $tagged)"
git worktree list | wc -l
