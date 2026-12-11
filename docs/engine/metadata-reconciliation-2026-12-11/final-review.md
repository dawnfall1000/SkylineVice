# Final independent review: reconcile_20261211 (t_772cce38)

Read-only review, 2026-12-11. No database, pool copy or IDA process was opened. No code was modified. Checks used file hashes, the committed/untracked receipts, `git diff` against `47c2cad8`, `git for-each-ref`, and full-corpus `rg` scans of `target/pseudoc`.

## Verdict

**The canonical IDA outcome has no blocking discrepancy.** The names, comments, export delta, pool hashes and pseudo-C receipts agree with each other and with the files on disk. **The report has to be corrected before it is committed:** it cites a `checks.json` that does not exist, describes untracked files as "committed", and omits several material facts (sections B and C). None of these needs a database rewrite.

## A. Independently confirmed (no action)

| Claim | Independent result |
|---|---|
| Canonical pin | `sha256(retail.i64)` = `e19c447a…23feb7`. Backup `.bak-20261211-pre-reconcile_20261211` = `7428bfb4…e2cdcd` (r340 pin). |
| 8 pool copies | All `target/rdecomp/db/{0..7}/retail-ro.i64` = `e19c447a…`. No sidecars or locks present. |
| Export source copies | `export-private.i64` and `prototype-private.i64` both = `e19c447a…` (export_db sets DBFL_KILL, so the hash is meaningful). |
| 459 records | apply-applied = verify = apply-result = trial-before = manifest rows = 459. Status: 377 `renamed` and 82 `annotated`. Kind: 178 function and 199 item. Anchor: 365 ELF_BYTES_MATCH and 94 PT_LOAD zero-fill. verify.tsv is 459/459 PASS, and its names equal the apply receipt. |
| Meaningful names preserved | All 377 renames replaced an empty name or a placeholder that matches `PLACEHOLDER`. No renamed name is duplicated in names.tsv. No `_XXXX` suffix mismatches. |
| Comment preservation | For every record and each of the 4 slots, the before text is an exact prefix of the after text. No `-excerpt` effects (505 went to `repeat`, 1 to `regular`). |
| Matrix → IDA | Every `applied-name` row (463) equals its final IDA name. Every `applied-comment-or-alias` row (137) has its alias as a word and its comment verbatim in the final slots. ledger→matrix status mapping is 1:1 (1199 rows). source-summary also totals 1199. |
| Source snapshots | All 30 `sources/*.tsv` match both the recorded sha256 and the git blob id (`git hash-object`). |
| Supersession claims | 2fadb776→915097f8 and f0028e06→91f25a38 are true supersets. Exception for 4895b676→9a0d7d4b: see C4. |
| Rejections | No rejected or blocked role name (R440a ×4, `BeginRenderPhaseJob`, `000AF2A0` proxy label, Type30 proxy names, PO20) appears as a final name or alias. 01FED3A0 records the LUT correction, 044960C0 records `CD 41 C3`, and 0384B53D records "gates semantic setup, not this dispatch". |
| Export delta (`git diff` vs HEAD) | names.tsv: +378, −0. The 377 renames plus `06389180 j_DestroyAlternateProxyBody`; nothing else. comments.tsv: +457/−60. Every changed key is a batch head, and each of the 60 replaced rows is a prefix of its replacement. |
| Owner-held dirty files | All 20 hash-pinned paths in `dirty-before.json` are byte-identical now. `docs/README.md`, `renderer-decomp/README.md` and `export-db/README.md` are new task edits, and all 26 new doc links resolve in HEAD. The `apply_db.py` correction matches the code (it can overwrite comments and does not import types or prototypes). |
| Pseudo-C receipt | All 2024 files in `target/pseudoc` match their sha256 and size. The fallback column matches `// decompile failed:` exactly: 9 fallbacks, made up of 4 size skips, 3 "returned nothing" and 2 timeouts. The scope is 2021 plus the 3 supplements. |
| Stale-name residue | A full-corpus scan for every dummy form of the 377 renamed VAs found 8 files. All are historical prose inside preserved comment text (e.g. "Alias/role for existing sub_C90510"), not stale symbols. This matches `pseudo-old-token-readback.json`. Every `data ref <renamed VA>` header line shows the new name. `sub_6389180` occurs nowhere. |

## B. Must fix in the report before committing (false or unbacked claims)

1. **`checks.json` does not exist.** The final line of the README says "Final consistency-check and publication results are in `checks.json`". There is no such file in the docs dir, the task run dir or the batch dir. Either produce it or remove the sentence.
2. **"committed beside this report" / "already published" are not true yet.** `docs/engine/metadata-reconciliation-2026-12-11/`, `tools/ida/batches/reconcile_20261211/` and the `_decomp-text` delta are all untracked or uncommitted on `47c2cad8`. The wording has to stay conditional until the commit lands, and the commit must not stage the owner-held dirty files listed in `dirty-before.json`.
3. **Two previously valid pseudo-C bodies were removed from the live corpus, and the README does not say so.** The `pseudoc-original.zip` originals had full bodies for `0732E340` (1,028,555 B) and `07B1A140` (100,166 B). Each was stale only by one renamed reference (0C14FBE4 and 0370FC80 respectively). `target/pseudoc` now has header-only fallbacks for both, after the 600-second harness limit. That limit is a timeout in this harness, not a Hex-Rays failure, since both decompiled before. README §"Blocked and retained" groups them with functions that never had bodies. The other 7 fallbacks had failed before as well. Disclose this as a regression, and preferably re-dump both with a longer timeout or restore the old bodies with a stale-name marker.

