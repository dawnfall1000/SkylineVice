# PS27 partial-EXEC derivative evidence

**Status: source contract NOT closed; keep the refusal.** No lowering or renderer code changed. Operand lifetimes and launch initialization are recovered, not PS5 texture-unit semantics. The linked source/producer prerequisite `t_0570989b` has now finished at `676dc2f4e9cc359a54f6fe8b18eb61ace13251d8` without closing either semantic route. The resumed audit is `primary-xml-audit.json`; `provenance.json` and the original collector remain historical first-attempt evidence. This task remains incomplete. The three capability-recovery routes have delivered and were independently joined; none supplies the missing PS5 semantics. See `INTEGRATION.md`, `integration-inputs.json` and the executed `integration-receipt.json` for the immutable35-blob join and exact remaining gates. The original spatial-mask prerequisite **t_40e45da7** delivered at `b6f3054e`; its exact writer/generation evidence remains insufficient for uniformity or a counterexample. The current executed join verifies40 immutable blobs. New prerequisite **t_7701d38a** inspects actual SGA/SGD5 compilation-origin and retained source/IR metadata, a route not covered by the compiler-extension inventory or mask-writer map. See `MASK-INTEGRATION.md` for current disposition. See `capability-recovery.json` for the updated routes. The earlier capability-only disposition below records the prior audit, not shader acceptance.

## Identity and reproduction

Baseline: coherent `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542` plus diagnosis `55a2471e85b2b4bf23342563a48fa7cd4be1e754`. Only this new evidence directory is owned here.

Local archive `F:/GTAVIPS5/shaders.rpf`: 246563760 bytes, SHA-256 `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788`. Member `0x40000`, `BlurFilters`, selector2 `DirectionalWithMask`, relative0, PS27 `734c34ed9656097d`, paired VS3 `f15d9b9502a7bc2a`. Config8 is the *CPU configuration*, not FXDB selector8. `provenance.json` records actual pass joins, archive spans, source/header/code hashes, register pairs, primary source hashes and exact citations.

PS27: header352 bytes, SHA-256 `99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36`; code880 bytes, SHA-256 `ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c`; sga1248 bytes, SHA-256 `c7b447ee7fea1cd58913b28411364cc12d4a1400398b2afbd8fe2dda8c104e91`. Freshly extracted code was compared byte-for-byte with parent `target/post-diagnosis/isa/BlurFilters-1-27.bin`: equal. Parent `.txt` disassembly at `D:/SkylineVice/.worktrees/t_005990f5/target/post-diagnosis/isa/BlurFilters-1-27.txt`, SHA-256 `e85b43cf78b0248d31f3c27ab58efcdbdac2907b1b77f80e477cc7a7f3a87c2a`, supplied the site ledger below. Its producer is the `sv-shader` disassembler (`src/bin/disasm.rs`, formatter hash in provenance); the collector does not regenerate or independently verify every decoded PC. Its SGPR aliases such as `vcc_lo` are physical register names, not proof that a loaded value is still a compare ballot.

Reproduce from repository root, no title/GPU/test execution:

```sh
unset PYTHONPATH PYTHONHOME
py -3.12 -B crates/skylinevice-arena-host/src/post/native_post/diagnosis/extract_stages.py F:/GTAVIPS5/shaders.rpf target/ps27-proof/stages
py -3.12 -B crates/sv-shader/evidence/ps27-derivative/collect.py
```

The collector needs the consulted public reference files in ignored `target/ps27-proof` and the existing offline SDK. Their origins/hashes are in `provenance.json`. It records provenance and enumerates symbolic operand-definedness; it neither runs regression tests nor validates generated SPIR-V. Actual collector result: two stages, two selected pass links, 256 active-lane rows (148 Z/A rows explicitly marked unreachable by the source zero-trip proof), `source_pairing_proven=false`, `gpu_executed=false`, `tests_executed=false`. Extraction reported 522 unique mounted stages; only the named pair is part of this proof. No original or generated shader payload is committed. The collector checks pinned archive, stage header/code and primary-reference hashes; implementation files and research extras are hashed for provenance only. The component table is symbolic, not a byte-driven ISA interpreter.

## What the actual source establishes

### Launch state closes the hidden-input alternative

