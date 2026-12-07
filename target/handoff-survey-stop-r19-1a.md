# Survey stop r19-1a — ColorPicker native owner (branch `restructure/r19-1a`, base `996b30f`)

No boot, no stash, no skill edits, canonical `retail.i64` untouched. No private IDA copy was made: analysis used the original ELF (`_decomp/ps5-retail/eboot.elf`) with capstone, so there is nothing to delete; the IDA queue is at the end. All VAs are ELF VAs (PE RVA = VA + 0x10000).

## What now exists

| Piece | Where | Status |
|---|---|---|
| Both passes as runtime-generated SPIR-V + owner (pipelines, packages, barriers) + CPU reference | new crate `crates/skylinevice-color-picker` | built, GPU-verified on the RTX 5080 |
| Guard at `02F31FDF` replaced by the owner's admission | `startup_color_picker::skylinevice_color_picker_admit`; COLOR thunk in `attach_ps5_row180_passtables.py` now calls it instead of `is_effect` | installer-tested; not booted |
| `sub_1317B80` reduction block and `sub_13175E0` set-picked block served natively | `startup_color_picker::skylinevice_color_picker_pass`, `attach_ps5_color_picker.py` (wired into `attach_ps5_arena.py` after the terrain compute install) | installer-tested incl. x64 thunk execution; not booted |
| Dev tools (disassembler, single-lane ISA simulator, golden generator) | `tools/ps5-color-picker/` | no title bytes committed |

## Recovered shader math (from decoded ISA, `CS_Reduction` 0x000..0x7F8)

Per workgroup `g` (16×16×1, 1024 LDS dwords; tile = 16×16 block at `x = 16g`): `m = (0 < depth)`; LDS slot `ly*16+lx = (rgb·m, m)`; barrier; lanes `lx==0` left-fold their row of 16 slots; barrier; local index 0 folds rows 0..15 in order (`has = Σrows0..14.w > -row15.w`). Then (all f32, mad/mac unfused): mean = sum·rcp(count) → linear→sRGB (`≤0.0031308: ×12.92 else 1.055·2^(log2(c)/2.4)−0.055`) → RGBtoHCV/HSV with ε=1e-10 → box test against the 36-byte record → colour = `!has`: fallback; inside: mean; outside: fallback, or (record flags bit0) clamp H/S/V into the box → HSV→RGB → sRGB→linear. `clamp01 → ×255 → v_cvt_pk_u8_f32` (round-nearest-even), alpha 0xFF, one dword stored at `table[rec.dest]` (OOB dropped).
Record (9 dwords, = `s2·36`): `+0 dest, +4 fallback RGB bytes, +8/+C/+10 min H,S,V, +14/+18/+1C max H,S,V, +20 flags`. SRT: `+0` record V#, `+0x10` depth T#, `+0x30` colour T#, `+0x50` table V#.
`CS_SetPickedColors` (64×1×1): `v_cmpx gid < count` (count read through SRT+0x20), `{dest, packed}` request `gid` → `table[dest]`.
Stage identity admitted by FNV-1a 64 of the stage code range + workgroup + LDS: reduction `0x04e02f08b63bc888` (2400 B), set-picked `0x3e81c863f6e59830` (368 B); both verified against the local dump through the owner's own readiness path.

## Native lowering

* **Wave64 → subgroup**: no subgroup op. One invocation per title lane, workgroup dims kept (16×16×1, 64×1×1). The original relies on wave64 lockstep for the first LDS fold; every phase is separated by `OpControlBarrier` (workgroup+LDS) instead, so results do not depend on the 32-lane subgroup. Float association order is the ISA's.
* **Inputs**: colour/depth read with `OpImageFetch` LOD 0 on sampled-image descriptors (matches the raw `image_load`); records/requests from a host-visible buffer filled from the receiver arrays the engine still builds (`+34BC`, `+39AC`); `count`/table size are push constants replacing the SRT cbuffer load.
* **Output**: the C17 typed root `0BED1A20` (8964 dwords, device-local, owned by the G4 buffer owner; new accessor `startup_row180_ph_g4::c17_table_root`). Guest cells stay null. No CPU readback. Pre-barrier (any prior access → compute write) and post-barrier (compute write → ALL_COMMANDS) on the table range.
* **Console cuts** (both after the stock gates, so an empty queue is stock): `013182FD→01318766` (request map/copy, bind, stage compare against `[0BED1A08]+0xD0..F3`, `920B80` dispatch) and `0131761D→01317B27` (same, stage `[0BED1A10]`). `ctx+0x12124` is set by Rust as stock does. Status 0 replays the stock `CMP`, 1 resumes at the join, anything else traps with the reason on stderr.
* **Stage cells**: the stock reader at `02F31FDF..02F32025` runs on the owned pass table and writes native `StageReadiness` addresses into `0BED1A08/10`. The cut verifies `cell == native stage address` and never lets the console stage-compare code see them; if the native path cannot be admitted the thunk traps instead of replaying stock on a native pointer.
* **Empty queue**: `u8 +39A8 == 0`, `BED1A38 == 0`, `u16 +49AC == 0`, `BED1A40 == 0` branch to the join before the cut (asserted from the original bytes); the native entry also returns STOCK for count 0 and records nothing for 0 groups. The GPU fixture proves a zero-group/zero-count recording leaves the table untouched.

## Verification run