## C. Non-blocking discrepancies (disclose or record)

4. **One superseded evidence row was dropped without a disclosure.** `06457910 ColorPickerRenderPhase_EvaluateCameraHook` exists only in superseded blob `4895b676`; the "corrected" `9a0d7d4b` removed it. Its evidence (camera-hook read of `0A91990C` at `06457944`, reset to 30.0f at `064579BF`) moved to `native-world-capture-seal/contracts.tsv`/README at `b016e998`, not to a queue. The name is already canonical, but that evidence is not in IDA. The claim that the old snapshot is "retained as provenance" holds, but the snapshot is not a superset, so the README must not imply it is.
5. **The `ctx_field_map` row is mislabelled.** The renderer-decomp queue row with VA `00000000` and kind `comment` (RendererContext offsets +0x10, +0x20, +0x40, +0x5540, …) has the status `already-present-r340` with the verification "r340 receipt + current export baseline". It is not in r340's `apply-result.json`, not in names.tsv or comments.tsv, and not in `types.h`. `build_manifest.py` checks `renderer-decomp/` before the address-validity check, so this row never reaches `blocked-non-address`. The README's 383/76 split therefore covers 458 real rows plus one layout note that was never synchronized.
6. **The qualifier filter is applied inconsistently.** `batch.py` checks `'queue only' in comment` per request. Every row in `native-firstframe-lightpost-contracts/names-queue.tsv` begins "Single-writer queue only; …", which is a writer instruction, not a role qualifier. Outcomes for that file:
   - 28 VAs were renamed because the same name also appears in `post-names.tsv` or `shadows-names.tsv` without the phrase. Examples: `0B3D2128`, `0BF6DF20`, `0DCC8350`, `TemporalModeInlineCopy{1..9}_Branch`. Their sources mark the role as `INFERENCE:`; the comments keep that marker.
   - `062F79A3 DeferredTiledMappedLightRecordCopy` and `062F7CA8 DeferredTiledDepthBinsCopySize1002` appear only in names-queue.tsv. They received alias comments only.

   Same source and same phrase, but different outcomes. The IDA state is conservative and correctly labelled in the matrix, but the README line "Candidate/queue-only identities remain qualified" overstates the rule. For future batches, make the qualifier a structured field rather than a substring.
7. **Conflict choice depends on path order.** When one VA has several distinct names, the first candidate in sorted (path, blob) order wins, so `crates/…` sorts before `docs/…`. In all 10 such VAs, the result happens to match later or unqualified evidence: `00E414F0`, `0626AB70`, `0626ABD4`, the Type30 trio via `preferred`, and the billboard quartet, where the later source says "queue only". The losing names were kept as aliases. This is correct now, but nothing enforces it.
8. **The derived thunk has an undisclosed non-name delta.** `func.flags` on `06389180` changed from `0x5480` to `0x54C0` (bit 0x40, `FUNC_HIDDEN`) between `derived-thunk-before.json` and `derived-thunk-after.json`. The README lists only identical bytes, target and old name. No whole-database comparison of function flags or boundaries outside the 459 rows was made, and `verify` mode saved the canonical database again, which is why `post_apply` ≠ `post_verify`. The claims "no function definitions/item boundaries created" hold by design and for the 459 snapshotted rows, not by a global measurement.
9. **The ref retention ledger is not exhaustive.** `branch-retention.tsv` (206 rows) covers heads and remotes. `refs-after.tsv` also lists 50 archive tags, and neither file covers the 31 `refs/backup/t_1b2c5f84*` refs, which already existed at 09:00, or `refs/stash` (2026-12-07). Since the snapshot, `t_0385bcc4` and `t_4aecf761` have appeared at `19090553`, `t_84fcd299` has moved to `b269096e` (10:43), and `t_d4a8fc0f` has moved to `58227274`. This agrees with the disclosed "no finite snapshot" limit, but a branch-deletion decision must not rely on the 206 rows alone.
10. **The refreshed pseudo-C header format diverges from the rest of the corpus.** `dump_selected.py` drops the 1500-character truncation and joins both comment slots. The 2024 refreshed files therefore use a different header format from the rest of `target/pseudoc`. This is harmless, but it is not "the stock dumper" as the docstring says.

## D. Batch code safety (batch.py and helpers)

- Renames happen only when `va == head` and the old name is empty or a placeholder. Function-kind requests also require `owner == va`. The code asserts there is no existing holder of the name, uses SN_CHECK, and asserts the name round-trips. It never creates functions, never splits items, and never overwrites a comment (`append` joins, and `set_comment` asserts an exact round-trip). The canonical apply is refused unless `before` and `result` equal the rehearsal and the pseudo-C scope matches. Verify compares full 4-slot snapshots. **No unsafe rename or lost-comment path was found**, and the data show none was taken.
- Residual risks are in the code only and were not exercised here:
  - The excerpt fallback in `append` truncates the new note, never the old one.
  - `pseudo_scope` ignores repeatable-comment-only changes on data items that other functions reference. Hex-Rays does not normally print those.
  - Header `data ref` lines are only checked at the item head.

## Recommended handoff wording

"Canonical IDA, export and pool synchronization verified at `e19c447a…`. Report corrections are pending: remove the `checks.json` reference, commit first, and disclose that two pseudo-C bodies regressed to header-only, that the `06457910` evidence was dropped, the `ctx_field_map` label, the queue-only inconsistency, the thunk flag delta, and the excluded refs/backup and stash refs."
