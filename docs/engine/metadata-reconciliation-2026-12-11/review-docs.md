# Docs reconciliation review (t_772cce38) — read-only

Repo `D:/SkylineVice`, HEAD `47c2cad8`. Nothing edited, staged or built; no DB opened. Measured against `_decomp-text/ps5-retail/names.tsv` (r340 export, byte-identical to `fd329bec`). Line numbers refer to the current working tree.
Dirty files left alone: arena-host `lib.rs`/`startup_quality_live.rs`, `attach_ps5_arena.py`, `retail-1.0-symbols.tsv`, untracked S7/S8 dirs, `ps5-scaleform-plugin-authoring.md` (the last is already linked nowhere in `docs/README.md`; owner must index it).

## 1. Recommended edits (exact)

### A. `docs/README.md`
Check with `py -3 tools/restructure/check_doc_links.py` after editing.
1. **After line 7** (Status audit line) add:
   `Branch integration receipt (2026-12-11, not a completion claim): [history/branch-integration-2026-12-11.md](history/branch-integration-2026-12-11.md), ledger [branch-integration-2026-12-11.csv](history/branch-integration-2026-12-11.csv). Save-to-renderer audit: [audits/savegame-renderer-audit-2026-12-10.md](audits/savegame-renderer-audit-2026-12-10.md) with [savegame-evidence-2026-12-10.json](audits/savegame-evidence-2026-12-10.json). Historical boot state: [history/boot-state-2026-12-10.md](history/boot-state-2026-12-10.md).`
   (Currently NONE of these are indexed; `docs/audits/` is not one of the four folders the rules name — either add `audits/` to line 3/5 wording ("Current docs sit in design/, howto/, engine/; audits/ holds dated evidence") or move on a later task. Do not move files in this task.)
2. **Insert before line 44's neighbours / append to `engine/` section (after line 44)**:
   - `[native-world-resource-contract/](engine/native-world-resource-contract/README.md): resource producer, type30 predecessor, image-map lifetime and 37-type registry receiver contract (names.tsv 122 rows, hook-plan.tsv, repro.py). Static; no hook installed.`
   - `[terrain-texture-contract-handoff.md](engine/terrain-texture-contract-handoff.md): terrain texture contract (t_46d57add).`
   - `[save-launch-names-queue.tsv](engine/save-launch-names-queue.tsv): 7 save-launch name proposals (not applied; see §3).`
   - `[renderer-decomp/](engine/renderer-decomp/README.md), [renderer-boundary/](engine/renderer-boundary/), [inline-console-census/](engine/inline-console-census/), [native-renderer-spec/](engine/native-renderer-spec/): static renderer map (r340 applied), boundary tables, inline console families, subsystem specs (S7/S8 untracked, owner-held).` These four are unindexed on main today.
   - Unindexed leftovers in `docs/engine`: `native-heap-touch-audit.md`, `ps5-main-heap-slab.md`, `ps5-smh-instance-pool{.md,-sites.tsv}`, `ps5-vehicle-2lyr-compute-c25{.md,-sites.tsv}`, `scaleform-draw-audit/`; `docs/design`: `renderer-context.md` (supersedes inline-console-code), `overhaul-plan.md`, `phase2-recipe.md`. Index or explicitly mark historical.
3. **New subsection after line 44** — "Source-embedded evidence (lives under crates/, not docs/)". Docs-index gap: the seven integrated leaves are invisible from `docs/`. One line each, pointing at the dir README/CONTRACT:
   - Lighting: `crates/skylinevice-arena-host/src/post/native_lighting/contracts/cpu-numeric/README.md` (C90510 numeric/plane recipe; resource2.md, review.md, names-queue.tsv; `.gitignore` present).
   - Post: `.../post/native_post/depth_copy_evidence/{README,CONTRACT}.md` (equal-extent scalar depth copy; `data/` 33 files); `lifecycle_evidence/SEAM.md` (temporal/exposure lifecycle seams, 31 files); `output_initialization_evidence/CONTRACT.md` (selected depth init, B-DEPTH-INIT); `temporal_access_evidence/{README,DIAGNOSIS,FIX-PLAN}.md` (conditional access/producer; cpu/gpu/nested/spec).
   - Shader: `crates/sv-shader/evidence/ps27-{public-opcode,local-toolchain,source-closure,texture-semantics}/README.md` (PS27 `shader_acceptance=false` stays).
   - `verification/t_98844fad/REPORT.md` (historical clean-build/blocked-runtime artifact).
   Wording must keep the caveat: evidence, not an enabled renderer path; names queues are proposals.
4. **Line 56** (root knowledge files) add: "Name proposals not yet in the export are listed in `docs/history/branch-integration-2026-12-11.md` and `target/metadata-reconciliation-t_772cce38/`."

