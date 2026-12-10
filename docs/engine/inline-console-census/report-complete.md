# Inlined console-code census 2: report

Tags: **[R]** read from code (ELF decoded by `scan.py`/`ext2.py`, pseudo-C, docs, `wk-ctxmap` tables), **[I]** inferred. READ-ONLY: nothing in the repo was touched; all outputs are in `target/wk-inlinecensus2/`. No builds, tests or boots. Re-run: `py -3.12 -I scan.py` (about 12 s; `scan.py` runs the census-1 scan and then imports `ext2.py` from the same directory; log in `scan.log`). Governing design: `docs/design/renderer-context.md` (inlined copies disappear with the renderer functions that contain them; the census is the completeness check).

## Self-check [R, scan.py output]

```
SELF-CHECK  total import sites 2445 = in matched copy 1031 + in out-of-line reference body 47 + residual 1367  (OK)      (census 1, kept)
census2: import sites 2445 ; in listed functions 2445 ; unplaced 0
```
Every import site lies in one of **483 listed functions** (`functions.md`, `functions.tsv`) and has one family/kind/domain (`sites.tsv`). **Unplaced sites: 0.** "Placed" means: in a function that the tool can classify from code evidence; it does not mean the function is proven reachable or proven replaced (that is the job of the native renderer entry list, see Open items).

| class of containing function | functions | import sites | meaning |
|---|---|---|---|
| R-ctx | 418 | 1,610 | renderer code that uses the context (F-copies or ctx access in `wk-ctxmap/ctxscan.jsonl`) |
| R-cb | 45 | 656 | renderer encoders on a supplied command buffer (PSR RT builders 23 functions, toolkit helpers, `AcbIf_/DcbIf_` wrappers, local-DCB closers) |
| R-init | 8 | 149 | resource/device creation, packet-size caches |
| PRES | 6 | 24 | VideoOut/display only |
| CORE-direct | 6 | 6 | game-core-side (`LoadEffectStageFamily0..5*Program`) calling `sceAgcCreateShader` directly [I]; placed and flagged |
| unclassified | 0 | 0 | |

(An additional 266 listed functions carry only an F5 bracket and no import site; they are in the 483.)

## Coverage by family (sites.tsv)

| family | sites | functions | | family | sites | functions |
|---|---|---|---|---|---|---|
| F1 DCB rollover | 631 | 35 | | F10 toolkit use | 20 | 3 |
| F1b ACB rollover | 60 | 9 | | F11 draw/dispatch | 92 | 33 |
| F2 flush+dispatch | 19 | 9 | | F12 size getters | 23 | 9 |
| F3 packet tails | 321 | 40 | | F13 VideoOut | 35 | 8 |
| F6 local-DCB close | 50 | 8 | | F14 submission/segment | 20 | 7 |
| F7 sync/label | 440 | 97 | | F15 resource creation | 142 | 11 |
| F8 register writes | 421 | 55 | | F16 device init | 6 | 1 |
| F9-PDO | 117 | 1 | | F17 other | 1 | 1 |
| REF (out-of-line reference bodies) | 47 | 5 | | **total** | **2,445** | |

Domain split of the residual families (F6..F17, 1,367 sites): `engine` 539, `rt-builder` 679 (F7 258, F8 352, F11 69), `toolkit-program` 149 (F15 127, F10 20, F7 2) [R: `sites.tsv`].

Import kind of all 2,445 sites: encoder register write 706, sync/label 471, encoder segment/condexec 642, draw/dispatch 232, size getter 147, resource creation 148, videoout 35, submission 14, device init 6, other 44 (`GetDataPacketPayloadAddress`, `DebugRaiseException`).

## Open items from census 1: status

