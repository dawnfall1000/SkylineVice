# IDA database hygiene (merge-check, then delete)

Worker private copies, `retail-before-*` pre-batch backups and preflight copies accumulate at ~1.5 GB each under `target/`, `_decomp/` and the Hermes scratch dir. The user is disk-constrained and wants them cleaned out promptly: when asked, diff immediately and delete what is provably merged without asking again; report the rest. Only the PS5 retail canonical matters; databases of dropped builds (Scarlett) are deleted outright when the user says so, without diffing.

## Procedure

1. Inventory: `find <roots> \( -iname '*.i64' -o -iname '*.idb' \)` over `D:/SkylineVice`, the Hermes cache/scratch dir and `%LOCALAPPDATA%/Temp`. Group by name pattern (worker-private, receipts, retail-before backups, preflight, read-only copies in use) only to prioritize; names do not prove merge state.
2. Dump the canonical once from a fresh scratch COPY (never the canonical file): `idat -A -L<log> -S"D:/SkylineVice/tools/ida/dump_user_annotations.py <out.tsv>" <copy>`. The script writes `kind<TAB>ea<TAB>value` for user names, regular/repeatable comments, function comments and prototypes, and discards the DB via `DBFL_KILL`. ~30 s per 1.5 GB DB.
3. Dump every candidate in place with the same script, 4-way parallel (`xargs -P 4`); skip already-dumped keys so the job can be restarted. Exclude copies a running worker still uses. For a DB that must survive the check (kept for review or a later merge), dump a copy in its own empty scratch directory instead: opening the original unpacks working files beside it, and any interruption leaves them there.
4. Diff each dump against the canonical dump. Count as merged: same name at the EA, or the worker name appearing in any canonical annotation text at that EA (alias kept in a comment); a comment whose full text, or every one of its `\n`-separated lines, is contained in the canonical annotations at that EA. Classify the rest as `missing` (canonical has nothing of that kind at the EA: genuinely unmerged) or `conflict` (canonical has a different annotation there: usually superseded wording, review before deleting).
5. Delete only `merged` files, logging size and path to a TSV. Report `missing`/`conflict` files with their example EAs; fold real unmerged rows into the next single-writer canonical batch, then delete.

## Pitfalls

- Run the dump job and the diff/delete loop as background processes (`py -3.12 sweep.py`, polling until no `xargs`/`idat` remain), not inside `execute_code`: the 5-minute cell limit kills long loops and loses state. Start deleting merged files while dumps continue; space comes back incrementally.
- Kill the whole tree before deleting files under a dump job: killing the parent shell leaves `xargs` spawning new `idat` processes. Use `taskkill /F /IM idat.exe` (single slash; MSYS path conversion is disabled) and check `Win32_Process` for orphaned `xargs`.
- A killed `idat` leaves `.id0/.id1/.nam/.til`/`.$$$` beside the `.i64` and holds them busy until the process exits; delete them after the kill, and re-dump that DB from a copy in a clean directory (stale working files beside the original make IDA misread it).
- If a DB still fails to open from a clean copy ("not a virtual array file"), its annotations are unrecoverable; check that a sibling final DB from the same worker was merged, then delete it and log it as unreadable.
- Record the canonical sha256 before copying and recheck after; never open the canonical for the dump.
