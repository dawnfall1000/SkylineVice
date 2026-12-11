# Independent static review

Reviewer: Reviewer-Codex `sa-0-589b7e40`, read-only against runtime `984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2`, retail ELF/decompiles and draft document tables. No tests/build/GPU/title/DB work.

## Findings and disposition

- **P1 temporal override polarity/range:** PO-12 draft had B3D2128==0/mode==2. Corrected source row and authoritative join to `!E3BDD41 && B3D2128!=0`, relevant branches unsigned mode>=2. Original stock selection remains separate from native 5→6 policy.
- **P1 conflicting proxy packing:** omitted stale lighting-joins proxy row from authoritative join. ELF-qualified proxy record in lighting-worklist-cut is the authority. Corrected depth-bin formula to float32 reciprocal-then-multiply, not mathematically equivalent direct division.
- **P1 output endpoint overclaims:** corrected selected-output image-copy attribution to a four-byte BF0BFB0 descriptor-index payload. No native index ABI invented. Kept final tuple/destination routing branch-qualified; 0113D213 samples v205, 0113D9D4 passes v205 as destination. 0384CA4B skips one gated draw but retains helper operations, not a proved no-work arm.
- **P2 existing output owners:** documented REGULAR_TARGETS adoption in R:startup_output.rs:3395–3412, actual primary lease in abi/startup_arena_regular_composition.rs:254–268 and LOAD/STORE in startup_composition.rs:950–954. No new overlay allocation/registry proposed. HDR/secondary arms remain separate unresolved inputs.
- **P2 callback arg5:** inspected ELF 053084E0–05308572 directly. r8b==0 skips explicit PrepareSelectedRenderTargets(ctx,255,0,0) tail call. This does not prove initialized pixels or a Vulkan load operation.
- **P2 temporal copy publication:** vslot13 exports seven qwords itself; vslot16 performs history→output work and its caller copies the seven-qword result. Corrected narrative. Exact history rotation callsite and exposure feedback lifecycle remain open.

Reviewer concluded this is a useful **partial static handoff**, not a complete dispatch-ready lighting/post renderer contract. That qualification is retained in README/validation.json. Schema/data checks and review are not shader parity, installed recording or first-world evidence. Required-output refusals remain unchanged.

Disposition above records the parent author's targeted corrections; the reviewer follow-up outcome, if present, is recorded separately below. No blanket second full review or runtime verification is claimed.
