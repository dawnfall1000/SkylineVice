# Scaleform native draw path: stock-guard audit

Repo read: `D:/SkylineVice-wt/integ`, branch `integ/r267`, HEAD `31bff76a` (r302 sfnosampler). The tree moved
during the audit (r302 landed); every line number below is HEAD. Nothing was built, run or edited.
Tags: **[code]** read from code, **[inf]** inferred. The skill file `skylinevice-stock-guard-audit/SKILL.md` does not exist on this machine.

Files: `refusals.tsv` (R01..R70), `techniques.tsv` (942 rows, 15 Scaleform effects).

## Technique table: what is and is not known

* [code] The mounted FXDB (`target/ps5-fxdb-mounted-input.bin`) carries, after each effect name, the technique names in order. The
  order reproduces every ordinal the repo has proven: base t16 `SF_TexTGCxformEAlphaDither`, t24 `SF_TexTGCxformAcEAlpha`, t32
  `SF_VertexEAlpha`; base2 t24 `SF_BatchVertexEAlpha`, t32 `SF_BatchVertexCxformEAlpha`. [inf] I extended that order to all effects
  (`techniques.tsv` ordinal column). That gives: base t5 = `SF_TexTGEAlpha`, base t6 = `SF_TexTGEAlphaDither`, depth_based t6 =
  `SF_TexTGCxformEAlphaDepthOccluded`, depth_based t67 = `SF_BatchVertexCxformEAlphaDepthStencilOccluded`, base t67 =
  `SF_TexTGTexTGCxformEAlphaMulGradientMask`.
* [code] Per-technique **B/F slot counts, value dwords and bindings are not checked in anywhere** (no census under tools/ or docs/). The
  columns `b_images_expected`/`sampler_expected` are derived from the technique name (Dither / GradientMask / DepthOccluded add one
  image) and are [inf]. Only these are [code]: base t16/t32/t24, base2 t24/t32 (F-only, F slots, `require_complete` passes: test
  `every_menu_selector_resolves_and_plans_from_the_engine_chain`, sf_hal_draw_tests.rs:727-773), the technique-6 test fixture
  (two B slots 318 dword 2 / 319 dword 6, one sampler dword; null_texture.rs:431) and the depth-based fixture (B 342 / 343, texel fetch,
  null_texture.rs:475, r302).
* Per-technique reflection needs the lowerer. Command the orchestrator would run (not run here; the loop test does not exist yet, one
  test `for effect in scaleform*, for technique, for variation` that does what the existing test does at sf_hal_draw_tests.rs:750-765:
  `startup_native_pass_slots::link_graphics_pass` -> `PassUserData::from_link_bytes` -> `SvRoute::from_pass` -> `binder::plan`, and prints
  `slots`, `plan.bindings`, `plan.value_dwords`, `plan.owner_claims`, `PassStages`):
  `SKYLINEVICE_UI_FIXTURE_FXDB=D:/SkylineVice/target/ps5-fxdb-mounted-input.bin cargo test -p skylinevice-arena-host --lib <new test> -- --nocapture`
  (the shipped test for the three menu selectors: `... --lib every_menu_selector_resolves_and_plans_from_the_engine_chain -- --nocapture`;
  it also needs `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`).
* Not derivable statically: which techniques are drawn from type-2 (instanced) batches; which passes have FRAGMENT/VERTEX scalar dwords.

## Ranked generalisations

### G1. Serve every nonempty flush through `01A1FFA0`; delete the route gates (R63-R67)
* Stock facts [code]: `005126D0 FlushRetailScaleformOrderedRing` is called from four sites: 0050E67A (BeginScene tail, pseudoc 0050E380.c:54),
  00511EE3 (EndDisplay, 00511EA0.c:78), 00513490 (00512B40.c:804) and 00513832 (00512B40.c:938). All reach `01A1FFA0` at 005128DD.
* Native state [code]: only 00513490 (and 0050E67A, which falls to "stock") runs through the hal_draw cuts.
  `build_viewport_draw_frontier` (attach_ps5_ui_context.py:703-755) sends 00511EE3 to `skylinevice_ordered_sf_end_draw`
  (startup_sf_end_flush.rs:169-235), which `bail!`s on every nonempty range with a message that says the material/affine/mesh handoff is
  missing - untrue since r78 (`draw_chain` walks to the ordered parent for "viewport and other batch flushes",
  child_material.rs:225-267). 00513832 goes to `_admit_no_work_draw` (:669-700) which UD2s unless the range is empty, with identity checks
  on HAL vptr slot +118, `rdi==rbx`, node shape and cache pointer. `EndFlush::inspect` (end_flush.rs:48-140) additionally refuses queue
  shape: `pending <= 4096`, prepare vtable identity, "alternate draw method", "requires batch watermark repair", `[HAL+FD0]==HAL`.
  These are caller/vtable/count gates, the exact class the rule forbids.
