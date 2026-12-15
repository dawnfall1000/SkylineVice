# Brief AI: native postfx GPU recorders for the in-game ordered-UI composite (AH) and PO-16/PO-25 (AB5)

Contracts: `AH-ordered-ui-hdr-composite.md` (in-game body of `CompositeRetailOrderedUiHdrOutput` 018E4F80, the job-30 HUD composite; its steps), `AB5-po16-po25-contract.md` (same callees inside the post chain). Base recorders exist: `post/native_post/rec_postfx.rs` (`postfx_pass` = 012DE6D0, `technique_fullscreen` 0646CA00, `technique_rectangle` 064A9C80/06463960, shared `native_raster` core, `register_site`), `rec_blur.rs`.

## AI1 (this brief): the shared recorders, in `rec_postfx.rs` (or a sibling `rec_postfx_ops.rs`), each a bit-exact port of its stock constant/binding build on the existing raster core, writing into a `frame_contract` lease and calling `note_output_write` when the destination is the selected output:

1. `RecordPostFxComposite` 06493D50 (AB5: 448-byte constants record, 3-vertex draw; slot inputs per AB5/AH tables).
2. `RecordMosaicPass` 062B0FD0 (`Mosaic` programs 635/636, 16 B constants).
3. `RecordTurbulentDisplacePass` 062BA480 and `RecordTurbulentDisplaceComposite` 062BADF0 (`TurbulentDisplace` effect).
4. `062A8B60` fullscreen postfx constants + draw (AH step 7; if the `C31D4A8` effect cannot be resolved from the ELF, refuse that one by name and implement the others).
Programs joined by effect / technique hash / relative pass against the live mount (`EffectReadiness`), never by ordinal alone; all missing inputs reported together; transcribe the constant layouts from the ELF (`zword site`) and add unit tests over the byte layouts (as AD1 did). Verify the two decompiler-truncated arguments AH lists (`v35` line 333, `v103` line 583) with `zword site` before wiring.

Worktree `G:/sv-wt/AI1-postfxops` (`w/AI1-postfxops`) from `integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia`; touch `crates/*/src/lib.rs` before checking.

## AI2 (after AI1 merges): the 018E4F80 native owner per AH (installer cut at the body entry LABEL_7 when `g_retailActiveRenderCallbackRecord` 0E6B7038 is empty; CPU stores kept stock; ping-pong primary / `BF0E1D0`; tail `postfx_pass` relative 25 into the primary lease with `note_output_write`; named refusals AH lists), then job 30 drops its AD5d-era refusal of `DrawOrderedUiRecordBanks(0)`.