### B. `docs/engine/renderer-decomp/README.md` (stale)
- **Line 10**: replace `460 proposed names for the next canonical IDA batch (28 have alternatives, listed in the comment)` with `460 proposed names, applied to the canonical database in batch r340 (2026-12-09, fd329bec): 383 exact names, 76 already carried as alias evidence/different existing names, 1 rejected (BeginRenderPhaseJob at 011E6BB0 vs 011F6070). 28 rows list alternatives in the comment. Historical queue; do not re-apply. Audited t_0ebe39d6.` (Verified now: 383 exact / 76 differ / 1 absent among 460 rows — matches the audit.)
- **Line 3**: "Forty read-only passes" leave, add after line 5 one sentence: `Status: static map complete; r340 synchronised the names; function bodies listed under "Not walked" (line 43-44) remain unwalked.`
- Line 43-44 "Not walked" is still true — keep, but later specs (`docs/engine/native-renderer-spec/S2b/S4/S6b`, `renderer-boundary`) cover some; add cross-ref sentence, don't delete.
- Line 8–9 open-risk 8 ("name look swapped 0A3DC2C8") — confirm against `names.tsv` before editing; not verified here.

### C. `tools/ida/export-db/README.md` (wrong full-restore claim)
- **Line 11**: `Rebuild a database from scratch: load the ELF …, apply_db.py _decomp-text/ps5-retail save` is wrong. `apply_db.py` consumes names/comments only (per t_0ebe39d6 inspection); it does not restore `types.h` or `prototypes.tsv`, comment writes may replace existing text, and the export misses undefined-item comments unless exported with the r340 `export_with_undefined.py` approach. Replace with: `Names and comments only: apply_db.py writes names/comments; it does NOT restore types.h or prototypes.tsv, and its comment writes can overwrite existing text (long comments truncate near 1024 chars). Not a full restore. Use on a private copy, review the apply-report, never as an unreviewed synchronisation. Types/prototypes need their own import step.`
- **Line 8–9** "Integrate (one writer)": add "Pin canonical SHA and ELF SHA first; backup; fresh reopen to verify; use post-verify hash as next pin; refresh the eight qpool copies under slot locks; regenerate pseudo-C for changed functions and callers (dump_pseudoc.py skips existing files — selected lists required)." Keep "Never pass -c".
- **Line 9**: "Conflicting names are kept and listed in apply-report.txt" — unverified against code here; re-read `apply_db.py` before keeping.
- Also check `tools/ida/batches/r340/README.md` header: batch-specific, add "already published; do not rerun publish_canonical".

### D. `docs/history/branch-integration-2026-12-11.md`
No edit unless owner wants: it states "Names queues are proposals" (line 47) — correct. Add a one-line pointer at line 86 to `target/metadata-reconciliation-t_772cce38/`.

## 2. Embedded names/comments in newly integrated evidence (queues present)
Verified against r340 `names.tsv` (exact / name differs / absent):

| Queue (under `crates/skylinevice-arena-host/src/post/` unless noted) | rows | exact | differs | absent |
|---|---|---|---|---|
| `native_lighting/contracts/cpu-numeric/names-queue.tsv` | 8 | 1 | 0 | 7 |
| `native_post/depth_copy_evidence/names-queue.tsv` | 9 | 0 | 2 | 7 |
| `native_post/lifecycle_evidence/names-queue.tsv` | 9 | 2 | 0 | 7 |
| `native_post/output_initialization_evidence/names-queue.tsv` | 8 | 0 | 0 | 8 |
| `native_post/temporal_access_evidence/names-queue.tsv` | 4 | 0 | 1 | 3 |
| `docs/engine/native-world-resource-contract/names.tsv` | 122 | 0 | 0 | 122 |
| `docs/engine/save-launch-names-queue.tsv` | 7 | 0 | 0 | 7 |
| `docs/engine/renderer-decomp/names-queue.tsv` (already r340) | 460 | 383 | 76 | 1 |

(The nine post/lighting rows counted "exact" above include only existing names; no queue has been applied since r340.)

Name conflicts needing a decision (do not overwrite; add alias in repeatable comment):
- `0026B794` queue `SelectEmbeddedTextureCopyProgramByShapes` vs exported `SelectRetailCopyProgramFromShapePair`.
- `09E8D0F4` queue `EngineFormatPhysicalComponentCounts` vs exported `engine_format_components_table`.
- `062C5200` queue `BindReconstructionInputAndNestedOutputSemantics` vs exported `RecordReconstructionInputPrepass` — the queue comment itself says it dispatches no prepass; exported name looks wrong/misleading but keep as alias until verified in original bytes.
- Lifecycle rows `0C036B20/0C036B22` are default `word_` names, kind global — need a proper role name or exclusion.
- Instruction-site rows (kind `site`/`code`, e.g. `0384AFE4`, `0026B1F3`, `0C90613`, `0C928E5`, `0626ABD4`, `0384B0A2`, `03FD14B3`, `01BC80F9`, `062EC4A6`) must be applied as comments/instruction names, not function renames; confirm each is not mid-instruction (AGENTS: separate zero-fill globals, interior sites, entries).
- `0A3E9C98` (cpu-numeric): guard marker in GNU_RELRO, zero-fill — treat as data/global.

