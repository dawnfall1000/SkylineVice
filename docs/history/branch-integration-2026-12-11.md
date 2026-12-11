# Branch integration — 2026-12-11

Task `t_1b2c5f84`, following audit `t_45f8381b`. This is a bounded integration receipt, **not completion of the repository cleanup or an in-game rendering milestone**.

## Publication and preservation

- Original canonical local main: `461e7a9d52db32dce5b44a058eb4abb90e53e462`.
- Integrated code/evidence head before this receipt: `ec52f2cd201b565eb4c96ffd4a49885d56228607` on `integration/t_1b2c5f84-ready`.
- Work was assembled and tested in isolated `D:/SkylineVice/.worktrees/t_1b2c5f84`; a detached original-main worktree supplied the comparison baseline. The live main plugin edits were not used as build input.
- Authenticated forge policy readback: main is not protected, required approvals are zero, pushing/merging is permitted, and no pull requests exist. No local contribution/CODEOWNERS policy requires a PR. Publication **completed by local fast-forward** after rechecking the original main SHA. Readback confirmed the new main, identical staged/unstaged diffs, and unchanged byte hashes for all 19 captured dirty/untracked working files. No remote push was performed.
- All 27 candidate tips were rechecked unchanged and pinned under `refs/backup/t_1b2c5f84/`. No branches were deleted, reset, rebased or force-pushed, and no stash was used.
- Four originally blocked/active refs advanced concurrently: tasks `t_44a1cac6`, `t_a47fb777`, `t_e41483b0`, `t_f5999ba5`. Their new tips are retained, not silently approved. Original tips are additionally pinned under `refs/backup/t_1b2c5f84-original/`.
- The complete 187-ref ledger is `branch-integration-2026-12-11.csv` beside this report. Source refs remain necessary until canonical metadata reconciliation and final deletion checks finish.

## Integrated independent branches

These nine completed scopes were merged with original commit ancestry, without conflicts:

| Task | Scope | Source tip | Integration commit |
|---|---|---|---|
| `t_70e2bc76` | Reviewed cleanup, deduplication and offline-helper optimizations | `69db13789bf047919c3fb6af2d29f79259def11d` | `44a7bd299e2f` |
| `t_46d57add` | Terrain texture contract documentation | `73fa3e75f1c2830e0ad3440456135abca8aa90ce` | `7fb9b01f4dc3` |
| `t_198ec132` | Isolated selected-ASAV launch and save validation | `61be21abf862faa0c9afb75f0c74ca1739f2d9fb` | `c801875835e9` |
| `t_98844fad` | Historical clean-build/blocked-runtime verification artifact | `229076414538a60e16d1db154c20386556ef3fd4` | `8a9684c08890` |
| `t_c5d819b3` | Historical boot-state report | `c3141b8fbaf55397cf0671a8aafb7fa62f81a964` | `42bb4e6e33a8` |
| `t_f37d8614` | Save-to-renderer audit and read-only diagnostic | `aed179f6169b73476f9d31a495fe4bb9f5ad60fb` | `0aa0ca6661bb` |
| `t_1a8ea4d1` | Public A0 opcode lineage evidence | `e7e88fdeb44ebb69a052645da58618ceb4622b00` | `006626330529` |
| `t_e524a889` | Primary derivative-mechanism evidence | `51a953848fea98680bcf7cf6b1f06ab7a9a885b3` | `576e519a4004` |
| `t_94f020a2` | Local toolchain comparison evidence | `ecff1b541f4d98407b428a1be17be716118fe311` | `2d3499479216` |

The cleanup received independent read-only review (`sa-0-e010a0dc`) with no blocking findings. Build/test parallelism was capped explicitly on this shared machine. Historical reports and original scope limitations remain historical; their integration does not make their unmet runtime checks pass.

## Selected evidence leaves, not whole renderer histories

Seven additional completed research scopes were imported using nine `cherry-pick -x` commits. All nine source/integration stable patch IDs match exactly. Every changed path is an evidence/contract path; no production renderer module, shader lowerer or installer was enabled by these picks.

| Task | Selected original commits | Scope |
|---|---|---|
| `t_0570989b` | `b06865f7`, `676dc2f4` | PS27 sampled-source range evidence and explicit unresolved A0 semantics |
| `t_40b5380a` | `3f77066b` | Equal-extent scalar-depth copy contract |
| `t_8c3ec636` | `8d7a9ad6` | Complete C90510 numerical/plane recipe, original-byte evidence and resource2 diagnosis |
| `t_8db6b2d0` | `67590045`, `ecda5f54` | Type30 predecessor/resource lifetime contract and review corrections |
| `t_b326b207` | `3e63b08d` | Selected depth initialization evidence |
| `t_e7e1bd0d` | `0764a16e` | Temporal conditional-access/producer diagnosis |
| `t_25a39780` | `8b93ed65` | Temporal/exposure lifecycle seams |

These branches carry substantial unmerged renderer ancestry. Only their listed research leaves are integrated; **the branches are not wholly merged and must be retained**. Some reproduction workflows intentionally refer to pinned source objects on retained branches. PS27 `shader_acceptance=false` remains unchanged. Names queues are proposals, not evidence that canonical IDA or pseudo-C has already been updated.

## Validation actually executed

Full logs, commands/receipts, hashes and source-ref snapshots are in the task's evidence archive, generated under `target/branch-integration-t_1b2c5f84/`.

