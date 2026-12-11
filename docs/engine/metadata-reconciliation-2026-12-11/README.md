# Canonical metadata reconciliation — 11 December 2026

Task `t_772cce38`; source baseline main `47c2cad8f4d7f5a73a63eb4de8249c09a6532774`, following artifact audit `t_0ebe39d6` and integration `t_1b2c5f84`.

**Published a verified, scoped PS5 retail synchronization. The repository-wide cleanup and complete synchronization of every retained branch are not complete.** The explicit queues below are reconciled; narrative-only findings, active newer branches, missing Scarlett artifacts and incomplete fresh Hex-Rays coverage remain explicit gaps. No unfinished runtime functionality was imported and no branches were deleted.

## Canonical artifacts actually updated

| Artifact | Result / evidence |
|---|---|
| `_decomp/ps5-retail/retail.i64` | 459 requested address records saved and exactly verified after a fresh canonical reopen: 377 renames (178 functions, 199 other items), 82 annotation-only records. 365 file-backed original-byte matches, 94 PT_LOAD zero-fill extent/content matches. |
| Recoverable original | `_decomp/ps5-retail/retail.i64.bak-20261211-pre-reconcile_20261211`; byte/hash-verified before rehearsal or canonical writes. |
| `_decomp-text/ps5-retail/` | Export from a hash-verified private copy; 377 requested names and 457 changed comment slots compared against direct saved-IDB results. All prior export name keys, meaningful names and comment prefixes preserved; types/prototypes byte-identical. |
| Automatic thunk label | IDA additionally named `06389180` as `j_DestroyAlternateProxyBody` after its tail target `01C794C0` was named. Separate before/after IDA queries verify identical original bytes `E9 3B 03 8F FB`, the exact target and the old `sub_6389180` name. Consequently the export gains **378**, not 377, name rows. The thunk's pseudo-C is in the refreshed scope. |
| `target/pseudoc` | 2,024 selected outputs hash-verified: 2,015 freshly generated bodies, two authentic prior bodies retained with verified identifier-only rebinding after timeouts, and seven header-only fallbacks. The two retained bodies are explicitly not fresh decompilations. Includes changed-function owners, callers, data-reference users, caller-header dependencies and three additional dependencies found by a full-corpus old-name scan. |
| `target/rdecomp/db/0..7/retail-ro.i64` | All eight replicas refreshed under slot locks; every packed hash read back and equal to canonical post-verify pin. |
| Canonical docs | Index integrated evidence and current renderer-boundary precedence; correct stale r340 queue status and the incorrect `apply_db.py` full-restore claim. Preserved historical source comments rather than silently erasing them. |

**Post-reopen canonical pin:** `e19c447ab8eb8236fcfde1baf0ef00ab04c08a0e9a003ba86f37dd6c8223feb7`.

