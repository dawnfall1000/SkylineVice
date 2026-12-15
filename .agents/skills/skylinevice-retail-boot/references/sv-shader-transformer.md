# sv-shader transformer loop

`crates/sv-shader` is the single owner that turns RDNA2 (gfx10.3) FXDB stages into SPIR-V for every native recorder. Grow coverage by class, never per program.

## Measure
0. Keep the inventory complete before trusting a coverage number. A stage set taken from one census walk missed the whole deferred_tiled lighting family (27 stages) the menu frame binds. Derive the inventory from every effect/technique/pass the menu path binds: native owners' effect lookups, census sites, effect names in boot logs, plus lighting, fireVolumes, terrain, water, PED and UI. Report coverage as lowered/inventory with the inventory's source named.
1. Extract inputs once: `py -3.12 -B tools/shader/extract_inventory.py G:/GTAVIPS5/shaders.rpf --inventory target/census/r30-shader-programs-w4.tsv --out target/shader-cache/<round>/in` (payloads stay under gitignored `target/`).
2. Parent runs `cargo test -p sv-shader --features fxdb --lib`, `cargo test -p sv-rt --lib startup_rt_sr_lower` (SR lowering moved into sv-shader must stay identical), then
   `cargo run --release -p sv-shader --features fxdb --bin lower_all -- --manifest <in>/manifest.tsv --out target/shader-cache/<round> --report <out>/lower-report.tsv --jobs 4 --target-env vulkan1.1 --interp --spirv-val tools/shader/spirv-tools/windows-x64/spirv-val.exe`.
2b. Before a boot, look up the stages of the effect the predicted next stop needs (by `effect` column) in the latest report; a refusing stage there is a certain stop and goes to a class package first.
3. Bucket `lower-report.tsv` by refusal text with addresses/ordinals normalized, plus by `effect` (menu-critical effects first: scaleform_*, shadowSmartBlit). spirv-val is authoritative; when the internal `spv_check` disagrees, the checker is suspect (an op shape table that marks `OpImageWrite` as result-bearing produced false "id defined twice").

## Diagnose one stage's bindings (orchestrator, GPU-free)
When a native owner refuses a stage's descriptors (wrong type at a binding, "no producer", read vs write), answer it from the program itself before briefing:
1. Find the key: `awk -F'\t' '$2==<family> && $3==<ordinal>' target/shader-cache/r380/in/manifest.tsv` (columns key, family, ordinal, program, effect, ..., blob). Family 5 = CS, 1 = PS, 0 = VS/MS. The program name (`CS_InitDepthPyramid3x3`, `CS_MinMaxDilate5x5`) also settles selector-to-ordinal questions.
2. Reflection: `G:/sv-target-workers/release/reflect_probe.exe <manifest> <key>` lists every binding with its `origin=USER[n]+off`, kind, writable and `stride` flags (stride=true means a `buffer_stride_<local>` push field) and the PC sites that use it. Add an output path to also lower it: `reflect_probe <manifest> <key> <out.spv>`, then `D:/VulkanSDK/<ver>/Bin/spirv-dis.exe <out.spv> -o <out.spvasm>` and grep the binding's variable (`OpDecorate %N Binding k`, its `OpLoad`s, `OpImageRead`/`OpImageWrite`).
3. ISA: `disasm.exe target/shader-cache/r380/in/<blob>.sga` and read the instructions at the reflection's PCs (dmask in the MIMG word: a partial-dmask `image_store` keeps the other channels, so the lowering reads the image first).
Write paths under the Hermes scratch dir with a native path (`C:/Users/.../scratch`), not `$TMPDIR` inside MSYS strings, or the native tool writes nowhere.