The PS context table at header+`0xc8` contains `SPI_PS_INPUT_ENA(0x1b3)=2`, `SPI_PS_INPUT_ADDR(0x1b4)=2`, and `SPI_PS_IN_CONTROL(0x1b6)=1`. Bit1 enables the two perspective-center barycentric VGPRs, v0/v1. Neither v6 nor v7 is a launch input. This uses the actual context table, **not** the SH-register table at header+`0x98` (the compute-only `Sga::regs` helper would read the wrong namespace). Source parser: `sv-effects/src/startup_effect_readiness.rs:479–481`; layout: `sv-shader/src/io.rs:489–497`. This proves lack of a defined source input value, not hardware clearing, register-file security behavior, or a zero initial value.

### Register and mask timeline

Ordinary instructions are decoded source facts; opcode0xa0's address count/layout and return layout below are the existing decoder's **base-op interpretation**, not an authoritative PS5 instruction definition. Those layouts are part of the missing primary contract, as well as pairing and initialization semantics. An extra address component would add dependencies not represented by the candidate table.

| PC | Observed operation / consequence |
|---|---|
| `0x3c/0x40` | Save entry EXEC, then WQM-expand it. |
| `0x4c..0x6c` | Interpolate source coordinates v4/v5 before the outer split. This does **not** initialize v6/v7. |
| `0xf0/0xf8` | `cmpx` narrows to bypass lanes; branch when empty. |
| `0x10c` | Bypass sample is explicit level-zero using v4/v5. Its output is v0..v3, not v6/v7. |
| `0x114/0x118` | Complement bypass EXEC within saved WQM; skip blur if none remain. No WQM expansion here. |
| `0x148/0x17c` | First writes to v6, under blur EXEC: reciprocal followed by scaled directional offset. |
| `0x184` | Save the blur-entry mask to s106/107 (physical VCC). |
| `0x1a0..0x1ac` | Build n=v12, per-lane coordinate increments v13/v14, initial integer tap v15=-n. |
| `0x1b0/0x1b4` | Narrow EXEC with signed tap<=n; leave when wave EXEC is empty. No re-enable of retired lanes before the backedge. |
| `0x1b8/0x1bc` | Convert old tap to float and increment integer tap, only for surviving lanes. |
| `0x1c0/0x1c8` | Write coordinates v6/v7 from that tap, increments and v4/v5. v7's first shader write is `0x1c8`. |
| `0x1d0` | `image_sample_a`, coordinates v6/v7, resource s0..7, sampler s12..15, return v0..3. No intervening WQM. |
| `0x1dc..0x1e8` | Accumulate live sample results; loop back at `0x1ec`. |
| `0x1f0/0x214/0x224` | Restore blur mask for normalization, then outer WQM mask, then original entry EXEC for export. These later restores cannot supply coordinates to an earlier sample. |

A lane which has sampled and then fails the next loop test retains **both last coordinate components**, last integer tap and accumulators. A lane bypassing blur never acquires either coordinate. A blur-entering lane leaving before its first sample has a pre-loop v6 value but no v7 write. However, **Z cannot coexist with an A lane in this shader's wave** under the documented ordinary-VALU rules. At0x158 the scalar signed count C=min(inputCount,97) is wave-uniform. Raw0x188 has SDWA source0/source1 absolute modifiers (the inherited formatter misleadingly calls it dpp249): it computes max(abs(v3),abs(v6)), not a cross-lane shuffle. Then n=floor(0.5*min(ceil(that value),float(C))). The maximum is nonnegative or NaN; `V_MIN_F32` returns the non-NaN cap for a quiet NaN (even a signaling NaN from max is quieted before this min). Thus C>=0 gives 0<=n<=48 everywhere, and C<0 gives a negative finite n everywhere. Since -n is representable, the first signed -n<=n test succeeds throughout the blur mask or nowhere. Source: RDNA2 guide printed pp132–133 (`V_MIN_F32`/`V_MAX_F32`) and pp265–266 (SDWA modifier fields), actual raw0x188 plus0x194/0x1a0/0x1ac/0x1b0. Z/A table rows are retained as explicitly unreachable symbolic cases, not selectable shader paths. This removes one conservative seed concern, **not** the outer-O or retired-P problem.

AMD's EXEC definition (primary [RDNA2 guide, printed pp13–14](https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf#page=21)) masks vector execution; WQM expands four-bit groups (printed pp111–112). That establishes masked-write retention. It does **not** specify what the texture unit does with never-written operands of opcode0xa0.

