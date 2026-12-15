# Brief AU: post chain outer records (96 B / 1392 B) and the staging tuple S in `PostFrame`

## Diagnosis (director, AP1–AP3 handoffs + AT)
The PO-25 late composite (177, rel 29) and the PO-27 copies into the selected primary (193/194/195a/195b) refuse for two reasons:
- their two class-3 records have no native producer: semantic `67716450` (96 B, outer `rsp+320`) and `4EE7C63F` (1392 B, outer `rsp+380`);
- the staging tuple `S` (outer `rsp+280`, `cur(S) = G ?: A`) is never published (`PostState::staging` stays `None`).

`AT-post-outer-records.md` gives every byte, its last writer, the expression, and the bytes each consuming shader reads ([R]). The tuple seed and every rotation site are in its §3.

## Change (worktree `G:/sv-wt/AU-postrecords`, branch `w/AU-postrecords` from `integ/live1`)
1. **96 B record (AT §1).** A builder `outer96(source_backing_extent, scale, offset)` reproducing `0197AF70`/`012DE721`:
   - `+0x00` = `(2,-2)`, `+0x08` = `(-1,1)`, `+0x10` = scale − offset, `+0x18` = offset;
   - `+0x20..0x2F` = `1.0` ×4, `+0x40` = `(1/w, 1/h, 0, 0)` from the source backing's u16 extent, `+0x58` = `1.0`, rest 0.
   - For 177/193/195: scale (1,1), offset (0,0). For 194: scale `(f(u32[0D6FF360]) / f(u32[0C042D18]), f(u32[0D6FF364]) / f(u32[0CD74850]))`, offset 0.
   - Extend `rec_postfx::PostfxPassCall` (or add the variant AP3 asked for) so 194's direct `0197AF70` call with scale is expressible. Publish it at semantic `67716450` through the existing binder path.
2. **1392 B record (AT §2).** A per-run record in `PostFrame`, zeroed at chain start (`03838829` memset), with exactly these writers in outer order:
   - `+0x180..0x1BF`: a port of `064B0760 SelectPostFxHdrOutputParameters` as called at `038493D1`, at least bit-exact for every store it makes (`+0x0C` = `0x3B808081` non-HDR / 0 HDR, `064B0833`/`064B091D`). PS1920 reads `+0x18C`.
   - `+0x210..0x24F`: the `062BB670` fill (already ported in `po16.rs` rows 91/98; reuse that function) with input `V+0x19A0` at `03849905`, then `V+0x19E0` at `038531F1` (PO-25 row 175).
   - `+0x70..0x9F`: the expression table AT §2.1, first at `03849842..038498C5` (PO-19 position), then the K-arm stores `038532ED..03853366` (PO-25, before 177).
   - The other ranges are not read by any rel 25/26/29/32 stage (AT §2.3). Leave them zero and state that in the code comment, not a guess at their values.
   - Publish at semantic `4EE7C63F` for 177/193/194/195. Nothing rewrites it after `03853366`.
3. **Staging tuple S (AT §3).** `PostFrame::staging` as a 7-slot tuple of native `TargetRef`s with `cur()`, `P()` (`(D,E,F,A,B,C,0)`):
   - seed at the PO-20 end per §3.1: `A = [0CD4E250]`; `D` = the selected primary lease, or `[0BF1A5B0]` under the HDR/transient/TLS override; the resize arm (`B = [0BF1A620]`, `D = [0CD26080]`, `E = [0BF0F210]`) when `u32[0D6FABB0/B4] != u32[0CD4E260/64]`; `G = [0B3CF8B0]` else `[0CD4E250]` (the `[rsp+A0]` source); stable `P_sel` = the selected primary;
   - every direct-P site and the sight override (G replaced, never `P(S)`) in §3.2, each with its stock gate read from the ELF at that VA range;
   - the by-reference callers `062B3420` and `062BA480` rotate only where their recorders say they drew (rec_blur / rec_postfx_ops already return whether they published).
   - Resolve every cell through the existing native registries (keyed targets / scene attachments / primary lease). An unresolved cell is a named refusal listing all missing cells. The scene tuple (§4) is out of scope unless a row you touch reads it.
4. Wire PO-25 177/178/180 and PO-27 193/194/195a/195b (`po25.rs`, `po20_27.rs` `publish_outer_records`) to these: they record instead of refusing on these inputs. Their other refusals stay.
5. Tests:
   - 96 B bytes for 177 and 194;
   - 1392 B bytes for a fixture V (HDR on/off, the K-arm branches);
   - seed in normal, override and resize cases;
   - P parity per AO2's table;
   - the sight override.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only, no stash, stop and report if AT contradicts the ELF or code); Vulkan per `.Vulkan-Encyclopedia`.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post`; boot `SKYLINEVICE_NATIVE_POST=1`: 177/195a record, `note_output_write` from 195a.