## 3. Source-address ledgers not in any explicit queue (candidates)
Counts are 8-hex tokens in md/tsv/rs of each evidence dir that are neither in r340 names nor in any queue above (noisy: includes instruction addresses, `byte-coverage.tsv` ranges). Recommend individual naming only for the semantically described ones below; treat the rest as comment-only evidence.

| Dir | unnamed/unqueued VAs | Suggested candidates (with where described) |
|---|---|---|
| cpu-numeric | 530 | `0BE779F8` BSS pool, "never cast to image handle" (README, 11 refs; `global-operands.tsv`); `00C91135` (README, 9 refs); `00697B90`, `00E414F0`(queued), `01FA93A0` helper asm files (`*-helper.asm`: 00697B90, 01FA93A0 not queued); ranges `0148C4D0-0148C52F`, `014A2AA0-014A2D1C`, `062F7526-062F79A3`, `0642F400-0642F417`, `06438F90-06439030`, `064E3544-064E354F` (asm files; role not named in queue). Rest are `byte-coverage.tsv` rows — comment-only. |
| depth_copy_evidence | 421 | `00256670` (6 mentions: metadata-layout selector / third-size, CONTRACT.md); `01BCCD55` (store of third size into backing+5A); `01BCC4E0` and `01BCC370` (callers; `ConfigureRetailTextureBackingAndLayout` named in text); also `00219770, 0386A690(key 00AE00A5 creator), 03949ED0, 040D4180, 08512C90, 08516CB0, 0026A900, 01342F90` (data/*.c dumps) |
| lifecycle_evidence | 146 | `0091E330` (11 refs, "explicit override … bypass the pair" in SEAM.md), `0654D070` (registers C036B20/22), `0322A68A`, `0649107F`, `064914CC` (override paths), `0B3D2138` ActiveReconstructionOwner (only a name in prose), `0B3D2140` (4+5 refs: copy-only/normal flag set at 03842910), `0BED2284`, `FD6B9B27` hash, `042D704C/708A` registrations |
| output_initialization_evidence | 23 | `0BF0F140` DisplaySuffixDepth alias role (3 refs), `03FD143E`, `03FD14A6`, `0386A690` key 00AE00A5, `0D6FF360/364`, `0D6FABB0/B4` display/render extents, `0BF1A428` |
| temporal_access_evidence | 224 | `0B3D3160/3168/3170/3178/3180/3188/3190/3198/3130` nested pair/scratch pairs (README/DIAGNOSIS), `0BF6DF20..0BF6DF40` display pair/stencil view (BF6DF40 documented as Uint stencil-aspect view), `0D6FF328` (creator `0386A0E0`, descriptor 00FF1401), `0386A0E0` creator (callers 02F3406E/0645C87F), `0386A55C`, `0386A5A8/A5BC`, `01BCA490`, `06AD2A7A`/`0048742C` (USER binding in semantic-routes.tsv, not names), `0893E3D2` (R8_UNORM optional output history store), `029A0330`, `062E9890` main resident bank, `062ED320` copy-only owner output-history→transient, `062ED4E0` TAA2 slot17, `0B3D2138` |
| PS27 (`crates/sv-shader/evidence/ps27-*`) | not scanned (JSON/TSV, no names queue) | read `selected-producers.tsv`, `root-references.tsv`, `blur-producer-calls.tsv` for producer VAs; explicitly unresolved A0 semantics — comments only, no renames until acceptance |
| native-world-resource-contract | covered | 122 queued rows; `docs/engine/native-world-resource-contract/contracts.tsv`/`hook-plan.tsv` carry 33 additional hook-plan rows to cross-check for non-queued VAs |
| save audit | not scanned | `docs/audits/savegame-renderer-audit-2026-12-10.md` and `docs/howto/load-savegame.md` may cite further save VAs beyond the 7 queued (`06572AD0, 06590450, 06573070, 06573F20, 06574290, 0C045230, 0C05C058`); also `0C045470` (16×312-byte slot array, referenced in the queue comment) is not itself a row |

Also not in the integrated tree (retained branches, see t_0ebe39d6 `explicit-name-proposals.tsv`): `native-post-implementation/names-queue.tsv`, `native-world-list-contract/*`, `native-world-lifetime-contract/names.tsv`, `ps5-input-module-names.tsv`, `ps5-streamed-texture-names-queue.tsv`, `boundary-coverage/r440a-names-queue.tsv`, `native-firstframe-lightpost-contracts/*`. Per REPORT.md, 370 distinct requests remain unreviewed; those branches must not be deleted before these are applied or rejected.

## 4. Caveats
- Comparison is exact-string on names/VA; no original-byte checks, no IDA, no alias-substring search (REPORT noted 80 alias matches for retained queues; not recomputed for these new queues).
- VA token scan is regex-based, includes false positives (immediates, offsets); not a semantic audit of every comment.
- `docs/README.md` index edits are safe text additions; none touches dirty files. Don't run `apply_db.py` on the new queues unreviewed (§1C).