## Componentwise derivative obligations, not whole-quad poisoning

Let each quad lane carry a pair of source coordinate states at the dynamic `0x1d0`:

| State | u=v6 | v=v7 |
|---|---|---|
| A: currently sampling | current tap, defined | current tap, defined |
| P: sampled previously, now parked | last tap, defined | last tap, defined |
| O: outer bypass | no established value | no established value |
| Z: blur entry, zero samples | pre-loop offset, defined if its inputs are defined | no established value |

Defined here means a source value is established, **not** finite. FP nonfinite behavior is an additional obligation. For any specified subtraction `coordinate[b]-coordinate[a]`, each component is established iff that component is established at both endpoints. Unrelated coordinates do not erase this obligation.

`conditional-components.tsv` exhaustively lists the 256 active-lane/state combinations for two **candidate**, NOT proved, pairing models:

* Coarse candidate: dx uses lanes1−0, dy lanes2−0 for every member.
* Fine candidate: horizontal endpoints0/1 or2/3 according to row; vertical0/2 or1/3 according to column.

These assume a candidate ordering0/1/2/3=upper-left/upper-right/lower-left/lower-right; that PS5 lane ordering is itself unproved here. They are alternatives demonstrating exactly what source fact is missing, not permission to pick either. For `AOPP`, lane0's dy components are established while dx depends on O. For `APPO`, candidate coarse derivatives for lane0 depend only on established A/P coordinates; the unrelated O at3 cannot justify dropping the whole quad. The symbolic `AZPP` row has established dx.u but not dx.v; it is marked unreachable by the zero-trip proof above. A partly established derivative does not mean a partly established texel result: implicit LOD can depend on all four gradient components, so one uninitialized dependency can affect the complete sample. The table records this separately from operand-definedness. All-A/P pairs must preserve last-register values, not recompute parked coordinates for the current tap. Replacing P with freshly advanced or base-v4/v5 values changes established contributions even when a different component has an uninitialized dependency.

## Primary-source limits: the missing contract is real

