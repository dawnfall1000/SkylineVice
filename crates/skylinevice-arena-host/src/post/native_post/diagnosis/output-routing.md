# Branch-qualified tuples and final destinations

All addresses are original ELF VAs. `S` below means the current scene/staging tuple, not a
constant global. Runtime selections are input data; no loading-state values are assumed.

## Identity vocabulary

- Scene tuple at outer RSP+2E0: `(A,B,C,D,E,F,G)` initially
  `(BF1A3A0,BF1A3A8,0,BF0F148,BF0F150,0,0)`.
- Staging tuple at outer RSP+280: a **different** seven-qword record.
- `view(x)` is the engine view identity; `backing(x)=[x+8]`; `sample(x)` is its actual native
  sampled view, acquired with that backing's coherent publication generation/lease.
- Main wrapper source is `G ?: A`; a sampled alias in C can override *sampling*, not wrapper
  dimensions/identity. Blur specifically samples `sample(G) ?: C ?: sample(A)`.
- `P(S)=(D,E,F,A,B,C,0)`; apply only where the corresponding selected producer publishes it.
- `selected` is E7BBB58[E7BB968], except the explicit HDR/transient/TLS override BF1A5B0.
- `working` BF0E1D0 has key12124323 and format18/1A. It is not `selected`, not the staging
  tuple, not the regular callback handoff owner, and not the independent overlay.
- `overlayOwner` AFAEDF8 is a40-byte CPU handoff owner; `owner+8` is a view; `view+8` backing.
  Ordinary create/adoption site05307B86 already belongs to startup_output/REGULAR_TARGETS.
- Secondary output array E7BBB68 differs from E7BBB58 and companion E7BBB60.

## Staging seed and alias rules

`0384C289..0384C377` selects `selected`; RSP+100 saves that **stable target identity**, independent
of later tuple swaps. RSP+160 saves companion E7BBB60[index]. Seed:
`(A,B,C,D,E,F,G)=(CD4E250,0,0,selected,0,0,0)`.
When render extent D6FABB0/B4 differs from output CD4E260/64, the R14 flag is1 and the seed's
B becomes BF1A620; D becomes CD26080; E becomes BF0F210. These are explicit assignments through
RCX=RSP+2A8 at `0384C35C..373`, **not** a new final primary selection. RSP+100 remains selected.
`0384C3AB` installs working override R12 into G. Resize flag is ANDed with the selected temporal
mode==1 before it is saved in RSP+A0 (`0384C399..3DE`). Keep the raw flag separate from mode policy.

HDR override predicate is exact equality HDR==1 and transient==1, plus non-null native-equivalent
HDR per-view context corresponding to original TLS-418. The arm at038584D7..851E substitutes
BF1A5B0 in the primary array lookup; it then uses the same companion lookup path. It does not
make BF1A5B0 an alias of all regular/HDR targets.

### Direct staging mutations

The complete original outer instruction inventory is in `outer-tuple-accesses.tsv` / raw CFG
receipt. Direct addresses alone are not all writers; the by-reference calls below also count.
Relevant direct P publications begin at:
`0384C9FB`, `0384D853`, `0384D908`, `03851BA6`, `03852917`, `03853468`, `03853572`.
The special sight publication at038524xx swaps triples but installs nonzero G at0385254C;
never replace it with P(S), which would erase that override. The initial tuple has distinct P
publications at03841647,03845865,038458D4 and03858B7A. Temporal publishes only56 bytes.

By-reference routes that affect this graph:
- BlurPyramid062B3420: outer0384074A/07B7 use scene tuple;0384D044/03852F7F use staging tuple.
  Raw mode1/2 selects the local-copy/HDR-copy path; other mode values run selected raw blur calls
  0..4 against the supplied tuple. Each0x110-byte layer is gated by ordered params+4>0; layer+2
  determines whether its result is accumulated/copied. Do not equate pyramid draw count to P count.
- Turbulent062BA480: outer0384D8CC/038534E4 pass staging tuple. Selected params byte0==1 path
  draws into D and publishes P after the draw; the absent path does not mutate it. The original
  scalar/float setup remains in its source body; do not infer an extra positive-float gate merely
  from the decompiler's unconsumed `vucomiss` display.
- BlurCopy062A0E40: reads supplied source tuple, draws to a separate destination tuple's selected
  wrapper; it does not itself publish P into the source. It must not be modeled as raw062A1300.
- Late raw0 blur03858C7F/03859A27 receives **scene tuple RSP+2E0**, not staging tuple RSP+280.

The raw CFG records the branch test/fallthrough edges for these sites. Reproduce the event sequence,
not “odd/even number of enabled effects”: the sight override, indirect writes, and non-P draws make
that shortcut wrong. Keep the final destination identity saved at RSP+100 throughout.

## Final normalization: scene result to stable selected destination

This closes the earlier “which image finally reaches E7BBB58?” structural frontier. It is an actual
late producer; successful tuple mutation alone is not an output write.

