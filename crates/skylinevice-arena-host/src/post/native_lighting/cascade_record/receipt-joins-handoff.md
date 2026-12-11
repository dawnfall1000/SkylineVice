# Shadow receipt joins — t_d4a8fc0f

Baseline: review delivery `5822727410b2f5d836c674cd158f0d7140cf2d81`, whose implementation parent is `3521dd4e`. Scope is `cascade_record.rs`, `cascade_record/**`, and `shadow_arguments.rs`. No integration, scheduler, RT, native_post, geometry, installer, main-tree or shared wk-r57 edits. This is a corrective implementation handoff, **not full T2 approval**.

## Clear / classification

`PreparedInitialization::prepare(frame, owner, pass)` retains the actual selected `ClassifierKernel` and the parent's frozen source `FrameIdentity`. Both the prepared initialization and `ArgumentsInitialized` expose `frame()` / `kernel()`.

`PreparedClassification` retains `ClassificationSelection`, exposes `selection()`, and simulates its actual `clear_kernel()` rather than always Raster. `preflight_initialization(&PreparedInitialization)` checks source frame, clear branch and allocation Arc before commands. `preflight_initialized(&ArgumentsInitialized)` repeats those checks when consuming the actual clear receipt, before retention, owner-state claim or dispatch. `record()` calls it internally. `ArgumentWrites` independently refuses mismatched clear/reduction branches.

**Integration sibling t_64710f38:** compare the prepared pair during complete-plan admission, not only at the Classify hook. Join their selection to the frozen title selection; do not confuse global scene RT with the independent RT-laser gate. Initialization frame is deliberately supplied from that frozen parent selection: the clear shader has no separate source-frame acquisition. No new frame snapshot/registry is invented here.

## Directional source

`PreparedDirectional::prepare` arguments now begin `(frame, pass, slot0_present, aux_mode, selected_slot_present, ray_path, source_kind, source_access, source, destination, sampled_destination, output_publication)`.

- `ray_path` is `RayPath::BaseBvh4` or `TrinityBvh8`; `OffByTitle` is rejected.
- `source_access: &record::Access` must validate against `frame` and match the actual USER2+0x30 sampled use by image/view, content generation, dimensions, range and owner Arc. Thus the retained source frame is backed by the actual source publication, not just independent caller flags.
- Slot0/aux mode still choose copy versus finalizer independently of the selected source slot.
- Getters: `frame()`, `ray_path()`, `source_kind()`.
- `preflight_selection(frame, ray_path, source_kind)` joins the owner to the frozen source selection. The sibling must invoke it during whole-plan admission. This is a scene-ray path, not an RT-laser fallback.

## Selected processing reservation API

Exports from `cascade_record`:

```rust
ProcessingSite { source_va: NonZeroU64, invocation: u32 }
PreparedProcessing::prepare(pass, frame, site, &recording, queue_family)
PreparedProcessing::{frame, site, program, outputs, preflight_selection}
ProcessingOutput { image: ImageInput, written: Arc<WrittenDependency>, path: ResourcePath }
ProcessingOutput::input(consumer_path, sampled_alias) -> Result<InputUse>
unsafe record_processing_outputs(prepared, &mut recording, image_base, queue_family)
    -> Result<ProcessingResult> // { outputs, commands }
WrittenDependency::require_image(&recording, frame, &image, queue_family)
```

Prepare actual processing passes in original selected order. A `PreparedProcessing` wraps the already-selected original CS131..136; it does not transform a shader or allocate images. Every reflected writable path must have an actual storage-image write use. Writable-buffer frontiers are refused rather than silently omitted. Distinct overlapping writable ranges on one VkImage cannot receive independent publications.

Preparation reserves fresh content publications over the exact existing output images, retaining source frame, exact command key **and command buffer segment**, selected source site/invocation, shader ordinal, writer ResourcePath, image/backing, subresource range, publication and owner lease. The source frame/site are supplied by the parent's frozen selected plan, not inferred from a renderer TLS context. The sibling must call `preflight_selection` against that plan; same frame-generation alone is insufficient across `submit_prefix` segments.

