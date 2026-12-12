# IDA knowledge in git

The canonical database (`_decomp/ps5-retail/retail.i64`, not in git) is a build product. Everything
analysts and agents add lives as text in `_decomp-text/ps5-retail/` (names, comments, types) and is
versioned, diffed and merged by git.

- Contribute: write a table `va<TAB>name<TAB>kind<TAB>comment` (agents: `<chunk>-names.tsv`).
- Integrate with one designated canonical writer: pin database/ELF hashes, check active writers and sidecars, make a hash-verified backup, verify ELF PT_LOAD/original bytes, rehearse on a copy, save canonical and freshly reopen to compare exact names and both comment slots. Preserve meaningful names/comments and use source-qualified role aliases. The post-reopen hash is the next pin.
- Export from a private copy. `export_db.py` alone skips undefined-item comments: a scoped wrapper must include prior and current undefined annotation heads. Compare changed rows with the saved database and verify old annotation keys/comment prefixes, prototypes and types are preserved.
- Regenerate changed functions and their name-dependent callers/data users/caller headers. `dump_pseudoc.py` skips existing files: use explicit selected lists and private staging; preserve originals and record Hex-Rays fallbacks. A resumable full dump does not refresh stale files.
- Refresh the eight query replicas under their `qpool` slot locks, with hash readback. A lock-free slot with sidecars is not permission to discard them: prove no IDA process holds it and preserve recoverable orphan sidecars first.
- `apply_db.py` imports **names/comments only, not a full database restore**. It does not import `types.h` or `prototypes.tsv`. Existing user names are kept unless kind ends in `!`, but supplied comments can overwrite the existing slot even when a name is kept, without exact round-trip validation. Use only on a private copy with a reviewed report, not as the canonical synchronization workflow. Types/prototypes need a separate supported import and verification.
- Published [2026-12-11 batch tooling](../batches/reconcile_20261211/README.md) records the current scoped workflow. Canonical publishers are pin-specific; never rerun against an already-published database.
- After verified export, affected pseudo-C regeneration and replica refresh, run `py -3.12 -B tools/zword/retail.py sync` once from the repository root. Check the revision and readback. Use [Zword](../../../docs/howto/zword.md) for first-pass queries and regenerate affected Zword windows on demand.
- IDA-specific queries for many agents at once: `tools/ida/query/qpool.sh` (pool of private copies).

Never pass `-c` to idat on an existing database.
