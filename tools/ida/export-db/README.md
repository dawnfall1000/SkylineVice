# IDA knowledge in git

The canonical database (`_decomp/ps5-retail/retail.i64`, not in git) is a build product. Everything
analysts and agents add lives as text in `_decomp-text/ps5-retail/` (names, comments, types) and is
versioned, diffed and merged by git.

- Contribute: write a table `va<TAB>name<TAB>kind<TAB>comment` (agents: `<chunk>-names.tsv`).
- Integrate (one writer): `apply_db.py <table> save` on the canonical database, then `export_db.py`
  on a private copy and commit `_decomp-text/`. Conflicting names are kept and listed in
  `apply-report.txt`.
- Rebuild a database from scratch: load the ELF in IDA, let auto-analysis finish, `apply_db.py _decomp-text/ps5-retail save`.
- Read-only queries for many agents at once: `tools/ida/query/qpool.sh` (pool of private copies).

Never pass `-c` to idat on an existing database.