* Native change: in `build_viewport_draw_frontier` drop the `end_flush` and `parent` arms (both fall to the `stock` label that already
  exists); in `arm_end` call `EndFlush::inspect` only to log, never `?`; delete the final `bail!` of `skylinevice_ordered_sf_end_draw`
  (keep the empty/no-work early returns or delete the hook). The stock CPU iterator, retirement and pool code then run and each draw hits
  op 0..5 of hal_draw. Removes R63-R67.

### G2. Pass slots resolve from a persistent per-thread B-slot table, not the since-last-submit window (R43, R33, R51, R52)
* Stock facts [code]: `01A22D20` publishes record to `ctx+0x40+8*slot` and zeroes it when no record (01A22D20.c:331-335, 346-350); that table
  persists until overwritten. A `01A22D20` call is not repeated per draw for every slot (fill bind is, 01A1FFA0.c:771; the manager
  provider / typed-surface callers are not).
* Native state [code]: `null_texture::take()` (hal_draw.rs:396) consumes binds since the previous submit; `select()` refuses a pass slot
  named by no bind (null_texture.rs:184). A Cleared slot becomes "no arm", then `native_draw` bails at :765 (`slot.table == Table::F`);
  all-cleared bails at :614/:669/null_texture.rs:345.
* Native change: one thread-local `slot -> {Record(record) | Cleared}` updated by every guard B/C report (`plane_event`), last wins,
  never cleared by a submit. `select()` resolves each B slot of the pass from it (the bind window stays for logging/wrapper). For
  `Cleared`/never bound B slots write a 1x1 zero sampled image (or `nullDescriptor`) into the descriptor and draw; stock leaves the T#
  null so the shader reads zero. Removes the refusals at null_texture.rs:184, hal_draw.rs:765 (B part), :614, :669, null_texture.rs:345.
  Technique effect: depth-based / Dither / GradientMask passes no longer depend on a bind in the same submit window.

### G3. Scalar user dwords from the HAL texture-word array, derived per dword (R38, R39, R40, R51 sampler part)
* Stock facts [code]: the fill bind stores word0 = bank id (`[HAL+9B50]`) and count 2 (`[HAL+9B60]`) (01A1FFA0.c:779-782, :1443-1446;
  01A1F850.c:40-43,59-62). The draw copies `count` words to `ctx+124584+4*base` and SetShRegisterRange at `[pass+..]+base` (01A1FFA0.c:1562-1637,
  1669, 1688), `base = byte [pass-table+86]` (the pass value range base). So stock publishes a consecutive word range, not "one sampler dword".
* Native state [code]: r302 `textured_kind` (hal_draw.rs:583-594) accepts exactly `[(FRAGMENT,k)]`+bank or `[]` without bank, and
  `require_complete` (binder.rs:701) rejects any scalar on untextured passes.
* Native change: `values(stage, d)` returns `word[d - base]` of `[HAL+9B50..]` for FRAGMENT dwords in `[base, base+count)` (base from
  `PassUserData::value_range`), zero + log-once otherwise. The sampler id is then just one of these dwords (the bank attestation stays
  for the dword that indexes the bank). Plans with VERTEX scalars, two scalars (kinds 9/10: `sub_8CF5660` at 01A1FFA0.c:786) or untextured
  passes with scalars stop refusing.

### G4. Sampler manager only for plans that index the bank (R49, R50)
* [code] r302 still calls `sampler_manager(image, hal, bind.wrapper)?` for every arm before the plan kind is known (null_texture.rs:339-345).
  It checks `[[wrapper+28]+10] == [[HAL+2560]+9E80]` and the manager vptr (publish.rs:481-488): an identity chain, and for a provider
  plane's wrapper (scene depth) the chain is not proven.
* Native change: resolve the manager lazily, only when `textured_kind == Sampler`, from the HAL renderer (`[[HAL+2560]+9E80]`) without
  wrapper identity; the id comes from `[HAL+9B50]` (last bind wins, as stock). `ensure!(manager == m)` (:340) goes.

### G5. Fixed-function decode instead of whole-record literals (R29, R27, R28, R20, R54)
* [code] `raster_cull` matches two 16-byte literals only (reader_pipelines.rs:604-610, menu_providers.rs:745-751); depth/stencil refuses
  nonzero trailing bytes and any stencil op except KEEP/REPLACE (:567-571, :588); viewport refuses x+w beyond the target
  (menu_providers.rs:769-772) although stock tessellates for 3840x2160 and the regular target is 1920x1080 (sf_hal_draw_tests.rs:829);
  `BeginState::surface` rejects raster selector > 3 and colour index > 0x28 (child_begin.rs:100,102) although stock just reads HAL words.
* Native change: decode the fields (cull byte, front-face, fill), complete the stencil-op table (Scaleform masks need zero/incr/decr/invert
  [inf]), clamp/pass-through the viewport and rely on the scissor clamp, read the colour/raster tables as stock does and log once.
  Depth test on a pass without depth: disable and log once.

### G6. Child viewport / surface fill take stock results, not a re-derivation compared with stock (R60, R61, R62)
* [code] `Child::inspect` refuses orientation/scissor flags (`flags & 0x34`) and coordinate domain (child_viewport.rs:133-142);
  `publish` recomputes the viewport and refuses if `[HAL+1164]`/`[HAL+1190]` differ (:191-197); surface fill refuses when
  engine rows/colour differ from the native derivation (surface_fill.rs:190-217, 325-337).
