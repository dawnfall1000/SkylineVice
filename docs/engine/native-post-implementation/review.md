# Independent review record

Scope: new native_post compute/history/tuple infrastructure, not installed title output.
Both reviewers were read-only and ran no tests, builds, GPU or title.

## First Codex review: reject

- Writable image metadata insufficient to claim write-only: partial-mask stores can lower to image reads.
- Image layout transitions could turn uninitialized mips into apparent valid tracker state and mutate it before later failure.
- Buffer allocation/usage, actual view type/sample count and sampler-image compatibility facts absent.
- Blur alias-C suppression by Boolean contradicted stock source selection.
- Buffer hazards incorrectly reset at submission; frame counters were weaker than full frame identity.
- Reconstructed history instances reused generation counters.
- Retained resources could outlive the last device owner in the wrong field-drop order.
- Overflow boundary and nested-anyhow diagnostic assertions incorrect.

Corrected through owner facts/proofs, full keys, conservative/actual SPIR-V read classification,
no image access-state mutation, explicit initialization/ordering, generation instance identity,
automatic C alias selection, lease drop order and authored regression corrections.

## Second Codex review: still reject integration/partial sign-off

P1 findings:
1. A chronologically latest writer was insufficient for disjoint historical writes.
2. Backing-image usage did not prove effective view usage; storage component mapping unvalidated.
3. Whole-frame rollback lost accepted-prefix state because submit_prefix preserves the frame key.

Parent's subsequent corrections:
1. BufferHistory.writers is explicitly the union of ALL outstanding writer scopes. Proposed writes
   preserve that union, including disjoint sources. New regression combines TRANSFER_WRITE and
   SHADER_STORAGE_WRITE before a later uniform read. Owner attestation must include all such writes.
2. ImageFacts includes exact effective view_usage and component mapping. Usage restriction is
   checked separately from backing usage; storage mapping requires all IDENTITY components.
   New admission tests cover sampled-only view over storage backing and nonidentity swizzle.
3. Attestation invariants explicitly require command-segment dependency provenance, immediate
   commit of accepted prefixes, preservation on suffix abort, and rollback of only unsubmitted
   suffix state. No producer presently mints these proofs; no claim that frame keys alone suffice.

P2 findings:
- Conservative SPIR-V resource-use scan can mistake a literal equal to an ID for an extra read.
  This remains a known false-refusal frontier; it does not justify omitting actual masked reads.
- tracked_runs can drain deferred image removals. Documentation/test names were narrowed to
  no new access-state transition/creation; no globally side-effect-free registry assertion remains.

Final targeted P1 edits compiled with the full host library and test targets. They have **not**
received a third independent approval. No selected producer/recorder installation or GPU acceptance.
The task remains blocked rather than treating this review record as completion.