1. **AMD RDNA2 guide**, 30-Nov-2020, SHA-256 `22aec03f2706dba2e148ffde1f3a25d5cdd42c71a96f95240aeb48d995d44795`: printed pp69–78 cover address/sampler layouts; pp219–221 list MIMG opcodes. Opcode0xa0 is absent; the suffix table omits `_a`. These sections do not give exact implicit lane pairs or a never-written-source result rule, nor the PS5 opcode's complete address count/layout. The internal `mem/compute_lod.rs:3–6` coarse-pair assertion has no primary citation and cannot fill that gap. `mem/model.rs:659–661` expressly marks PS5 gfx1013 unverified. AnyPS5's PC measurements are not console evidence.
2. **AMD PAL**, pinned `c5e800072a32f68b6ccc4422936d96167c6e0728`, [gfx10_sq_ko_reg.h:497–563](https://github.com/GPUOpen-Drivers/pal/blob/c5e800072a32f68b6ccc4422936d96167c6e0728/src/core/hw/gfxip/gfx9/chip/gfx10_sq_ko_reg.h#L497-L563): declares a derivative-adjust descriptor layout, with enable at word2 bit31 and values in word3. It does not identify PS5 opcode0xa0 or say it uses this layout. A matching name is insufficient.
3. **Offline Microsoft GDKX 261000** `dxc-xbox-intrinsics.md:1048–1056,1662–1688`: helper/quad participation and Scarlett's uniform S1.6 2x2 gradient matrix. `dxc-xbox-extensions.md:153–158` describes explicit coarse-gradient sample forms. Neither defines the PS5 instruction, nor distinguishes its implicit coarse/fine pairs. SDK headers/docs were inspected offline only; hashes in provenance. No SDK code was added to runtime.

Actual PS27 sampler at `0x1d0` is s12..15 = `[0x92,0xfff000,0x06500000,0]`. s15 was initialized at`0x60` and never overwritten; bypass builds s8..11 only. Normal S# interpretation gives clamp-to-edge, normalized 2D coordinates, bilinear XY min/mag, point mip selection, max anisotropy1 and zero bias. The PAL derivative-adjust enable bit is zero. **This is not proof that zero `_a` means identity adjustment:** the Scarlett matrix's all-zero bytes would describe a zero matrix if enabled, and a descriptor schema alone does not tie the PS5 opcode to that enable bit. No ballot exists in this sampler; the separate single-sample-ballot option does not resolve this sample's derivative inputs.

## Conditional native prescription — blocked until the source fact lands

This is the exact implementation seam for the parent shared shader owner, not a green implementation request:

1. Keep `exec/plan.rs:1534–1564` refusal for ordinary unproved loops. Any new admission must carry a source-pinned proof object naming PS27 code/header, the sample PC, resource/sampler layout, original mask regions, initialized coordinate components and actual derivative pairing. Never infer it from ordinal alone or from selected stage lowerability.
2. Preserve EXEC-predicated VGPR writes, including v6's pre-loop value and v7's lack of a write on O/Z. Keep retired P lanes' coordinate bits unchanged. Keep v15 increments and accumulation writes masked. Do not execute coordinate arithmetic for parked lanes to make the proof pass.
3. Schedule the derivative operation for a quad-uniform cohort until the last live quad member leaves; no lane-local outer arm/exit may skip a needed parked coordinate contributor. Existing `ctx.rs:475–527` is the scheduling seam. Prove scalar operands invariant for the loop, fixed leased image/sampler descriptors, no side effects on parked lanes, and no cross-quad dependency before replacing a wave-wide exit with a quad-any exit. A subgroup64 requirement alone provides none of this.
4. Once primary pairing is known, evaluate it on **the dynamic v6/v7 register snapshot**, not Grad(v4,v5), no fixed LOD. Use an explicit-Grad native sample if necessary to pin source pairing rather than trusting native implicit derivative policy. Source `_a` adjustment must be proven disabled/identity or implemented with its actual proved semantics.
5. Do not reuse `compute_lod::inactive_quad_coords_undefined` or its whole-quad-undefined admission for PS27: it is not this component/lifetime proof. Never map an uninitialized coordinate to the builder's zero default. Do not replace an entire mixed quad/result with undefined data. A source-authorized unconstrained-value model would need its own provenance, lifetime/consistency and SPIR-V legality proof; no such permission is established here. Preserve every established subtraction and parked-lane contribution regardless of other undefined components.
6. Vulkan quad convergence and helper inclusion are separate target obligations. Pinned Khronos `Vulkan-Docs` `5adf3d5f0c06dabf6c532aa263d2dcade334341a`, `chapters/shaders.adoc:3839–3913` and `textures.adoc:1347–1402`, specify the target derivative/control-flow rules. Enabling `QuadDerivativesKHR` is not a source operand-initialization proof. Feature enablement, full-quad execution and descriptor validity must be checked independently.

## Parent regression obligations (not executed here)

* Re-extract the actual PS27/VS3 pair and reject changed header/code identities; unchanged PS26/30/31/423 receipts do not substitute for PS27.
* Exercise O/Z/P/A per-component states, including the examples above, every source-proven horizontal/vertical pair, lanes0..3, and second Wave64 half. Include input nonfinites and the actual producer's tap-count limits. Never assert full-quad undefinedness solely from one O lane.
* Parse emitted SPIR-V CFG and dataflow: parked lanes keep old coordinate bits, no speculative MAD or tap increment, live samples do not skip a required partner, no default-zero seed, exact Grad pair sources if explicit gradients are chosen. Check source sampler adjustment separately from loop schedule.
* Lower source actual stages and use static `spirv-val` under the exact advertised features. Validation success is structural evidence, not proof of derivative equivalence. Numeric/GPU comparisons, if later authorized at integration, must be genuine and separately reported; none was run here.
* Negative fixtures retain rejection for unknown `_a` state, descriptor changes, side-effecting/nested loops, unproved launch layout and coordinate lifetimes. Add positive fixtures only for the precise proved extension, not a blanket seed-check deletion.

## Source prerequisite disposition and resumed primary audit

The completed prerequisite is `b06865f769b6f96de995cd494be29a26da24bb79` followed by `676dc2f4e9cc359a54f6fe8b18eb61ace13251d8`, on branch `skylinevice/t_0570989b-prove-ps27-selected-sampled-source-const`. Its nine evidence files live in `crates/sv-shader/evidence/ps27-source-closure/`; consume that branch tip, not only the first commit. This task reads the immutable Git blobs without editing that separate owner's directory. The new JSON pins five prerequisite blobs, copies its explicit gaps, and requires the named source key/sample site/opcode. Reproduction requires that Git object to be available; preserve the prerequisite commits when integrating.

Original scene/post/private/working/output/HDR descriptions request one mip and derive default T# base=last=0. This does not cover every explicit C/temporal/ordered-UI alias or prove pixel initialization/uniformity. More importantly it does not define PS5 opcode A0's result for never-written/nonfinite neighbor operands with adjustment disabled. The sampled colour source and the outer predicate's spatial mask are different semantics. The prerequisite found no invariant closing derivative influence or all-quad participation. Its detailed CPU evidence remains useful but **does not authorize PS27 lowering**.

A fresh independent primary source was inspected after resumption: AMD GPUOpen's [machine-readable ISA](https://gpuopen.com/machine-readable-isa/), August2026 archive `AMD_GPU_MR_ISA_XML_2026_08_06.zip`, ZIP SHA-256 `82404f1126761b7877595b622afa7e1f311f2f41e89a3abe9aaf8ad045c082e2`. RDNA2 XML member SHA-256 `d671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7`, internal release2026-02-20/schema1.1.1. RDNA1 member SHA-256 `f60248605e8c4cb9ae29130ce3114142467d953a3f1c57a1b0ca6d8de014e722` was also checked to avoid relying on only one public architecture family.

`audit_primary_xml.py` directly hashes the original archive/header/code and decodes the instruction field values from the actual member at1D0, not reconstructed formatter text. In the pinned RDNA2 XML:

- Lines3122..3133 define OP as low7 bits at18 plus high1 bit at0. The source therefore really encodes OP160/A0; masking to only the low field would incorrectly turn it into ordinary IMAGE_SAMPLE. A16, D16 and NSA are all zero. The public field interpretation does not itself establish PS5 semantics or the full address operand count.
- The complete ENC_MIMG inventory has130 entries. Each NSA1/2/3 variant also has130. None defines opcode160/A0 or IMAGE_SAMPLE_A. The RDNA1 equivalents each have128 entries and likewise omit A0. This is a bounded negative source result, **not** a claim that the actual PS5 instruction is invalid.
- RDNA2 XML line40391 names opcode162/A2 as IMAGE_SAMPLE_D_G16. It cannot be used to infer A0 is a universal adjustment alias or that its layout equals ordinary SAMPLE. No such generalization is made.
- RDNA2 XML7684/8559 describe FI on VOP1/VOP2 DPP16 **VALU fetch**, not texture implicit derivatives. These are explicitly classified as not applicable; importing their inactive-zero/fetch rule into MIMG would be a category error. PS27@188 remains SDWA, not DPP.

Reproduce the new audit (CPU-only evidence collection, not a test suite):

```sh
curl -fL https://gpuopen.com/download/AMD_GPU_MR_ISA_XML_2026_08_06.zip --output target/amd-isa.zip
py -3.12 -B crates/sv-shader/evidence/ps27-derivative/audit_primary_xml.py
```

Only metadata is written. Shader payloads, SDK/header content and the XML/ZIP are not committed. The initial reviewer independently checked the original130-entry RDNA2 census, split-field decode, source pins and prerequisite blob hashes. Citation spans, DPP-only exclusions and explicit capability disposition were corrected from that review; the final collector was rerun. No claim is made that the reviewer approved shader acceptance or reviewed a runnable lowering.

### Exact blocker and resumption contract

`PS27-PARTIAL-EXEC-LANE-PAIRING` and `PS27-A-DISABLED-UNDEFINED-GRADIENT` remain blocking. No available consulted primary reference identifies the complete PS5 A0 operand layout, exact derivative partners, inactive/never-written consumption rule and disabled-adjust/nonfinite result rule. The complete native prescription above is still **conditional**, so implementation is not authorized.

Unblock only with an available authorized PS5 compiler/SDK description establishing that contract, an explicitly authorized PS5 hardware result contract of equivalent authority (not a fabricated witness or PC measurement), or a new source-pinned producer invariant removing every missing dependency while preserving defined parked contributions. This is missing evidence/capability, not a technical decision or question for the user. No GPU execution is authorized by this task.

The already-linked specialist prerequisite was actually executed and its source-only route did not close the gap. Do not create another copy of that same producer search or circulate the same PDF/PAL/Scarlett comparison without new evidence. `t_e41483b0` must not complete and release `t_005990f5` as though this proof succeeded. Keep the existing source-coordinate seed refusal and downstream PS27 acceptance gate unchanged.