* Native change: read the stock CPU outputs (HAL fields / clip scratch) as the draw's inputs and log differences once; keep only the
  genuine resource gaps (fill needs a temp target: "outside an active temporary target").

### G7. Smaller items
* R08 count==0 -> skip draw. R22 index type from the index record (UINT32 support; the `>>1` first-index shift assumes 2 bytes).
* R09 type-2 batches: native `DrawCall::Indexed{instances=[batch+0x48]}` is expressible (01A1FFA0.c:1948-1951), but the callee `08CF8180` is not in
  `target/pseudoc` so the rate/constant semantics are unverified; do not refuse by default only after reading it.
* R02 constant owner `[HAL+2560]` identity -> take slots from the owner. R12 raster id: keep the last one per HAL (stock ctx would).
* R48 keyed plane aspect DEPTH|STENCIL: sample through a DEPTH-only view; honour a non-identity swizzle in the view mapping.
* R53 feedback loop: allowed when the attachment is read-only for the draw.

## KEEP rows (not to touch)
R01/R56 (console ctx, KEEP-console-context). KEEP-native-correctness: missing native begin/target/temp-target (R10, R18, R19, R55, R17),
no native owner for a plane (R46, R47), lowering/binder/FXDB identity (R14, R15, R24, R37), vertex layout (R04, R13, R30, R31),
OOB table ids (R21), blend constants (R25) and blend/stencil table holes (R26, R28 - fix by completing the shared table, not by dropping the check).

## Silent differences from stock (not refusals)  [code unless noted]
1. **Slot bound earlier, not rebound** - stock keeps the plane in `ctx+0x40+8*slot`; native refuses (G2). If a *later* bind in the window names the slot with
   a different record, native picks it (last wins) - same as stock.
2. **Stale record after a cleared slot** - handled correctly today (Cleared -> no arm), but the draw then bails instead of reading a null T# (G2).
3. **Draw-uniform sampler** is `[HAL+9B50]` at submit = last bind's word (matches stock write order 01A1FFA0.c:779/1443); but `[HAL+9B60]` stays 2 after a textured
   draw (it is never reset), so the stock op-2 copy publishes the stale words on a later untextured draw; the native untextured arm ignores them (R39) - harmless only
   if the pass reads no scalar.
4. **Primitive** is hard `TRIANGLE_LIST` (hal_draw.rs `FixedGraphics.topology`); the checked value is the begin's constant 4 (child_begin.rs:67). Strip (5) would be drawn as a list if
   the refusal were relaxed without a mapping.
5. **Blend constants** are `[0;4]`; stock never writes `ctx+121C0` in `01A1FFA0` (no 74176 store), so any constant-factor blend would read an unrelated ctx value on stock.
6. **Scissor** is `frame.pending_scissor` of the regular frame (hal_draw.rs:426-443); stock `01A1FFA0` writes no scissor (no 74240/0x12200 store found in the function [inf: other offsets not grepped]), so the
   scissor is whatever the surrounding passes set. [inf] Scaleform clip rectangles in the viewport come only through the child viewport (viewport = child's, scissor = frame's).
7. **Colour id**: op 3 writes the blend-selection id into both `begun.colour` and `material.state.colour` (hal_draw.rs:900-910), so the record flag-4 override in
   `op_submit` (:360) always yields the op-3 value. Stock order: `50E320`/`8EE8230` store the mask-mode id first (50E320.c:21-35), then 01A210EF stores the selection id, so the
   final id agrees. If 01A210EF is skipped for override draws the override would be lost [inf; the thunk runs on every null-context draw, so not expected].
8. **Instanced batches (type 2)** are refused at op 6; but note the stock matrix loop (01A1FFA0.c:841-809) writes per-instance rows before the instanced submit, which the
   native const op already shadows (op 0 copies the dirty ranges).
9. **Index type and first-index shift** are fixed at 16-bit in `op_streams`/`op_submit`/cache mirror (entry+0x80 >> 1).
10. **Descriptor write of null planes**: none; the F slot for a stage with no dirty range keeps the previous span (matches stock `ctx` behaviour), but the shadow
    persists across frames per HAL whereas stock re-publishes after a context reset [inf]: a draw in a new frame before any new dirty range would read the last frame's span in
    native and (probably) a re-published full range in stock.

## What the five historical boot stops map to
* mounted-TXD "default 2D range" shape guard -> now log-only (publish.rs:445-454) [code].
* bind recorded per call site -> r295 op 15 at the primitive; remaining gap is persistence (G2).
* COLOR-only aspect check -> DEPTH single aspect allowed (publish.rs:469-472); keyed arm still refuses DEPTH|STENCIL (R48).
* owner list missing keyed targets -> r300 keyed arm; still no owner for Scaleform internal RTs (R46).
* one sampler dword per textured pass -> r302 sampler-less; the same assumption still sits in `textured_kind` (G3) and `sampler_manager` (G4).