`outputs()` is available **before** dispatch for downstream preparation. For each desired sampled view, clone the coherent alias from the same existing owner, set its content publication to the reserved output's `image.publication`, and call `output.input(path, alias)`. That helper requires the exact backing/image, publication, range and owner Arc; it never broadens the written range. It returns an InputUse carrying the **same Arc**, not a forged unsafe `after_write`. Ordinary binding preparation uses that InputUse and its actual view lease. A mutable consumer may likewise clone the exact Arc into its normal InputUse.

Pending reservations are admission only. `require()` / `require_image()` and retirement refuse them while unfulfilled. All actual writer checks precede recording. Fulfillment is private and occurs only after the actual selected dispatch returns successfully. Failure/drop before that point leaves every output unproduced; an aborted or unknown generation cannot prove retirement. A metadata-only unit fixture exercises private fulfillment but makes no GPU execution claim. Later consumers still use the real tracker transitions/barriers and same-segment-or-real-retirement checks; a lease or content ID is not a memory barrier. Existing synchronization mechanisms are unchanged (see `vulkan-reference.md` and `../contracts/vulkan-reference.md`).

**Required sibling edit:** change `Operation::Processing` from `PreparedCompute` to `PreparedProcessing`, use `record_processing_outputs`, retain its returned output leases/dependencies, and include them in pending-output / accepted-output / abort / retirement ownership. Whole-plan joins must occur before mutation or commands. The old count-only `record_processing` symbol remains solely to keep this scope independently compilable against the unmodified sibling; it now fails **before any command**, rather than recording undiscoverable outputs. It is not a supported successful path and must not remain in final integration.

`ShadowResult.written` is now `Arc<WrittenDependency>` and `companion_written` is `Option<Arc<WrittenDependency>>`. Existing actual reveal/directional writes are wrapped once; consumers clone the actual receipt instead of unsafe re-minting. Their original image producers, 800-byte / 25x32 argument storage, 18 consumers and original shader transforms remain unchanged.

## Compile evidence and parent execution

Private target: `D:/SkylineVice/.worktrees/t_d4a8fc0f/target/private-shadow`. Final commands all exit 0:

```sh
export CARGO_TARGET_DIR='D:/SkylineVice/.worktrees/t_d4a8fc0f/target/private-shadow'
export CARGO_BUILD_JOBS=4 CMAKE_POLICY_VERSION_MINIMUM=3.5
cargo check -p skylinevice-arena-host --lib --tests
cargo build -p skylinevice-arena-host --lib
cargo test -p skylinevice-arena-host --lib --no-run --message-format=json
```

No test executable was run, even with `--list`; no GPU/window/audio/title/helper/original-shader fixture execution. Nine new normal CPU regressions are compiled; their names are statically present in the emitted executable. Exact filters, artifact hashes and logs are in `receipt-joins-verification.json`. Parent executes them after integration, for example `cargo test -p skylinevice-arena-host --lib shadow_processing_ -- --nocapture`, plus the exact clear and directional filters listed there. Assert nonzero selected test counts; compile/link is not behavioral validation.

Independent read-only Reviewer-Claude approved the scoped implementation with no blockers. Follow-up review nits were tightened locally: overlapping output ranges are refused, generic record-time identity validation no longer pretends to compare a reservation frame against itself, mismatched reductions report WrongOrder, and scene13 keeps its existing actual-segment-at-fulfillment behavior. The final delta was recompiled/linked; no second post-nit independent approval is claimed.

## Root-owned frontier

The source-off prepass scene-mask2 call `sub_8212500` remains an **unproved effect frontier**, not evidence of no GPU work. Root t_8f8a6199 was notified. Do not invent an owner, force a gate off or claim no-work from this branch. Scheduler source placement, service-range consumption, zero-light existing numerical-owner handling and full source-selected integration remain with t_64710f38 / the existing root lane.
