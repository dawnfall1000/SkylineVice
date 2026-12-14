# Brief B: wire cascade processing (CS131) and the async classifier into MV-08 live recording

## Diagnosis (orchestrator)

- Normal boot world72zmember stopped at MV-08 row 36 in `post/native_lighting/cascade_live.rs`: `minmax()` resolves the cascade depth (scene row +0x61B8, key 0x00820036, mip 0) and all four storage outputs (semantics 0BE85B8A/8C/8E/86 at row +0x6278/+0x6280/+0x6288 and +0x6220 or +0x61D0 by byte 0BE8777C; log: R16_UNORM [512,2048] mips 0..2 and the R16G16 output), then ends in the unconditional `bail!("CS131 needs cascade depth writer receipt ...")` (line ~113). `record()` then bails for the early/late classifier (0643AC90) with "requires classifier arguments and quad outputs".
- The GPU owners already exist and are documented as complete but unwired: `post/native_lighting/cascade_record.rs` with `cascade_record/delivery.md` (read it: supported paths include "selected processing compute" CS131..136 and the classifier sequence 121/122 -> 123 -> 124 -> 125/126 -> 127 -> 128/129 -> 130 with `ClassifierOwner`, `PreparedInitialization`, `PreparedClassification`, `ArgumentsProduced`, `ProcessingSite`/`PreparedProcessing`). delivery.md "Caster/composite raster, mainview registration and full T2 output remain the existing downstream integration scope" is this task.
- Stock order in 0644AFF0 (spec `docs/engine/boundary-coverage/live-anykyty/specs/F04-mainview-shadows-sss.md`, section 0644AFF0/0644C660): begin context, min/max 0644C660 (CS131, effect `cascadeshadows_processing`, pass by selector byte 0BE85B80, CPU dispatch `groups()` already in cascade_live.rs), classifier 0643AC90 before or after it by `owner+0x122` (cascade_processing.rs selects early/late), processing compute, then the tail classifier call. Gates are already decoded in `cascade_processing::select`.
- Depth-writer dependency: the cascade depth atlas is written by the native caster path (`post/native_lighting/caster.rs`, `writes().recorded(atlas, slice)` per complete slice; a parallel worker makes slice 2 complete). CS131 must consume that writer's receipt: require all four slice receipts for the atlas wrapper that MV-08 samples (same native image/backing as `depth()` resolves) and order depth-attachment write -> compute sampled read with a real barrier. When a slice receipt is missing, keep a named refusal (that is a genuine missing input, not a guard).

## Change

In `cascade_live.rs` (and only the wiring parts of `cascade_record.rs` / `cascade_processing.rs` that delivery.md designates as hooks): replace the CS131 `bail!` with recording of the selected processing pass through the existing PreparedProcessing/ProcessingSite owner with the resolved depth binding and the four storage outputs; then implement the early/late classifier call (0643AC90, args owner+0x10..+0x40 as read today) through ClassifierOwner/PreparedInitialization/PreparedClassification in the stock order, publishing results through the existing output publications. No new registries, no dummy descriptors, no clamps or gate-offs (delivery.md "Admission and integration boundary"). Keep refusals only for the unadmitted capability cases delivery.md lists.

## Verify (director runs)

`cargo test --release -p skylinevice-arena-host native_lighting::cascade` plus your focused tests (order selection, receipt requirement, dispatch groups). List them in the hand-off.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`. Vulkan barriers per spec (synchronization2).
