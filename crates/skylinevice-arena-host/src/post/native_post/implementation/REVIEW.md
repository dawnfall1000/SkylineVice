# Independent review and correction record

A read-only Reviewer-Claude review was run on the initial partial checkpoint, not a complete temporal recorder. It reported two high and five medium findings plus lower-severity issues. It performed no builds/tests/edits/GPU/title workloads. It did NOT approve this task as complete.

Corrections made afterwards:

* Common pair bound-read now emits a real RAW memory dependency before dynamic rendering; complete conservative readers remain in the WAR aggregate.
* Writable storage-buffer snapshots use the inherited compute contract's conservative StorageReadWrite admission; the exposure event separately reports its proven16B write-only shader data access. Read-only scalar loads select UniformRead or StorageRead from actual reflected descriptor type. Buffers now support UNIFORM_BUFFER as well as storage/transfer.
* Feedback storage is DEVICE_LOCAL; initialization is actual vkCmdFillBuffer for both pair slots plus vkCmdUpdateBuffer for the four-ones override, retained before encoding. Initialization in another recording requires actual FrameCommands Pending/Retired recognition, never an arbitrary frame counter.
* Publication withdrawal invalidates later owner snapshot/record acquisition via shared AtomicBool while retaining storage for escaped/recorded references. Rebuild uses strictly increasing generation/device epoch rather than only rejecting the immediately previous key.
* Callback serials are consumed even on a native classification/generation refusal. Known active native owner without classification refuses; another owner remains separate. Exposure toggle has a byte API so parent cannot accidentally rewrite neighbouring bytes with a dword RMW.
* Preserve-persistent rebuild refuses after shutdown instead of reporting successful preservation of an absent bank.
* PostFrame retention includes staging, working/selected/secondary/HDR targets, scratch, constants, inherited bindings, temporal/exposure state, input owners and ring slices.
* TargetRef descriptor binding is explicitly named descriptor_binding, not an attachment-selection/initialization service.
* Unknown or unjoined folded exposure resource paths refuse rather than passing through a potentially untracked pair reference.
* Explicit recipe18 remains mode-independent. Automatic native5 is refused until the native policy maps it to6; no PSSR17.
* Automatic exposure requires the actual frame's bank+28 summary publication and checks its view/extent/format. The inherited compute admission still requires its exact owner initialization/dependency proof.
* Reset mutation now updates the copied input byte and constantA+64, returns the owner+A0 value, and preserves distinct+68/persistent lanes. This is only the proven reset subproducer, not the unfinished full constants producer.

Review point about deferring original normal-tail sequence/BED2284 until queue acceptance was NOT adopted as a new engine timing rule: lifecycle_evidence/SEAM.md:143 and the original encoding-tail evidence require CPU publication after the actual operation is encoded, not at queue submission or GPU completion. The returned EventReceipt is explicitly encoded, never completion; the integration owner must manage accepted-prefix/suffix-abort transactions without treating an encoded receipt as GPU initialization. The full normal temporal recorder is absent, so its normal_tail helper is not installed or invoked here.

Remaining limitations are not hidden by these corrections: B-TEMPORAL-ACCESS, full temporal/nested/input/constant producers, real temporal initialization/resource joins and chain/installer integration remain incomplete (FRONTIERS.md). TemporalBank.initialized_owner is lifetime retention only, NOT an initialized-range proof. Complete exposure-bank resources outside the feedback subset stay with the supplied actual luminance owner. No post-correction independent approval or GPU/driver acceptance is claimed. Final private library/test-target compilation is recorded in verification.json; authored regressions were not executed.
