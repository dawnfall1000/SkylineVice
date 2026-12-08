# r108 canonical PS5 retail IDA batch: receipt

- Database: `D:/SkylineVice/_decomp/ps5-retail/retail.i64`. Input ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`, asserted by every script.
- Pre-batch canonical SHA-256: `acae482743c2c5a470ca547e8820e4b371dba46844ec5aa0172658b3a7dbb466` (`pre.sha256`, the same as the r66 final).
- Backup: `_decomp/ps5-retail/retail.i64.bak-20261208-pre-r108`, compared byte-for-byte with the canonical before opening it (`backup.log`).
- Post-apply SHA-256: `f17bb50b4a1543b8ab120fd15b0eecf313f56e9dc470b35d408c15c6ca74640a`, identical to the saved private rehearsal.
- Final SHA-256 after the fresh-reopen verify (a normal IDA exit repacks the file): `d39d863340b4a2f26a5e85da89888fdbeea722faaaf6ccbfdd81c8ef5b31fd5f` (`final.sha256`).

## Steps

1. `dump_names.py` read every name and repeatable comment from a private copy of the backup (`db-names-pre.tsv`, DBFL_KILL).
2. `build_manifest.py` built `manifest.json` (935 VAs, 1016 requests) from the inputs listed below. Every expected-bytes pin and every code anchor was checked against the ELF through PT_LOAD translation; 612 file-backed VAs match and 323 are zero-fill. `manifest-rejected.tsv` is empty.
3. Rehearsal: `batch.py trial` saved the private copy `retail-ro.i64` and `batch.py verify-trial` checked 935/935 in a fresh `idat -A` (`rehearse-apply.log`, `rehearse-verify.log`, `verified-trial.tsv`).
4. Canonical: `batch.py apply` asserted that the canonical pre-state and result equal the rehearsal's, then saved with a normal exit (`canonical-apply.log`, `applied.tsv`, `applied.json`).
5. A fresh `idat -A` checked every name and every exact repeatable/regular comment on the canonical: 935/935 (`canonical-verify.log`, `verified.tsv`). A byte-identical copy of the final file was checked again: 935/935 (`verify-final.log`, `verified-final.tsv`; the two TSVs are identical).
6. Names file check against a post-batch dump (`db-names-post.tsv`): 6448/6448 addresses in `IDA-Names-PS5-Retail.md` carry the name (6397) or hold it as an alias in their head comment (51).

## Result counts (`applied.tsv`)

- 573 renamed from placeholder names.
- 200 meaningful names preserved, with the requested name added as a repeatable alias.
- 47 interior VAs given an alias on the item head.
- 33 already carried the requested name.
- 60 comment-only.
- 923 VAs received new text; 12 already had everything.
- 22 heads already sat at IDA's roughly 1024-character limit for instruction/data repeatable comments. Their r108 text is in the regular comment of the same head instead: `0113D213 019886AF 01A1E599 02DE7C8A 0854399C 0A398C50 0A3E5500 0A3E59A8 0A3E60E0 0A3E64A0 0B3EF9D0 0BED1BF8 0D0B5520 0DCCA198 0E3BEE18 0E3BF120 0E3BF128 0E3BF130 0E7911C0 0E7BB964 0E7BBA88 0E7BBBB4`.
- One line was shortened to fit: `0A3E56C0`.

## Inputs (copied to `target/ida-queue-applied/r108/`)

- Queue files: wk-r94-content `ida-queue-r94-rawimage.json`, `ida-queue-r94b-content.json` and `ida-queue-r94-content.json`; `ida-queue-r77-binkui.json`; the wk-r77 shaderinst, agccells, dwd and frameseq `ida-queue.tsv` files; `ida-queue-r77-sampler.json`; `ida-queue-r58-tiled.json`; `ida-queue-r57-n2.json`; `ida-queue-r57-terrain.json`; `r57-a4-ida-queue.json`; `ida-queue-r21-p15.json`, `ida-queue-r21-p11.json` and `ida-queue-r21-p7.json`.
- `ida-queue-r108-handoffs.json`: the r78-sfhal handoff queues (rounds 1, 3, 4, 7/8, 9, 10, 16–19, 24, 25), the orchestrator findings of 2026-12-08, and the r94b, r99 and r107 docs.
- The r77-loadscreen and r77-movieframe handoff queue tables, transcribed in `build_manifest.py`.
- Symbol-table role names from `tools/title-startup/installers/retail-1.0-symbols.tsv` (706 rows). Generated anchor and witness names were skipped; there were 9013.

## Not applied

- r78-sfhal round 4 asked for `ScaleformHalFramePendingVtable` at `0A3E5720` and `ScaleformHalFramePendingBeginFrame` at `0050A620`. Round 17 and the orchestrator findings put the tracker vtable at `0A3E56C0` and its vt+18 at `0050A610`, which contradicts round 4, so these were left out. The census row for `01A1E87C` repeats the round-4 values.
- `01A239B0` and `01A24287` are code sites that read the tables `g_uiMaterialEffectIndex` (`09EBBF90`) and `g_uiMaterialTechniqueKeys` (`09EB9368`). Both table names already existed, so IDA kept them on the tables. These two sites carry the name only inside an r108 "Role/alias" comment line, and they are not listed in the names file.
