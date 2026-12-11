# Read-only review receipt

## First pass: Reviewer-Claude

Confirmed argument polarity, record+18 versus+38 decoding, scalar-versus-DS selection, qword/dword table widths, native shape/table120 join, one-based stage ordinal, samplerless helper, coverage recipe and explicitly narrowed +0/positive-normal<=1 source-domain contract. No blocking factual/safety error found in these points.

Two Medium omissions were reported and then personally closed by the task owner:

1. Original post-copy toolkit suffix had not been accounted for. The owner traced the selected **keyed** destination creator: descriptor+0B=0 -> InitializeTargetResourceRegistryEntry copy -> 00256670 third size0 -> 01BCCD55 packed size gate0 -> 0026C0CC excludes toolkit call. No unproved generic 'metadata only' equivalence is used.
2. Original dispatch-enable bit had not been pinned. The owner decoded the actual stage120 header-relative specials field: +28 value38 -> header60; modifier at70=21h, bit0 set. Existing AgcCreateShader relocates this field and leaves modifier unchanged.

Low issues corrected: selected assembly extended through0384B602; nine queued names added and all code sites checked against retained instruction starts; actual store-tail raw words retained in isa-tail.json and opcode expression corrected to the independently checked decoder bitfields. Source kind0 wording limited to what the original actually tests.

## Targeted follow-up: independent Reviewer-Claude

Read only the new gate/metadata subsection and corresponding targeted sources. Verdict: **confirmed, no contradictions**. Verified the keyed148h/1C8h path has flags20h clear/40h set, descriptor byte43 zero, helper third-size output0, actual packing mask and copy gate. Verified object+100 shader-header pointer, header-relative specials relocation, dispatch modifier21h and exact BE43 fifth-argument use.

Additional nonblocking observations recorded:
- Format28h is itself outside 00256670's metadata-enabled format set (14h/30h/37h/76h); the contract's descriptor-bit exclusion already suffices and does not rely on that extra observation.
- 03FD1448 executes on both creator arms before the unequal arm's10h overwrite; wording clarified.
- BFD3..BFED is the second same-modifier dispatch in the general multi-mip loop. The selected records contain one mip, so BE43 is the selected dispatch and the later loop is not entered.

Limits: original stage payload remains private in target, recoverable from the pinned ELF through recover.py/parse_embedded.py; the artifact retains the hashes/header numeric join rather than redistributing the stage carrier. Reviews did not execute title/shaders, inspect hardware, or provide the parent runtime source-content/domain/publication receipts. No files/DBs were edited by reviewers and no tests/build/GPU/title were run by them. This is a static contract review, not runtime acceptance.
