# Independent static review and corrections

Reviewer: `Reviewer-Claude` (opposite model family to the author), read-only.
It compared the contracts with PT_LOAD-mapped original ELF, shared pseudoc and
selected ISA. No build/test/GPU/title execution was requested or performed.

Confirmed: +0x30 resource word versus numeric+0x34; CS124's masked resource
query/five samples; CPU sort SysV aggregate and15 unordered-aware branches;
800-byte/25-slot argument allocation, CS121/122 XYZ writes, CS127 local25x1x1;
18 reveal outputs, PPPC9–17 plane reads, checkerboard/list-store differences;
async-finalizer technique+4/+5 and8x4 grid.

Corrections applied after review and personally rechecked against the original:

1. **High-byte quantization is independent of resource presence.** Actual
   float branches00C9108E/92 and00C9109C/A0 (and corresponding4C/60 branches)
   replace the earlier decompiler-derived rule. Neutral scalar names in N1,
   exact exceptional-input recipe and `packed-lanes.tsv` now reflect this.
2. Async selected-source-null binds the actual optional-context fallback
   (`0E769EE8`), not an unconditional RT-intermediate requirement. Distinguish
   slot0's variation gate from the selected slot's source/fallback decision.
3. N1 cannot be published to the shared light root based on only local pipeline
   compatibility. Complete actually bound-consumer admission is mandatory;
   otherwise only a checked recorder-private slice can be bound. Unknown required
   consumers remain unadmitted, not exposed to changed numeric lanes.
4. Resource2's selection can originate from32-byte or16-byte descriptor heaps;
   retain an actual typed native owner, not a sampled-image assumption. Preserve
   its game TLS flag input explicitly; do not make a renderer TLS object.
5. Static samplers come from shader immediates. Added constructor's auxiliary
   buffer/aliases and the clear's25×8 counter writes; clarified list-load versus
   store PCs and exact reverse-walk insertion order for unstable sort ties.
6. Admission, name queue, explicit capability frontiers and final verification
   are included. No unsupported source feature was relabeled implemented.

The corrections were validated by the author's final static checks and interface
compile. There was **no second independent post-correction approval**; managed
worker sessions did not support resuming that reviewer. This receipt is not a
runtime or GPU-parity verdict, nor overall lighting implementation acceptance.
