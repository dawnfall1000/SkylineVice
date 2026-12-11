# Independent bounded review and dispositions

Reviewer: opposite-family Reviewer-Claude, delegated read-only review of original ASM/ISA, sealed owner source and emitted TSV. No test/build/GPU/title/DB writes. Original constants checked directly:09C7BE20=80000000 (sign mask),09C7B784=3F000000 (0.5).

Verified: both prefix numerical modes, ADD/MUL/HADD/FMA order, shuffle/store13-word output, TableA binder and selector capture, row initialization coverage, P pool stride/matrix arithmetic and actual scalar shader footprints. Programmatic receipt count206 /16 unique paths; both sources mandatory in all20+20 main variants. No P1 findings.

P2 corrected in authoritative README:
1. TableA prefix and P have independent gates. Removed wording that could make TableA inherit P's C+716/context gate. Prefix requires nonnull C/requested activation/callback published; P requires logical primary activation and mode716==1. Both can preserve independent last-binder sources. Updated implementation-card comment with this correction.
2. Existing native P recipe covers C+716==1, not the040A7040 alternate producer. Stated unsupported alternate route explicitly and required actual prior P publication or refusal, never calling a removed stock renderer helper. No alternate-P support claimed.

Minor corrections: exact P pointer/length stores0196ACC9/ACD1; exact class0 registration operands065474B7/0654E18F; dirty-bit broadcast and skip-path dirty consumption stated. Collector derives44 variant count from actual receipt instead of a hardcoded claim. Original-read collector now excludes CS2641's initial USER0 descriptor load before local s0 pointer is assigned, and authoritative scalar footprint intervals preserve the unread A+64 gap.

Reviewer limit concerning primary-vs-async context resolved by original normal function:062EAEB9 loads R12 from guestTLS[-28],062EC638 passes R12 to dispatch0920B80 at062EC649. Thus reuse primary logical/gfx P binding; CS stage alone does not select independent async[-3F0] state. Retained normal.asm at0764a16e supplies exact bytes; no runtime claim.

Review did not approve implementation, final shader-v3 emission, normal title rendering or GPU lifetime integration. The adapter implementation and parent recorder integration remain separate gated tasks. No post-correction second independent approval claimed.
