# December 11 session closeout

The consolidated source is on `main` at `ce4cb56e`. This is a source checkpoint, not a playable build. The last earlier boot, r452a, stopped at the installer trap `0131FDAA` during job 62 (flip 1,335). It did not demonstrate a complete world frame. See [measurements](../boundary-coverage/stall-frame-end.md) and [review findings](../boundary-coverage/batch2-open-findings.md).

## Integration

[Local ref snapshot](local-refs.txt) records branch tips for recovery. See [merge decisions](merge-decisions.md). In particular, the superseded duplicate RT registration and obsolete temporal tuple mapping remain recoverable in history, not active on main. The later source merge includes unfinished work from the interrupted constants task, cascade tests and the diagnostic sampler. The original plugin changes and outstanding research from dirty worktrees are preserved. Untracked build products and nested checkouts are outside the source tree in `D:/SkylineVice-closeout-20261211`.

`cargo check --workspace --tests --locked` passed with warnings on the combined tree. Kyty vendor verification passed for `d3e3251` plus 14 patches. The earlier integration audit at `ebc1503c` reported 3,478 retarget rows with no overlaps, unmapped windows or byte mismatches. That audit does not cover subsequent edits. The offline suite was not green: 99 of 201 passed on that integration, and the precedence check still reports six missing `EXISTING_ARM_RETURNS` entries. No title or GPU run was performed for this closeout.

## Local cleanup

All 262 recorded local tips were verified as ancestors before removal. `git worktree list` and `git branch` now show only the primary checkout and `main`. Remote branches were not deleted. The repository link checker still flags 219 historical path tokens and code examples; none of those diagnostics targets a file changed in the closeout documentation commit.

## Canonical retail metadata

[Pseudo-C results](pseudoc-done.json): all 1,953 selected files matched the staged output byte-for-byte. There are 1,933 fresh bodies. Fourteen functions exceeded the exporter size limit and six, including `0131FD30`, returned no Hex-Rays body. Those 20 have refreshed headers only. See the local `pseudoc-staged/*/output/failed-0.tsv` lists. No previous full body was replaced by a header.

The [manifest](manifest.json) records 47 changed name/queue paths (46 distinct blobs) relative to `c9d8c90f`; 431 prior requests were already represented. The new batch covers 227 addresses. See [applied annotations](apply-applied.tsv), [fresh reopen checks](verify.tsv), [export verification](export-check.json), [backup and pins](pins.json), [eight query copies](pool-done.json) and [pseudo-C refresh scope](apply-pseudoc.json). The verified retail database SHA-256 is `ffa983d61896119f15277c137a1dd86184f025eea7ae87576f71ec3305e666f4`. The export includes 155 new names and 227 verified comments. No type changes were requested.

The scripts in `tools/ida/batches/close_20261211` are pinned to the prior database, not reusable publishers against the new pin. `close.py` phases are trial (manifest, backup, rehearsal, reopen), apply (single writer and fresh reopen), export, pool and pseudo. The local run directory is `target/ida-close-20261211`. Original ELF, IDA databases, backup and decompilations stay local.
