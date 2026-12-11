# Entry-scope census and fail-closed stage audit

Implements review-batch1 Critical 1 (census only) and Low 1. Base: `integ/r267` at
`f9ee39fc`. No renderer runtime or staged instruction bytes changed.

## Entry coverage contract

`entry-cuts.tsv` records a reviewed ELF entry VA, scope (`whole`, `partial`,
`observer`), exact stock prefix, reason and source evidence. Only a `whole` entry
with that exact baseline prefix and an installed changed E9 prefix can exclude
its stock body, whether used as caller or callee evidence. Unknown entries do not
exclude bodies. An observer or partial entry never grants blanket coverage;
independent interior arms, whole callee cuts and `covered.tsv` rules still count.
An entry observer cannot count as a site arm when a row's call site equals the
entry. This is context-isolation evidence, not successful GPU execution.

The initial manifest intentionally contains only the two diagnosed non-whole
callbacks and four verified unconditional W1 target/state entries. It does not
promote all previously inferred entry cuts to reviewed whole-body rules. Extend
it only after proving the installed thunk cannot replay/rejoin the stock body
on any admitted arm; use `covered.tsv` for partial interior closure instead.
Consequently the corrected full batch-1 census has **2,384** uncovered edges over
**347** callees, compared with the earlier **783** over **245**. The increase
includes unreviewed-entry evidence debt, not a claim that every edge is a new
runtime gap. No new runtime owners were diagnosed in this task.

## Stage audit contract

Every overlapping ordered pair and ELF-unmapped window fails by default.
`VERIFIED_CHAINS` keys the complete ordered pair of trace rows (site, original
bytes, target, opcode, owner); `VERIFIED_UNMAPPED` keys the complete trace row.
Both are empty. Any future exception needs a nonempty cited reason and regression;
an address-only exemption is not supported. Allowed chains must replay the
previous patch's exact bytes, and all final windows, including overlaps, are
checked against the composed patch bytes. An allowed overlap never suppresses a
final-PE check. Missing PE backing also fails.

`CHECKED_PROLOGUE_DEPENDENCIES` in `attach_ps5_arena.py` encodes stock-byte
reader -> subsequent writer dependencies for PH-G5/typed-grid and SF-publish/UI
context. The audit verifies the actual install call sequence. W1 is before UI
context; its shared entry cuts do not overlap the later composite call-window
checks, whose per-site arms retain precedence. Its previous order comment was
incorrect and is corrected without reordering installers.

## GPU-free verification

Run from this worktree with `unset PYTHONPATH PYTHONHOME`:

```sh
py -3.12 -B -P tools/census/test_boundary_coverage.py
py -3.12 -B -P tools/boot/test_stage_audit.py
py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe target/bc-armed.exe --arm-c11-aliases --arm-p2-c11-cont
py -3.12 -B -P tools/boot/stage_audit.py target/bc-armed.exe t_9175b688 armed
py -3.12 -B -P tools/census/test_boundary_staged_probe.py D:/SkylineVice/target/ps5-boot-current/retail.exe target/bc-armed.exe
py -3.12 -B -P tools/census/boundary_coverage.py D:/SkylineVice/target/ps5-boot-current/retail.exe target/bc-armed.exe
```

Attach uses exclusive output creation; choose a fresh output name for a rerun.
For the existing audit's `default` diagnostic mode, omit the two arming flags and
pass `--no-arm-input` to attach. This differs from attach CLI's input-enabled
default; the audit correctly rejected that nonmatching initial reconstruction.

Observed results:

- Census unit suite: **11 passed**. Stage-audit suite: **6 passed**, including
  main's exit code 1 for overlap/unmapped, verified chains, byte corruption and
  missing/reversed install dependencies.
- Armed: exact reconstruction, **2,934** retarget windows, zero overlaps, unmapped
  ELF windows, stock-byte mismatches or final-PE mismatches.
  SHA-256 `1d53d95cdead6cd7231ed355c7290dad950e0457636b4fe153794608bc8965f8`.
- Default diagnostic (input disabled): exact reconstruction, **2,892** windows,
  the same four zero counts.
  SHA-256 `8c7fe73f173ec9934ed6b2e3a495160e6c2bda9e182ceab419097a314c004ce2`.
- Real staged probe regression passed in both modes: **24** outgoing edges retained,
  **16 UNCOVERED**, **8 independently callee-entry-cut**. Virtually undoing only
  the caller's entry probe leaves every edge's classification unchanged. The
  original `05309B74` context-access bytes remain unchanged in this batch-1 fixture.
- Baseline SHA-256
  `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`.
- No title boot, GPU fixture, cargo build or cargo test.

The callback runtime fix belongs to the separate W3 owner task. The staged probe
regression deliberately targets batch 1 before that owner changes the callback;
keep this frozen fixture/reconstruct the base rather than requiring the same
observer after a subsequent complete owner is installed.