* `cargo test -p skylinevice-color-picker --test gpu_fixture -- --ignored`: RTX 5080, subgroup size 32. SetPickedColors: 331 requests (tail guard, 2 OOB dests dropped, empty queue untouched) — all 8964 table dwords exact. Reduction: 35 tiles covering no-pixel / mean / outside-fallback / outside-clamped arms (7/7/7/14), worst byte delta 0, untouched dwords and the OOB-destination store verified.
* `cargo test -p skylinevice-color-picker --test reference_vs_isa`: 800 vectors produced by *executing the original ISA words* of phase 3 (`isa_sim.py`: SDWA, VOP3, SOP2 masks, branches) — Rust reference bit-exact on all 800. Phases 0–2 (sums/fold order) are from a symbolic walk of the LDS code, covered by the GPU-vs-reference comparison, not by the simulator.
* `py -3.12 tools/title-startup/tests/sched/test_ps5_color_picker_owner.py`: 6 tests — ELF anchors, gate branches, thunk disassembly, mutation rejects (every anchor byte), COLOR guard asks `admit`, x64 execution of both thunks (stock and native continuations, args `(image, recv, mode)`). `test_ps5_color_picker_contract.py` still passes.
* `cargo test -p skylinevice-arena-host --lib` for `startup_color_picker` (+ the ignored mounted-dump test), `startup_row180_ph_g4`, `startup_row180_passtables`: pass. `arch-check` with `arch-policy-w2.json`: PASS (policy + export rows added).
* Not run: `test_ps5_row180_passtables.py` / `test_ps5_row180_ph_g4.py` (need a staged PE I did not build); a full `attach()` run (needs the built arena DLL exports); any boot.

## Lock audit

No new lock orders. `admit`/`route` take the pass-table `OWNER` only inside `is_effect` / `selected_pass` (short, released, Arc cloned). `route` then takes in sequence and never nested: ph_g4 `BUFFERS` (copies handle+size), reader-choke state/resolvers, renderer pool via `with_startup_device` (host buffer allocation only, *before* the recorder), then the deferred recorder. Inside the recorder closure only the leaf `PIPELINES` mutex (pipeline creation, no callbacks), the choke image-state lock (`use_image`, same as terrain compute) and `rec.retain`. No lock is held across guest code or the queue lock. Per-dispatch host buffer + descriptor pool are retained by one `Holder` until the recording's fence. `ctx` comes from `guest_thread_context`, never from a cached pointer.

## Frontier — what is still not native (the next stop will be one of these)

1. **Tail access transition `0131888F`** (and `013394FE`, `0021AAD1`, `0136ED71`, `064575CF/2C/D9`) are ph_g4 C17 *fences*: with the native typed root active they trap on any read of `BED1A20/28`. `0131888F` runs on every callback tail (even with empty queues). It is a pure console access declaration of the output view (`23F890`) and is safe to skip natively, but it is owned by ph_g4's fence installer, so I did not patch it: replace that one fence with a native skip to `013188F7` when the C17 flag is set (and update `test_ps5_row180_ph_g4.py` index 3 sample). `013394FE` needs a real native binding for the graphics reader of the table.
2. **Colour/depth targets** (`0BED19F0/F8`) are only native when G4 keyed targets are armed (`SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET=1`, default off). Unarmed with a non-empty queue the reduction cut stops with that message. The depth view must be depth-only (D32/D16/X8D24); a combined depth/stencil view stops.
3. Per-dispatch host buffer allocation (≤1.3 KB / 4 KB) is correct but not pooled; replace by a ring when the path is live.
4. Whether the menu ever has a non-empty queue is still unproven (r19-b); with an empty queue the new cuts are never entered.
5. Duplicate `dest` in one request array races on hardware, as stock (reference documents it).

## IDA queue (canonical database untouched; names for a later single-writer batch)

`02F31FDF` COLOR guard → owner admission; `013182FD` `ColorPickerReductionNativeCut` (join `01318766`); `0131761D` `ColorPickerFixedColorNativeCut` (join `01317B27`); `01318FA7` clamp-to-35 stub; cells `0BED1A00` `g_ColorPickerEffect`, `0BED1A08/10` stage cells (now native `StageReadiness*`), `0BED19F0/F8` colour/depth view records, `0BED1A18/1A` semantic ids; receiver `+39A8` tile count, `+34BC` 36-byte records, `+49AC` request count, `+39AC` 8-byte requests. Record layout and SRT layout as above; mark the SRT offsets and the `v_cvt_pk_u8_f32` rounding (default float mode `0xC0`) as ISA-inferred.

## Files

New: `crates/skylinevice-color-picker/**` (lib: `spv.rs`, `reduction.rs`, `set_picked.rs`, `reference.rs`, `owner.rs`; tests: `gpu_fixture.rs`, `reference_vs_isa.rs`, `golden_isa.txt`), `crates/skylinevice-arena-host/src/sched/startup_color_picker.rs`, `crates/sv-effects/tests/color_picker_dump.rs` (dev dump, ignored), `tools/ps5-color-picker/**`, `tools/title-startup/installers/sched/attach_ps5_color_picker.py`, `tools/title-startup/tests/sched/test_ps5_color_picker_owner.py`.
Modified: root `Cargo.toml`/`Cargo.lock`, arena-host `Cargo.toml`/`lib.rs`/`startup_output.rs` (recorder registration), `startup_reader_chokes.rs` (`ImageUse::ComputeSampled`), `startup_row180_ph_g4.rs` (`c17_table_root`), `attach_ps5_row180_passtables.py` (COLOR → admit), `attach_ps5_arena.py`, `tools/restructure/arch-policy-w2.json`, `arch-exports.tsv`.