## Proven-lowering decisions (apply, do not re-ask)
- `v_readfirstlane` on a value statically proven uniform with all invocations active at its definitions: lower to the invocation's own value (exact for any 64->32 split). Not in pixel stages (helper lanes).
- `v_writelane`/`v_readlane` used as compiler SGPR spill slots: prove by CFG dataflow that reloads see only spill writes, then lower to private scalars.
- EXEC narrowing (`v_cmpx`, saveexec family): one active-lane bit per invocation. Erase a wave-any skip (`s_cbranch_execz/vccz`) only with a proof that the skipped region has no effect when the mask is zero and leaves no live scalar change.
- Wave-any if/else diamonds: per-lane arm predication, exact when every arm effect is lane-local under the arm's EXEC; scalar results written in an arm must be dead afterwards or independent of which lanes are active; otherwise refuse with the reason.
- Compute stages whose results depend on the 64-lane partition: exact Wave64 model (`wave64.rs`), keeping workgroup dimensions.
- NGG pass-through prologue (`s_sendmsg` GS_ALLOC_REQ, primitive export of hardware connectivity, no culling): lower as a plain Vulkan vertex shader after proving no later read of system SGPRs/VGPRs; user data k is SGPR 8+k, v5 vertex index, v8 instance index. Native draws must pass the console vertex offset and first instance 0.
- `s_getpc_b64` code-relative constant tables: fold into constant arrays from the stage's own bytes.
- VS that rewrite a V# format/dst_sel at runtime are retail vertex fetch: lower from the engine vertex layout chosen by the pipeline builder, never bind the original view unchanged.
- Descriptor-provenance refusals (`[Other, ...]` dwords) are usually descriptor words spilled through `v_writelane`/`v_readlane`: carry provenance through spill slots the spill proof already proves exact, before assuming computed or selected descriptors.
- `image_get_lod` whose clamped LOD feeds an explicit `image_sample_l` on the same image and sampler: lower with `OpImageQueryLod` (native query and sample share one driver LOD model, preserving the implicit-LOD intent); on by default via `Options::native_image_query_lod`.
- A refusal that names a register read the instruction should not make (pairing proofs, ancillary-VGPR checks) points at the register model first: image ops must read exactly `Image::addr_layout()` plus data registers by kind, VOP3 two-source ops must not read the unused SRC2, before changing the proof that refused.
- Never trust `s_cbranch_vccz/vccnz` as wave-uniform by compiler convention (`exec/plan.rs` `TRUST_VCC_BRANCH_UNIFORM` stays false): retail weathering shaders branch on per-lane `v_cmp` VCC as wave-any skips, and the blanket trust broke the per-lane diamond tests. Prove uniformity from the VCC producer (compare of proven-uniform operands, scalar ops on such masks).
- Missing decode-table opcodes show up as CFG refusals ("branch target is not an instruction", "falls off the decoded span"); check decode stop reasons before suspecting control flow (1,407 stages had that single cause).
- A class package's named blocker may not be the one that stops a stage: the first refusal hides later ones. Before cutting a package for a menu-critical stage, have its worker measure with local, uncommitted bypasses of each earlier refusal and report the full chain (PS 6865's kill/demote shape was already lowered; its real blockers were a quad-mask ballot and a NonUniform waterfall fetch).
- `s_quadmask_b64` ballots shifted into sampler dword 3 bits [27:12] of an `_a` sample are undefined in public references. Rewrite them only for a proven `SampleId & 1` source under the opt-in `single_sample_adjust_ballot` contract, with the host checking the pipeline's rasterization samples is 1 (`Lowered::check_rasterization_samples`); never drop the ballot otherwise.
- Implicit derivatives and quad DPP inside linear predicated per-lane arms are exact: every quad invocation executes the linear arm and predicated writes keep the old register value, so a disabled neighbour contributes its unwritten coordinate as on hardware.
- A descriptor fetch with an invocation-varying index inside a proven single-trip waterfall lowers to NonUniform indexing, with indices of invocations that are not live entries clamped to valid element 0 and their results masked.
- A stage reachable only behind a gate proven always-false on retail (e.g. the shadowSmartBlit graphics arm) is off-menu: report it, do not spend a class package on it.

## Fan-out
`lower_all` is a CPU-only batch tool (no GPU, no window), so an inventory or class worker may run it with `--jobs 2`; the parent still runs the crate tests.
When a sibling's integration patch overlaps a newer proof another package already landed (two spill proofs for the same stages), keep the newer proof, drop only the overlapping hunks, apply the rest, and expect one test whose expected refusal text changed.
One package per refusal class, each owning named modules (wave/*, exec.rs, mem/*, reflect.rs, io.rs, regs.rs, fetch.rs); shared files (`ctx.rs`, `handlers.rs`, `lib.rs`) are owned by the lowest letter and others ship integration lines. Merge conflicts in these modules go to a re-resolve worker, never the union script.
