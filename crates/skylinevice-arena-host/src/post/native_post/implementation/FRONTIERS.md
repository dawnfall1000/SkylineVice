> Historical59d68f38 checkpoint. Superseded by CURRENT-FRONTIER.md and CONTRACT-v2.md.

# t_58f7ef37 — incomplete implementation checkpoint

Base: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. Imported diagnostic parents: original `8b93ed6505cf75cbcdcd25ffd68a7f2942ead272` and `55a2471e85b2b4bf23342563a48fa7cd4be1e754`. `compute.rs` is selectively reused from checkpoint `f7ea91ea0836681b63ef55943605b2e9065cf190`, not that checkpoint's obsolete tuple model or history implementation. No legacy context mirror is merged.

## Blocking static temporal seam: B-TEMPORAL-ACCESS

Sources already delivered by the diagnostic tasks:

* `diagnosis/data/stage-contracts.tsv`: base TAA2 CS2640 / TAA2U CS2646, technique688111F6, relative0. This is reference catalogue evidence, not a live1.002 capture.
* `diagnosis/data/semantic-routes.tsv`: the same stage's original ResourcePath/semantic join.
* `lifecycle_evidence/SEAM.md:29–41`, `docs/engine/native-firstframe-lightpost-contracts/temporal-detail.md:22–25`: optional history and alternative integer/noninteger output bindings and the separate reconstruction prepass.

Selected recipe0's lowered reflection includes these storage-image paths:

| ResourcePath | Semantic | Missing branch-qualified producer/use proof |
|---|---|---|
| USER[2]+0x1d0 | 26D6D186 | nested reconstruction prepass output, not established merely by the resident bank |
| USER[2]+0x1f0 | 29F86E98 | separate nested prepass output |
| USER[2]+0x210 | 8151BD71 | owner+354 float-output history binding; CPU clears it in the +120 integer arm |
| USER[2]+0x230 | 0893E3D2 | optional owner+34E history UAV; optional pair exists only when owner+15C!=0 |
| USER[2]+0x250 | 49CBCC0A | alternative owner+356 integer-output history binding; CPU clears it in the noninteger arm |
| USER[2]+0x270 | 974E3738 | actual transient output+60 |

Reflection proves that these descriptors occur in the lowered program. It does NOT prove that every listed image operation executes on every input. Conversely a CPU-side null binding is NOT proof that a lowered preservation read disappears. The inherited compute admission service requires every reflected slot and initialized ranges for storage preservation reads. The supplied lifecycle diagnosis closes the bank event/lifetime, not this selected conditional shader-access/resource join.

Before implementing the complete normal recorder, upstream diagnosis must supply: exact runtime predicates/control-flow for the six paths, actual same-generation native producers/ranges/initialization for the selected nested outputs, and either a proved native shader specialization/descriptor feature contract for genuinely inactive null resources, or the real selected valid publication for them. Do not bind black/dummy UAVs, invent resources, bind every declaration indiscriminately, or mark allocation/layout as initialization. A selected real shader may still have more lowered accesses than its original numeric data loads; preserve those reads.

This worker stopped at that seam. It did NOT diagnose a new lowering algorithm, change sv-shader, install a normal TAA2/TAA2U recorder, or remove required output refusals. It does not claim that all six paths are unconditional or that the original title used invalid descriptors.

## Additional unfinished work (not silently delegated to callers)

* Full native record-time constants-A producer (filter weights, masks, sampler policy/bias and all persistent owner lanes), separate nested constants-B producer, and nested prepass recording still need implementation from the complete selected join. Only the exact reset mutation and immutable208/208/240 ring spans are implemented here. Capturing176B provenance is not the native outer producer.
* Persistent temporal image creator/first-init receipts and complete normal6/0/8/copy-only/raster/nested sequence are not implemented. `TemporalBank` is a validated leased state model. Its `initialized_owner` field retains an owner; it is NOT used to admit initialized reads. Actual reads require the existing owner's exact `ImageReadiness` proof through the compute service. No generic Arc is an initialization receipt.
* Exposure implements the16B pair and four-ones override native allocation/initialization plus mounted late/phase36 compute recording. Other luminance/histogram/mode5 resources remain with the actual existing owner passed as `luminance_owner`; this is not a full replacement029936B0 bank creator. Parent must honor creator a6|a7 and the full destructor/scheduling seam.
* The compiled `frame_contract::PostFrame` is not wired into the old `chain::PostFrame`; normal-chain integration cannot proceed until the selected temporal/output frontiers are closed. Existing entry/chain/refusals remain byte-for-byte unchanged.
* Output sibling's B-FOOTAGE/B-BLUR-WAVE/B-BLUR-MASK/initialization/service frontiers remain exactly as its own published diagnosis. This checkpoint does not close them.
* Actual mounted version, owner publications, accepted-prefix synchronization/initialization transactions and installation are parent integration work. The native recorder's `EventReceipt` is an encoded-command receipt, not acceptance/completion. FrameGeneration alone never certifies a particular accepted prefix.

No gameplay, T5, GPU synchronization-validation or complete temporal implementation acceptance is claimed. Task must remain blocked, not done.