| Check | Result |
|---|---|
| `cargo check --workspace --locked --offline` | **Pass**, with `CARGO_BUILD_JOBS=1`. Initial parallel fresh SDL build failed restoring CMake `generate.stamp`; the bounded serial retry passed. |
| `tools/boot/stage-gate.sh --stage <owned-stage> --label ready-batch` | **Pass**: release arena DLL built; 2,967 retarget rows; zero stock-byte mismatches, unmapped ELF rows or staged patch mismatches; 852 arena imports, 907 DLL exports, no unresolved armed imports. |
| Baseline attachment comparison | Independently attached original main; resulting PE SHA-256 exactly equals integrated PE. This is attachment equivalence, not runtime equivalence. |
| `python -m unittest discover -s tools/boot -p 'test_*save*.py' -v` | **25 passed**, no title process or live-save mutation. |
| Eight relevant Rust library suites | Initial run: **971 passed, 7 failed, 34 ignored**. Five missing-symbol/census fixture failures were then individually rerun with the stage symbol sidecar and original census and **all five passed**. Do not call the aggregate suite green. |
| Configured broad Rust rerun | **Timed out after 300 seconds** among GPU tests. Remaining unverified cases include `packed_scene_resolves_through_the_shared_choke_rtx`; the mounted spline-bake test also lacks the required `shaders.rpf` input. No timeout is counted as a pass. |
| GPU-free Python runner, integrated and detached baseline | Both **74/170 pass**; all 170 per-test exit codes identical. Other tests have historical missing inputs/required CLI arguments, stale assumptions or parent-only subprocess restrictions. The runner itself exits zero despite individual failures; that is not a suite pass. |
| `cargo test --manifest-path crates/sv-elfmap/Cargo.toml --locked --offline` | **Pass**, but the crate declares zero tests; compilation/doc-test completion only. |
| Changed-file syntax | **59 JSON** documents and **79 Python** files parsed successfully. |
| Evidence manifests | **153/153 hashes and byte counts match after LF canonicalization**, zero mismatches. Checkout files have CRLF, so this is not raw-checkout-byte equality. |
| `git diff --check` | **Pass**. |
| Title boot / visual / gameplay acceptance | **Not run or claimed**. This batch does not close the renderer boundary or the in-game milestone. |

## Eleven retained candidates and explicit blockers

1. **`t_1dd1fb3c`, input:** branch is complete at component scope, but it changes `tools/title-startup/installers/retail-1.0-symbols.tsv`, which has pre-existing live plugin edits on main. Do not disturb or stage another session's changes. Publication requires the file owner to finish or an explicit reconciliation. No title input acceptance is claimed.
2. **`t_5b1c3382`, terrain converter:** independent review found a new numerical contract defect, reproduced by a compiled Rust witness. For `e=2^-60`, `d=2^-83`, column `(1,1,e+d)`, row `(0,1,-1)`, height axis `(1,1,e)`, heights `[0,3,0,3]`, a 2x2 zero-origin grid emits a first edge exactly four times the height axis. Its zero projected area is nevertheless accepted. Fix robust zero/sign predicates and add a regression; do not substitute a fixed epsilon that rejects valid small scales.
3. **`t_8de9bc9a`, entity transform:** the same independent review reproduced acceptance of an exactly singular matrix with identical first two rows: `[[1,1,e,0],[1,1,e,0],[0,1,-1,0]]`, `e=2^-60`. Cofactor rounding produces a nonzero computed determinant and an invalid normal matrix. Robust singularity handling and a regression are required. The branch also overlaps main's dirty `lib.rs`.
4. **`t_506147ec`, temporal shader specialization:** depends on the unmerged coherent renderer/typed-format baseline and incomplete temporal-recorder lane `t_58f7ef37`. Do not import its entire chain to obtain one leaf.
5. **`t_6308c669`, FXDB profile service:** extends the unmerged `native_world_profiles` baseline; single-hook/symbol, source-event/lazy-transfer and raw-reader installation gates remain open.
6. **`t_76e9c8be`, ClipDistance:** its leaf relies on unmerged device negotiation/mesh/descriptor code; test imports `MeshShaderCaps` and `MeshShaderSupport` are absent from main. Consumer installation is still separate.
7. **`t_7c316d3d`, raster bridge:** depends on the unfinished raster/FXDB/list/resource/camera baseline and installation lanes. Its complete carrier history is not an accepted main batch.
8. **`t_acad2de6`, RT uplift:** coherent no-mirror baseline and typed FrameCommands/scene joins are unmerged; title hooks and hardware lifecycle/source-remap acceptance remain pending.
9. **`t_b8d40a4a`, raster service:** component fixtures have been validated, but its cumulative geometry/runtime/renderer dependencies and actual producer/shader/resource/presentation join are not closed.
10. **`t_d86dc2a5`, resource owner:** requires unmerged gameplay-resource/entity and leased FrameCommands consumers; real uploads/load-unload soak remain pending.
11. **`t_de95c756`, baked BVH4:** depends on the unmerged RT scene/runtime chain and title join; hardware intersection/fallback/lifecycle acceptance and named BVH8/alpha/deformed gaps remain open.

The numerical witness sources and output are included in this task's attachment, and actionable evidence is recorded on both original source cards. Only the `default` Hermes profile exists; no invented specialist assignment or self-assigned repair card was created.

## Downstream ownership

- `t_772cce38`: reconcile documentation, names/comments/types, canonical IDA and pseudo-C. Include the seven newly imported evidence queues and metadata on retained branches. No canonical database was modified by this integration task.
- `t_a36d774c`: perform final source-tip, worktree and metadata-preservation checks before any branch deletion. This task deletes **nothing**.
- Root `t_2c1ac814`: retain the unfinished renderer lanes and the two newly diagnosed numerical repairs. The repository cleanup is **not complete** while those contributions or required canonical metadata remain unverified.