| Original branch | Source | Destination | Native operation |
|---|---|---|---|
| `03855EAB`, saved RSP+A0!=0 | staging G?:A backing | RSP+100 stable selected view; companionRSP+160 has a separate access declaration | Follows0385617D/61EF ->03856253 ->038563E1. Use postfx relative26 configB3D16E0; actual raster helper012DE6D0. This is the resize+mode1 arm, not universal HDR. |
| RSP+A0==0; owner vslot+60-adjusted dimensions >= CD4E260/64; G?:A==RSP+100 | already-selected image | same selected image | No extra self-copy; enters0385643F for independent depth/output-size adjustment. This is a true identity branch, not permission to skip preceding selected writers. |
| Same extent comparison; G?:A!=RSP+100 | staging G?:A backing | RSP+100 stable selected view | postfx relative25 linear copy, except source format18/destination1C with HDR byteE7BBBB4==0 selects relative32 dithering (`03855F9A..5FC5`); config atB3D1540+16*relative. `03856078 ->0385681B` performs the actual draw. |
| owner-adjusted dimensions smaller and active owner non-null | staging G?:A backing | RSP+100 | `03856085..03856602`: native TAA2 vslot8 resolve. Source registry converted to its default sampled view at062EA5A1. Relative5, or9 if owner+99==1, HDR==0, source format18, destination format1C. |
| Smaller dimensions but active owner null | no new writer on this arm | no fabricated output | Original skips to03856948. Parent cannot declare selected initialized from that skip; it must already have an actual writer/publication or report the selected missing producer. |
| `0385643F`: C042D18/CD74850 differs from D6FF360/364 | native TAA-selected adjusted depth/output route | BF0F0F0 | Separate menu/scale helper (`0385669E` binds BF0F0F0, then0197AF70 postfx relative26). It is not a reverse copy of the preceding selected-primary write. |
| per-view settings+11D64==1 after menu/scale handling | staging G?:A backing | BF0F0F0 | `038568B8..68E4`, postfx relative25/configB3D1518. Do not swap source/destination just because the config was reused. |

`012DE6D0`'s third argument is a **full-width destination view pointer**, not the pseudo-C's
`int a3`. It binds sampled source registry at semanticE2184FED, black fallback atD5B8A0FD,
then calls012DE850; that helper binds destination arg3 as colour and no depth. It invokes
0197AF70 with postfx, selectorA91CCDA and the selected relative pass;0197AF70 uploads distinct
96-byte and1392-byte CPU blocks, binds configuration and calls0197B3A0, which draws3 vertices
starting at3 using the actual engine position stream. Do not truncate pointers or omit that draw.

## Four bytes into BF0BFB0: exact proof

`0384BF6F..BF8B`: selected primary -> backing+8 -> default sampled descriptor+28 -> descriptor
storage+18. `BF8F` subtracts heap base E7911F8; `BF96` shifts right5; `BFA2` stores u32 on stack+D00.
`0384C029` addresses that stack word. The source copy record has kind1, pointer to it and
length4 at0384C063/67; destination kind0 names BF0BFB0 at0384C037/4B. `0384C07B` calls0026A900.
The preceding/following accesses to BF0BFB0 are153(write) and131(read), not access to image pixels.
Target creation02992DC0:35 uses count1,stride4,flags108h (264 is flags, **not bytes**). Creator02992E7B separately publishes
its **buffer** descriptor indexE76B398, shifted right4. Getter08CF62E0 exports that value.
Teardown064DAA70:6468..71 releases the buffer and nulls the cell. No image-copy continuation is
hidden in these four bytes. A native semantic target publication replaces this console half;
its consumer retains the selected image/view lease instead of reading a synthesized descriptor.
The getter/script consumer's external lifetime is not proved by the buffer's sole teardown xref.

The actual nearby rectangle helper064A9C80 instead directly samples its **arg2** into **arg1**,
with im/blit_draw hashAFFD2FC6, init-member VS4/PS10. Its source is not inferred from BF0BFB0.

## Callback/UI source versus destination

After mode5 post returns, UI source selection is independent:
- source policy5B8!=1 -> no v110;
- no-secondary/no-transient + admission4 + AFAEDF8 non-null -> v110=owner+8, stamp+20=epoch+3;
- alternate bit-mode -> E7BBB68[index], or transient5C0 policy arm;
- actual source-override low byte ->053085A0; else use v110, falling back064AA3C0(0).
Preserve the caller's actual override variable; do not recompute it from HDR without following its
producer. The callback separately snapshots HDR before post (v208, propagated as v116).

| Callback branch after UI | Call | v205 role | Destination/consumer |
|---|---|---|---|
| !snapshottedHDR or secondary; v110 non-null; !secondary | `0113D213 Composite(v205,0)` | **sampled source** | primary E7BBB58[index], or actual HDR/transient/TLS override inside02F5F0C0 |
| snapshottedHDR and !secondary | `0113D9D4 Composite(05308BB0(),v205)` | **explicit destination** | source comes from05308BB0's source-policy/owner/alternate selection; then v205 is sampled by064FDA40(1,v205,0) |
| secondary and/or v110 absent, other predicates | no ordinary overlay composite in that arm | branch-dependent | Preserve separate display/footage owner; do not force a primary composite. |

The ordinary compositor uses premultiplied ONE/ONE_MINUS_SRC_ALPHA and LOAD/STORE on the existing
primary lease. Its world destination must already contain the selected post result; UI source must
contain actual UI writes and initialized untouched coverage. In mode5,053084E0(arg5=0) skips the
PrepareSelectedRenderTargets tail, not proof of a clear. Carry initialization from the real UI
producer/adopted target. In nonmode5, the callback has explicit clear+UI writes. Neither is permission
to render world geometry into overlayOwner or allocate a second compositor/registry.

Check aliasing by backing generation and overlapping subresource range, not engine pointer inequality.
When source and destination overlap, use only a proved native owner route; a framebuffer LOAD does
not legalize sampling the same image as an attachment without the relevant feature/contract.
