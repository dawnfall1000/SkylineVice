# IDA query helpers (read-only)

Small idat scripts for questions about the retail ELF: decompile, disassemble, xrefs, name lookup, function bounds, callers. They run headless on a **private copy** of the canonical database and never touch it. Writing findings back to the canonical database is a separate, single-writer step (see "Canonical IDA database" in [AGENTS.md](../../../AGENTS.md) and `tools/ida/batches/`).

## Workflow

```bash
# 1. private read-only copy (the canonical _decomp/ps5-retail/retail.i64 stays untouched; no IDA instance may have it open)
mkdir -p "$SCRATCH/ida" && cp _decomp/ps5-retail/retail.i64 "$SCRATCH/ida/retail-ro.i64"

# 2. query: idat -A (autonomous), -L<log>, -S"<script> <args>" <database>. Never pass -c (it would recreate the database).
"$IDAT" -A -L"$SCRATCH/ida/q.log" -S"tools/ida/query/q.py $SCRATCH/ida/out.txt d:0x0135DB40 x:0x0E3BECD0 a:0x0135DB40:12" "$SCRATCH/ida/retail-ro.i64"

# 3. read the result file
cat "$SCRATCH/ida/out.txt"
```

- `IDAT` is the path to `idat.exe` (IDA Pro with Hex-Rays for `d:`). Nothing in the repo hard-codes it. Use native paths for `-S` arguments when the shell is not MSYS.
- The script path in `-S"..."` is split on spaces: keep script and argument paths free of spaces, or use a short scratch dir.
- Every script sets `DBFL_KILL` before `qexit`, so the copy is discarded and not repacked; delete it anyway when done. Running two idat processes on the same copy corrupts it: use one copy per process.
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

- Questions that decide a design (what a function does, who calls it, what a table holds) are answered with these and recorded as evidence in the handoff or doc, with the address and the database build.
- A name, comment or type found this way is queued and applied to the canonical database in a batch by the single writer, then verified by a fresh reopen. A private copy never counts as the finding.
