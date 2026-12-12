# IDA query helpers (read-only)

Small idat scripts for questions about the retail ELF: decompile, disassemble, xrefs, name lookup, function bounds, callers. They run headless on a **private copy** of the canonical database and never touch it. Writing findings back to the canonical database is a separate, single-writer step (see "Canonical IDA database" in [AGENTS.md](../../../AGENTS.md) and `tools/ida/batches/`).

## When to use the pool

Start with [Zword](../../../docs/howto/zword.md) for a named function, a small pseudo-C page or the bytes at a site. For an independent Hex-Rays view, IDA xrefs, types or unresolved boundaries, use the existing pool from Git Bash. Check that the pool under `target/rdecomp/db` is populated and current first. The helper waits for a slot. Give each query its own absolute output path.

```bash
bash tools/ida/query/qpool.sh "$(pwd -W)/target/query-result.txt" d:0x0135DB40 x:0x0E3BECD0 a:0x0135DB40:12
cat "$PWD/target/query-result.txt"
```

- The pool launcher selects the installed IDA Pro executable. Hex-Rays is required for `d:`. Never use `-c` on an existing database.
- The script path in `-S"..."` is split on spaces: keep script and argument paths free of spaces, or use a short scratch dir.
- Every script sets `DBFL_KILL` before `qexit`, so the copy is discarded and not repacked; leave the replicas in place. The slot lock keeps two idat processes from sharing a copy.
- The output path is always the first argument; the script writes only there.
- Addresses are ELF virtual addresses, as in the canonical database. `q.py` asserts that the input's sha256 starts with `8864ed04` (override with `SV_IDA_SHA256_PREFIX`).

## Scripts

| Script | Arguments after `<out>` | Output |
|---|---|---|
| `q.py` | items `d:<ea>` decompile the containing function (disassembly if Hex-Rays fails), `a:<ea>:<n>` disassemble n instructions, `x:<ea>` xrefs to ea with containing function, `v:<ea>:<n>` n qword slots with target names | one `=====` section per item |
| `nm.py` | names | `NAME ADDR`, `FFFFFFFFFFFFFFFF` if the name does not exist |
| `fn_bounds.py` | hex eas | `ea start..end name` or `nofunc` |
| `callers.py` | hex function eas | direct code callers (first 14) per function |
| `joaat.py` | strings (plain Python, no IDA) | RAGE one-at-a-time hash of each string |
| `scan.py`, `threads.py` | plain Python against a running Kyty process: `scan.py <pid> <hex qword>...` finds qword values in the guest heap window; `scan.py <pid> dump <hex addr> <n>`; `threads.py <pid> [prefix]` lists guest ELF addresses on each thread's stack (suspends threads briefly) | text |

`examples/` holds the one-off investigation helpers of round r77 (`ampr_census.py`, `st.py`, `vt.py` for idat; `kids.py`, `nodes.py`, `planes.py`, `movies.py`, `sinfo.py` for a live process through `scan.py`). Their addresses and structure layouts are hard-coded: use them as templates, not as tools.

## Rules

- Questions that decide a design (what a function does, who calls it, what a table holds) are cross-checked against the ELF and recorded as evidence in the handoff or doc, with the address and the database build.
- A name, comment or type found this way is queued and applied to the canonical database in a batch by the single writer, then verified by a fresh reopen. A private copy never counts as the finding.
