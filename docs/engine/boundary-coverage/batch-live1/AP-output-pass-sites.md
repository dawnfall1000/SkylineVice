# Brief AP: site recorders for PO-16, PO-25, PO-20 and PO-27 (the four output passes that refuse the in-game post chain)

## Diagnosis (director, live3m)
Job 15 (`011F5B30`, AN) now runs the native post chain in every world frame. The chain is omitted by name because `PO-16 PO-20 PO-25 PO-27` have no native recorder and are `Missing::RefuseOutput` (`table.rs`). Preflight refuses a `RefuseOutput` PO unless **every row has a site** (`chain.rs` module doc). So the frame presents job 62's clear.

The stock calls of each PO are mapped call by call, with gates, effects, selectors, sources, destinations and CPU records:
- `AO1-po16-calls.md` (PO-16, seq 90–98);
- `AO2-po25-calls.md` (PO-25, seq 166–180);
- `AO3-po20-po27-calls.md` (PO-20 seq 113–122, PO-27 seq 194–197, plus the 195a/193 normalization into the selected primary `P`).

Earlier labels that are wrong (do not use): `06493D50` is `postfx_footage`, not `PS_Composite*` (AK); seq 93 bakes LUTs (`postfx_lut`), not exposure.

## Rule for every row (all three tasks)
Register one `SiteRecorder` per tsv row of the PO (`chain.rs::register_site`). For each row:
1. Evaluate the **stock gate** from title memory exactly as the AO table gives it (VAs, ordered float compares: NaN fails). Gate false, i.e. stock records nothing: `Ok(false)`. Log the gate inputs once per distinct value set (`observe_once`), so the boot shows which rows are live in world frames.
2. Gate true and a native owner exists: record it with the existing recorders, `rec_postfx::postfx_pass` (`012DE6D0` relative passes) and `technique_fullscreen` (`0646CA00`), `rec_postfx_ops` (Mosaic `062B0FD0`, TurbulentDisplace `062BA480`/`062BADF0`), `rec_blur` (`062B3420`/`062A1300`/`062A0980`), and `compute.rs` `ComputeProgram` for compute items. Use exact CPU constant bytes from the AO table (stock CPU stores; do not invent lanes). Return `Ok(true)`. A write onto the selected output calls `PostFrame::note_output_write`.
3. Gate true and no native owner (footage `06493D50`/`064939E0` layers, `08167A30` radar/drawable compositor, `082129A0` drawable records, phase-list lanes `06479FE0`, IM precursor `06495670`, capture/footage `062BBE30`): return the named refusal (pass, seq, callee VA, which gate fired). Do not skip it silently.
4. CPU-only rows (constants prep `064B0080`, `062BB670` CPU fill, `062B3070`, `06495C20` slot/upload, range switches, bookkeeping): perform the CPU stores stock does when they feed a later native consumer. Otherwise `Ok(false)` with the row named.
5. Tuple parity: follow AO2 §"Output identities" and `diagnosis/output-routing.md` for `S` (`G ?: A`), `P(S)` and the selected primary `P = [rsp+100]` equivalent in `PostFrame`. Apply `P` exactly where stock does (after 177's draw, on 178's draw arm, after an enabled Mosaic). Never by call count.

Shared: Vulkan per `.Vulkan-Encyclopedia`; barriers through the existing tracker; rules `WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only, no stash; stop and report if an AO row contradicts the code or ELF). Each task owns a new file plus its registration lines in `native_post/mod.rs`. Do not edit `chain.rs`/`table.rs` beyond the registration hook (tell the director if a change there is required).

## AP1 — PO-16 (`native_post/po16.rs`), AO1
Rows 90–98: seq 90/97 CPU `064B0080` (0x94-byte footprint, consumed by later passes: keep it in `PostFrame`); 91/98 `062BB670` CPU fill + conditional easing bind; 92 phase-list lanes: named refusal when `CameraGate` is true (unresolved item programs), else `Ok(false)`; 93 `01FED3A0` LUT bakes: embedded CS946/947/948 and main CS960 as compute items when their gates hold (records 240 B / 2704 B / 124 B, groups from edge); 94.1–94.9 `06492830`: compute arm (T non-null) via CS949–960 per the AO1 §94 selector rule, raster fallback (T null: zero attachments) as named refusal; 95 footage layers: named refusal when any layer set count > 0 and a layer passes the AK §3.3 gate; 96 `062BADF0` via rec_postfx_ops with the gate given.

## AP2 — PO-25 (`native_post/po25.rs`), AO2
Rows 166–180 per AO2's table, in its order: 166 constant uploads (160 B / 104 B); 167/173/179 footage: named refusal when gated in; 168/174 `062BADF0`; 169 CPU; 170/171 `rec_blur` (raw/pyramid as given, private tuple rules); 172a/b LUT compute (same selector rule as AP1: share AP1's helper if it exists, otherwise implement it here once and tell the director); 175 CPU; 176 slot/upload (276 B); 177 `postfx_pass` rel 29 `PS_LateComposite` `cur(S) → D`, then `P`; 178 `062BA480`; 180 Mosaic, then `P`.

## AP3 — PO-20 and PO-27 (`native_post/po20_27.rs`), AO3
PO-20: 113 `CS_DepthUpscale` CS935 compute (16 B, 8×8 groups) or the equal-extent depth copy; 114 `082129A0` and 115 `08167A30`: named refusal when gated in; 116/122 `technique_fullscreen` EntityMask into `[D6FF330]`; 117 IM bind CPU; 118/119/121 im `blit_draw` rectangle (`AFFD2FC6` rel0): native via the existing IM rectangle owner if one exists (search `ui/` and `post/`), else named refusal; 120 `RendererCopyRegion` 4 B to buffer `BF0BFB0`.
PO-27: 194 `0197AF70` rel 25 into `BF0F0F0`; 195a `postfx_pass` into `P` (rel 25 or rel 32 per the format/HDR test at `03855F9A..5FC5`), including the self-copy skip `S == P`; 195b rel 25 into `BF0F0F0`; 196 avgLuminance CS48/49/50 (240 B) or 213 CS51 explicit exposure; 197 footage: named refusal. Also the normalization arm 193 (rel 26 into `P`) if it belongs to the PO-26/27 rows you register. Otherwise list it for the director.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post`; boot with `SKYLINEVICE_NATIVE_POST=1`: the post chain runs or refuses at a named live row; `note_output_write` from 195a; non-black frame.
