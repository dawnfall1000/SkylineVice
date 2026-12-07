# r37-d1: re-judge the g3 (row 180, root 064E8D00) open gate rows

GPU-free. Scripts use `D:/SkylineVice/target/wk-r37-d1` as their work dir and the stock PE
`target/ps5-boot-current/retail.exe`. Order:

1. `stage_dump.py` — run the restructure/r21 installer set in memory (census_join.Stage), save stage + patch windows.
2. `analyze.py` — per open g3 row: site / sink / path-ancestor stage status (`rows.json`).
3. `treepaths.py`, `calltargets.py`, `anc2.py`, `pathfn.py` — full row-180 paths from `census/menu-path-tree.tsv`,
   stock call targets, ancestor thunk exits, containing-function hooks.
4. `final.py` (rules in `decide2.py` + hand-judged rows) — writes `target/census/r37-gates-d1.tsv`.

Helpers: `svdis.py` (disassemble stock/stage), `calls.py` (callees of a function with stage status),
`rest2.py` (site/target/containing fn), `xref.py` (direct rel32 callers), `anccheck.py`.
