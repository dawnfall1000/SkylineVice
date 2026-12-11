# Independent static review and corrections

Reviewer: Reviewer-Claude (opposite model family to Codex author), delegation `sa-0-e80a22e2`. Read-only review of README/blur/output-routing/exposure joins against original ELF jump tables and decoded blur/outer bodies. No builds/tests/GPU/title. Review returned oneP1 and fiveP2 corrections; no full GPU/interface approval was claimed.

Applied and checked against the actual instructions:
- P1: kernel3 is horizontal-only, kernel4 vertical-only; both drawD withoutP (062A27FF/2805/2931/294C).
- P2: kernel5 RGBA alternative uses configFamily1 on both draws, not2; original alternative blend state is not restored by that separable branch.
- P2: pyramid analysis always takes default sample(G?:A), ignoringC. writeBack copy retains its separate G/C/A selection.
- P2: final synthesis iteration inherits semanticACE3726D(owner+1AC). first0/end1 masked-pyramid case has no in-call producer. AddedB-BLUR-MASK rather than inventing a default. Additional author read of PS44 lowered operations confirms USER0+20 sample occurs before masked-result selection.
- P2: zero-analysis/nonzero-synthesis concern is closed: the two loop guards compare the same signed low dwords;64B tail is initialized whenever synthesis executes. Finite normalized strength yields end<=5 from x*16 orlog2(x)+5.
- P2: final dithering requires HDR byteE7BBBB4==0, not merely a generic SDRlabel.

Other corrected inventory issues: archive member identity is now explicit, postfx_footage is included from the init member, EntityMask frombase;0 NOT_ANALYZED stage links. Missing reflection after lowering failure is labelledUNKNOWN-lowering-failed, never no-access. Counts updated to522/341/181; original333-stage checkpoint is superseded.

Review limits: reviewer did not audit every final normalization row or interface.md; native resource/lifetime/API implementation has not received approval merely from this static review. Full chain integration/review remains with pre-created downstream cards. Any final targeted review findings are recorded in verification.json/receipt rather than implied by this review's scope.
