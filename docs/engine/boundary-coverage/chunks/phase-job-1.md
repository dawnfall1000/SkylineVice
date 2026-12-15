# Phase-job-1 boundary coverage

Static inventory: 38 entries, 127 edges. Candidate native actions: cpu-replay=1, existing-owner=2, new-owner=35. No row is claimed covered inside. No build, test, title boot or database write.

**Dispatch status: partial.** Row and edge coverage is complete; exact title-visible indirect writes, reachability gates, and implementation readiness are not. Treat the new-owner rows as diagnosis leads, not instructions to install a hook. [R] is read evidence; [I] is inferred or not yet proved. A direct xref is not a runtime observation.

## Priority findings

- City91 supersedes the proposed `002CE17F` cut for `002CDFE0`. The tagged CPU dispatcher reads a float after the `89597F62` lookup and indexes the state ID table. The direct branch and the weak-call return at `002CE6FD` both enter `002CE17F`. The converted TLS helper at `0F63F8D3` rejoins at `002CE188`. The load at `002CE194` reads the scoped thread block at TLS minus 0x28. On a changed ID the title writes the word at +0x12228 and ORs 0x20 at +0x123B2, then rejoins `002CE21A`. These are BLEND_STATE_ID and bit 21 of DIRTY_MASK_2 in sv-frame thread_render_state.rs. Both are engine fields in renderer-boundary/fields.tsv.
- The stock-ok rule checks both converted images over [002CDFE0,002CE7A2) and the entire 46-byte TLS helper. It covers the 63 direct edges into the dispatcher. Indirect delegate targets, availability of a live thread scope and consumption of dirty state by a draw remain separate checks. No extra hook is installed.
- `018E4F80` has four installed patches, including a refusal at `018E52A6`; it still needs the ordered UI HDR composite. Static parent `0113C130 -> 031B6BA0` is present.
- `0131FD30` has four installed patches but still loads the context. The pseudo-C dump failed, so assembly store inventory is evidence, not a replacement specification.
- `01203FF0` is statically linked from three frame roots through `01A1E520`; it writes title-visible constants/masks, so a no-op tail is incorrect.
- `0654C590 -> 011DF080`, `0654D070 -> 0164B890/0164CC00` and `06F684C0 -> 0131FD30/00219B00` are direct stock edges from named startup/hair callbacks; actual registration gates and outer installed arms still matter.
- None of the direct chunk callers matched the job table. Some upstream routes are excluded by installed arms or the native dispatcher (see per-caller TSV). An unresolved caller is not assumed to be skipped.

## Proposed disjoint worker groups (after the listed static gaps close)

Each group owns the uniquely suffixed installer and Rust module shown in TSV; the integrator owns shared registration/export lists. Reuse existing APIs instead of forking them. Do not assign unresolved items to implementation workers.

- **constants**: 002C7050, 00B6ABD0, 0164BE20, 013363E0, 016478C0, 0164CC00, 0164B890, 0260C740, 01203FF0, 026014B0, 011FF620, 02601140, 0260E610, 02606350, 013603F0, 0120EC70, 011E47F0, 02557720, 01649DC0, 01648150, 0091D500, 011DF080, 02603D00.
- **callbacks**: 002CDFE0.
- **geometry**: 002FBA00, 00331EB0.
- **viewport**: 0196DC80, 0197B560, 01970AE0, 0196EFE0, 0197DD10, 026092C0.
- **transfer**: 013444E0, 024451E0, 0131FD30.
- **ui**: 018E4F80.
- **access**: 011FC9A0, 00219B00.

## Static facts needed to close the open questions

- **Reachability:** resolve each unproven parent through vtable/record relocations and registration gates; recover actual ELF starts for gap callers, then compare intervening staged arm transitions. A direct parent-address match does not prove a live conditional branch.
- **Constants:** resolve each indexed store base to title pool vs private renderer backing and each stock dirty-mask test/merge to native lane, including bank selection and byte extent. Verify actual S3 semantic IDs and reader use from native renderer/frame constant descriptors; `native_rotating_rows::mark_native_frame` and `native_renderer_context::publish_on_services` are reuse leads, not drop-in substitutes.
- **Callbacks:** follow 002CE6F8 back to the shared effect-field block and inventory the forwarded targets by relocation. Keep stock sampler/list mutation, tags, and stack-canary rejoin.
- **Geometry:** resolve 00331EB0 boolean reader paths, TLS state and meshlet fallback transitive stores; identify if the 084E09xx caller is truly teardown and whether 084E0B62 has the same argument semantics as draw sites. Validate against native_geometry/model_items.rs rather than assuming it covers all callers.
- **Access:** trace resource identity/producer for BF69200/BF69210/BF69550 and the 00219B00 child paths; link 0x81/0x83 to actual native graph accesses and confirm results are dead at chunk callers. No unconditional skip.
- **Viewport/transfers:** resolve branch-by-branch receiver and mapped-generation write bases, flush/retirement, and return liveness from ELF; 024451E0 has a bad-SP warning and 0131FD30 has no decompilation. For 026092C0, prove fallback width/height reaching definitions and preserve exact float operations before replacing the weak paths.
- **UI:** map the title-visible scheduler and bank writes against the selected output and post graph; a range arm or a focused refusal does not establish coverage.
- **Files:** root checkout has renderer-context.md; the same path does not exist in the integration checkout. The root design document was used with integration installers/Rust and root staged/stock binaries.