1. **F3 packet tails** [R/I]: delimited as anchors by family identification only (no entry/exit, redirect no longer needed). Sub-families by what they encode: user-data payload 42, user-data range (computed count) 45, user-data const-count 1..4 (32+23+1+5), SH pair list 1, indirect draw 19, indirect dispatch 12, draw-auto 7, indexed 3, UC register 1, other 9. Register ranges: `esi` is a register in 248/324 range writes, a memory load in 53, the constants `0x82`/`0x102` (11 each) and `0x242` (1) in the rest; the SH user-data base itself is not decodable from the imm alone [R]. Viewport/targets/blend/depth are not F3: they are CX-register writes (F8 and `ProcessDeferredRendererOperations` ops 3/5/6). See `families.md`.
2. **F1 rollover live-ins/exits**: dropped per the design change (it served per-copy redirection). Census-1 columns are kept unchanged in `copies.tsv`. The CPU state stock reads after M is documented in census 1 `families.md` §F1; it matters only for game-core code that reads renderer state (design §4), which the context map decides per reader.
3. **F2 flush-only / `002E2040` / `002546E0`**: closed, see `families.md`: 13 flush entries, of which `002E2040` and `00301320` are normal (the census-1 search window was too short / tail sits below the entry); the genuinely tail-less ones are two **drain-only** entries (`0009B250` `000A6ACE`, `001236D0` `001255F7`, family F2d); `002546E0` is an F1 *final close* variant without CondExec (F1c) [R/I].
4. **Residual 1,367 sites**: all assigned (families F6..F17 above plus F9-PDO), each with import kind and domain; `ProcessDeferredRendererOperations` typed-op table decoded (ops 0..6 with handlers, imports, and the 15 common range-record sites; `families.md`). RT builders (23 `Psr*` functions, 679 sites in F7/F8/F11): functions listed in `functions.md`. Their engine producers: **no direct caller outside the `Psr` group was found for any of them** except three interface shims (`0286E8C0 RecordPsrComputeContextBuildBatch`, `02B90360 FinalizePsrComputeContextHeaders`, `024635D0 RecordPsrAcbCompactRows`/`024635B0 ...CompactCopy`); the PSR top levels are reached through function-pointer tables/indirect calls, so the engine RT scene producer is **not** resolved by direct edges [R; indirect closure not computed, open].
5. **F5 bookkeeping**: 6 bare calls listed (`0022B662, 00B6D6AF, 00B78DB4, 00B7955C, 08525970, 062B1084`; five with class `0x9C` in per-command loops, one `0x83` in `RecordMosaicPass`); variants for the 3,106 bracketed sites: 3,038 have the store within 4 instructions of the call, ctx register live in 2,225 / reloaded from a heap cell 811 / from a stack slot 69. One installer rule is no longer needed: the functions are renderer functions.

## Boundary candidates (callers outside the listed set) [R edges, I classes]

Callers come from `target/wk-ctxmap/edges.tsv` (direct call/jmp edges, produced by the context-map worker; its function table is `wk-inlinecensus/funcs.tsv`, so a few counts differ from earlier ELF scans, e.g. `000AF2A0` 42 direct callers here vs 179 in `ps5-command-span-admission.md`) plus 8-byte function pointers in non-executable segments.
- 202 of 483 functions have a caller outside the set or a data pointer: 161 have a caller that is itself a ctx user (renderer code without a console import: the set of renderer functions is larger than the 483), 86 have a caller with no ctx access found (game-core candidates / ctx-less utilities), 46 have function-pointer references. 63 have no direct caller edge and no data ref (indirect only).
- Strongest game-core-side candidates (callers with no ctx access): `BindRetailScaleformTexturePlanes 01A22D20` (9), `sub_5309730` (9), `EmitRetailComputeDispatchStateFlush_AF2A0` (8), `DrawRetailUiPreparedPrimitiveBatches 01A1FFA0` (7 + 2 data), `BeginRetailVisibilityPhaseTwo 011FE0F0` (5), `sub_2D7A50` (4), `sub_2080EC0` (4), `BeginRetailVisibilityPhaseOne 06339580` (4), `sub_64FD830` (4) (`functions.tsv`, `boundary_entry` and `outside_callers_sample`). Whether those callers are game core is the context map's classification [I].

## Limits

- The renderer/game-core split is by evidence of context and console use, not by call-graph position; callers outside the set are candidates only. 6 functions are flagged `CORE-direct`; no function that touches the context is called game core.
- Indirect calls (vtables) are not closed: 63 functions have no direct caller and PSR top levels have no direct producer.
- `edges.tsv`/`ctxscan.jsonl` were produced by another worker while this census ran; scan.py tolerates their absence (class falls back to copy evidence, callers empty) but the numbers above assume them.
- `ProcessDeferredRendererOperations` op handler site ranges are address ranges validated against the CFG walk from the table targets and against `ps5-command-span-admission.md`; op0/op1/op4 have no (or few) direct imports in their own code, their console work is in callees (`001945B0`, `031DD2E0`, toolkit kernels) [R]; the `SetNop @457A2 -> op6` assignment is [I].
- Census-1 hard cases about F1/F2/F4 (fragmentation, nesting, null ctx) are moot for redirection but still describe why no copy can be run on this build.

## Files

`scan.py` + `ext2.py` (scanner; `scan.py` unchanged census-1 logic plus a return value and the ext2 call), `copies.tsv` (3,504 copy rows + 1,414 single-site rows `S-xxxx` (1,367 F6..F17 + 47 REF); columns `subfamily`, `fn_class`, `owner` added), `sites.tsv` (one row per import site), `functions.tsv` / `functions.md`, `f2_entries.tsv`, `families.md`, `report.md`, census-1 outputs refreshed (`residual*.tsv`, `totals.tsv`), `scan.log`, `scratch/` (probes, `x4.py` = typed-op CFG walk), `funcs.tsv` (function ranges copied from census 1).