Pre-state/r340 pin: `7428bfb4b99e081b7b44580f2e207d7eeb6d6a872edaf63ca19380e6b9e2cdcd`. Original retail 1.0 ELF: `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Addresses are ELF VAs; no universal file-offset bias or 1.002 transplantation was used. The batch requests no relocation, type, function-creation or item-boundary edits. The verified derived thunk also changed its IDA function flags from `0x5480` to `0x54C0` (bit `0x40`); no whole-database flag/boundary equivalence is claimed. A role label/comment is not an installation or lifetime certificate.

## Reconciliation matrix

The complete [per-proposal matrix](reconciliation-matrix.tsv) has **1,199 source-row occurrences**, including duplicates and historical rows. Counts here are not distinct-address counts:

| Disposition | Rows | Meaning |
|---|---:|---|
| Applied name | 463 | Source request equals a newly applied name; repeated sources share a single canonical write. |
| Applied comment/alias | 137 | Source evidence retained exactly, preserving a meaningful name, candidate qualification or existing item head. |
| Already processed by r340 | 458 | Historical renderer-map queue: 383 exact names and 75 preserved aliases. Not replayed. |
| Historical non-address layout | 1 | `ctx_field_map` at `00000000` was excluded by r340; preserved as source only, not an IDA type. |
| Superseded source versions | 119 | Older list/proxy supersets and older capture-seal snapshot retained as provenance, not replayed. |
| Superseded/unsafe roles | 16 | Later evidence preferred; incompatible role requests held instead of importing false semantics. Includes the unresolved `000AF2A0` proxy-list label versus existing compute-flush identity. |
| Blocked wrong-build rows | 4 | R440a queue explicitly says 1.002 while its companion claims 1.0. Byte identity of a nearby function is not a cross-build map. |
| Blocked known rejection | 1 | `BeginRenderPhaseJob` at `011E6BB0`; actual scope-begin evidence is `011F6070`. |

The 600 applied source rows deduplicate into 459 address records. [Source summary](source-summary.tsv), [30 exact source snapshots](sources.json), [manifest](manifest.json), [exact IDA apply receipt](apply-applied.tsv), [fresh-reopen verification](verify.tsv) and [full direct IDA outcomes](apply-result.json) trace each update to its original path, Git blob, source commit, pinned tips and line. Snapshots preserve metadata from retained branches without importing their runtime ancestry.

The separate [778-row file/history matrix](metadata-file-matrix.tsv) records source and current-main blob identities. Only 75 rows have the same content on the audited main snapshot; the other 703 are historical/superseded versions or retained branch content, **not automatically 703 missing updates**. Non-queue narratives/inline annotations are not certified as applied just because their file is inventoried. Older r108 output is historical provenance, not an unconditional rename queue.

### Evidence choices

- Later source-fill and source-split contracts supersede narrow lifetime names at `064C2BF0`, `064C2D20`, `03F66D10`, `032E6050`, `05C707C0`. Constructor-proved WorldRegistry Type30 names win over misleading proxy identities. Existing meaningful names remain intact; alternative valid roles are comments.
- `0384B53D`: the condition controls semantic setup, not dispatch; selected-extent dispatch evidence is applied. `01FED3A0` retains its historical name with a **LUT bake, not exposure-feedback** correction. The older “creator remains unjoined” proposal was excluded in favor of selected lifecycle evidence.
- `062C5200`: preserve the historical name but record **binding setup with no prepass dispatch**. `044960C0`: preserve the inherited name but explicitly record **INT41; RET**, never a CPU-safe zero-return permission.
- Copy selectors use record `+38`, not the buffer-count sentinel at `+18`; format-component elements are DWORDs. Alternate sampled format metadata does not initialize pixels. Candidate/inference qualifications are preserved in comments. The conservative rename filter uses a request-level `queue only` substring; some duplicate requests omit the writer-instruction phrase and are renamed while others stay aliases. The matrix records exact outcomes; this is not a uniform confidence policy.
- Picker callback corrections at commit `e8fa0c0c` distinguish drawable `+48`, proxy `+60`, and world/local bounds receivers; they do not certify a production source seal or allocator/provider closure.

[World semantic review](review-world.md), [light/post/input/save review](review-lightpost.md), and [documentation review](review-docs.md) are pre-apply, read-only review notes, not final count/verification receipts. Some refer to earlier inventories or not-yet-applied status; the machine matrices and this report are authoritative for this batch.

## Verification and recoverability

1. Checked writer process command lines/sidecars; hash-verified the dated canonical backup and private rehearsal copy. Applied/reopened the rehearsal before touching canonical. The publisher compared canonical pre-state and resulting annotations against rehearsal, saved normally, then freshly reopened canonical and compared **all 459 exact names and both relevant regular/repeatable comment slots**, including line comments.
2. All pre-existing meaningful names and annotation text prefixes were retained. All exact supplied comments for applied source rows were found in direct final IDA outcomes; no comment excerpts or silent truncations were needed. Conflicting sources remain in the matrix rather than replacing analyst text.
3. Export includes both r340 and current undefined-item annotation heads; prior name/comment keys and text prefixes were independently checked. Definitive user prototypes remain zero and unchanged; this is not evidence that every inferred signature is correct.
4. Selected pseudo-C staging resumed after an actual 600-second timeout and another stalled >=600-second invocation. Only the task-owned tracked process tree was stopped; no IDA image-name kill was used. Two stalled functions receive explicit fresh-decompilation timeout reasons. Their authentic prior bodies were restored after review with lexer-based name-token rebinding only; this is not invented C or a claim of fresh Hex-Rays success. All previous selected outputs are retained in local `pseudoc-original.zip` / supplemental originals; new outputs have a [per-file hash/fallback receipt](pseudoc-verification.tsv).
5. Pool slots 0/1 had orphan sidecars despite no slot locks. After confirming no IDA process remained, sidecars were moved to recoverable task-owned quarantine under `target/metadata-reconciliation-t_772cce38/orphan-pool-sidecars/`, with hashes in [orphan-sidecars.json](orphan-sidecars.json). No active slot was overwritten. All eight final packed hashes match the canonical pin.
6. Existing dirty/untracked owner files were hash-pinned before work and are not staged or modified by this batch. No stash, runtime merge, reset, branch deletion, title boot or game acceptance claim.

## Blocked and retained

- **Four R440a rows** (`0369E580`, `019122F0`, `002F2164`, `002F2196`): retain their source branches and verify a single source build/address mapping before application. Existing matching names are not build verification.
- **Fresh pseudo-C coverage gaps:** `0009B250`, `00A022B0`, `0131FD30`, `0369E590`, `03837D00`, `042CE490`, `0732E340`, `077B2120`, `07B1A140`. Four exceed the established size limit, three return no body, and two stalled. Current headers/comments and precise reasons are published. Seven were already body-unavailable before this batch. The two timeout cases previously had real bodies: those authentic bodies are retained with lexer-based identifier-only rebinding of verified name changes, explicitly labeled NOT fresh decompilations; originals and exact rebind receipts are retained in `retained-pseudoc-bodies.json`.
- **Scarlett canonical database missing** at `_decomp/game_scarlett_master.exe.i64`; no Scarlett database or pseudo-C synchronization was performed and no PS5 names were transplanted into that build.
- **Narrative-only/inline findings and local ignored queues:** the upstream audit's broad source/file inventory and unreceipted `target/wk-*` candidates are not all semantically extracted or certified by this explicit-queue batch. Unqueued address mentions in PS27, lifecycle and resource hook ledgers remain source evidence, not automatically safe names/types. The whole pseudo-C corpus remains unverified outside r340's selected scope plus this batch.
- **Active source drift:** the completion snapshot enumerates 213 local/remote head refs, compared with upstream integration's 192; 27 ref entries changed/appeared relative to this task's initial all-ref snapshot. [Exact drift](ref-drift.json) and [all 213 retained ref/tip rows](branch-retention.tsv) are recorded. Later picker-provider/receiver, temporal-depth/recorder, PS27, lighting/world packet and source-split work is not silently approved or imported. No finite snapshot can certify updates produced after its cutoff.
- **Pending integration remains pending:** retain the upstream eleven candidates (input dirty-symbol overlap; terrain/entity numerical defects; temporal/profile/ClipDistance/raster/RT/resource/BVH installation baselines), the seven evidence-only source carriers with unmerged runtime ancestry, every active worktree branch and any ref with unique narrative/inline metadata. Preserving its name table alone does not make a branch deletion-safe. See the [integration receipt](../../history/branch-integration-2026-12-11.md).
- **Uncommitted owner documentation** (S7/S8 and plugin authoring) and the dirty title symbol table remain owner-held. Proposed project-rule rewrites were not silently adopted. No generated symbol rebinding or runtime address table was overwritten.

These gaps are handed to existing root `t_2c1ac814` and final audit `t_a36d774c`. The latter must not call the whole cleanup complete or delete branches on the strength of this scoped metadata receipt alone.

## Independent review and scoped limits

The [independent final review](final-review.md) confirmed database/export/pool correctness and all selected file hashes. Its pre-commit publication/checks-file concerns are resolved by the final commits and `checks.json`; the two timed-out prior bodies have been retained as described above. Review notes are point-in-time findings, not updated final counts.

The corrected capture-seal snapshot is **not a full superset**: it drops `06457910` camera-hook evidence, although that name was already canonical. Its read/reset evidence moved into the retained contract narrative and is not newly applied to IDA here. Preserve that source. The historical `ctx_field_map` row is now explicitly non-address source metadata, not “already applied.” Multiple admissible alias names use source order plus explicit Type30 preferences; all ten reviewed conflict results agree with the semantic reviews, but this is not a general evidence-ranking algorithm. Ref snapshots of heads/remotes are not a deletion audit of archive tags, backup refs or stash. A separate all-ref snapshot is included for their retention. Freshened pseudo-C headers preserve both comment slots without the legacy truncation, so their format differs from older corpus files.

## Consistency-check results

`verify_receipt.py` passes actual canonical/backup/eight-pool hash readback, all 30 source Git blobs, all 1,199 matrix dispositions, all 459 requested direct IDA outcomes and all 2,024 published pseudo-C file hashes. `restore_retained_bodies.py` passes both authentic prior-body hashes and exact identifier-only changes. Staged `git diff --check` passes. All **104** actual relative Markdown links in the changed report/index/tool documentation resolve.

The repository-wide `check_doc_links.py` gate **does not pass**: before adding these receipt files it reported 26 existing broken links (stale AGENTS locations and absent retained-branch documentation). With all immutable provenance receipts tracked it reports **1,864** missing-path occurrences across 3,832 references: its root-token scan also treats source paths from retained Git objects as if they were live-main documentation paths. These raw source references are not rewritten or hidden to make the gate green; source snapshots are independently checked against their exact Git blobs. This remains a tooling/documentation consistency gap, not a passed global gate. Complete logs are retained in the task run directory and summarized in `checks.json`.

## Reproduction and deliverables

[Batch tooling](../../../tools/ida/batches/reconcile_20261211/README.md) is pin-specific and already published; do not rerun its canonical publisher. Local logs, backups, exact prior output archives and staging remain under `target/metadata-reconciliation-t_772cce38/`. Source snapshots, per-proposal/file/branch matrices, exact direct IDA receipts, export checks and pseudo-C hash/fallback receipts accompany this report and are included in the task-owned documentation commit. Final consistency-check and publication results are in `checks.json` and the task handoff.
