# Overhaul plan (2026-12-08)

Decisions taken from four read-only audits (reports in `target/wk-audit-{dead,installers,rust,hygiene}/report.md`;
the numbers below are theirs) and from the cut census (`tools/census/cut_census.py`).
The renderer cut rework ([renderer-cut-rework.md](renderer-cut-rework.md)) is the main lever: it deletes
about 3,400 of the 4,300 patched sites and an estimated 40-55k lines of host Rust, so nothing that it
deletes gets cleaned up first.

## Order

| # | Work | State | Why this position |
| --- | --- | --- | --- |
| 1 | One branch (`main`), stale branches and worktrees removed, boot loop tracked in `tools/boot` | done | |
| 2 | Rework phase 1: primitive owners admit by arguments | done (`f955091d`) | |
| 3 | Dead material removed (never-compiled files, unreferenced installers and tests, witness-era boot tools) | running (`cleanup/dead`) | independent of the rework |
| 4 | Documents and entry points match reality (AGENTS.md, README, PROGRESS, docs layout, IDA query tools tracked) | running (`cleanup/docs`) | independent |
| 5 | Rework phase 2: per-module arms and fences deleted, family by family (first: default textures) | running | follows the loading path |
| 6 | One installer assembler: a single `Thunk` with named save profiles and a `Patcher` that records every patch | after 3 and the first phase-2 families | touches every installer; byte-identical output is the acceptance test |
| 7 | Shared Rust layer: one format table, one memory-type selection, one guest-memory reader, one `Registry<V>` keyed by engine object, one export guard | sv-prim / sv-vkcore / sv-core now; host modules only when phase 2 reaches them | host modules that phase 2 deletes are not touched |
| 8 | Hook tables: one declarative table per primitive owner next to the Rust owner; installer and checks generated from it; `stock_bytes` in the symbols TSV is the only copy of expected bytes | after 6 | needs the single assembler |
| 9 | `sched/` regrouped by engine feature (about 13 groups) instead of row number; `#[path]` includes removed; files over 2,500 lines split | after phase 2 | most row modules shrink or disappear first |
| 10 | Line endings normalised (`.gitattributes`), one test runner that the stage gate calls | last of the mechanical steps | touches every file; done when no worker branch is open |

## Decisions

- Kept on purpose: `sv-rt` and its installers (ray tracing is a goal, dormant today), `external/AnyPS5`
  (still needed to regenerate the stock converted PE), the standalone tool crates.
- The attach step stays in Python until the hook tables exist; only the table-driven part and the
  resolver then move into a Rust tool next to `sv-elfmap`.
- Thunk save prologues that write into the guest red zone (about 17 sites use a bare `pushfq; push r11`)
  are fixed in step 6 as separate commits, because they change bytes.
- `with_startup_device` holds the renderer-pool mutex for the whole closure (298 uses). It is replaced
  by a device context handle in step 7; fence waits must not happen under that lock.
- Thread-local Vulkan owners (a known cause of hangs at process exit) are audited in step 7.

## Measures

- Patched sites, callsite arms per primitive, patched loads of engine globals (census).
- Host crate lines; `allow(dead_code)` count (324 today); exported functions (892 today).
- Stage gate green and a boot that reaches at least the previous stop after every merge.
