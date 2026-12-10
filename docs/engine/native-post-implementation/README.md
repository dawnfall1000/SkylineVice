# Native temporal/post implementation checkpoint — NOT complete

Task `t_5586e7e1`, coherent baseline `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`.
No legacy context-mirror branch imported. No title boot, GPU run or test execution.
This checkpoint does **not** release the required post-output prerequisite.

## Implemented code

All runtime additions are confined to `crates/skylinevice-arena-host/src/post/native_post/`:

- `history.rs`: coherent leased render/output/optional history banks; initial write/read=0/1;
  exact engine-event rotation; normal-recorder sequence publication separate from submit;
  previous-history-to-output source lease; explicit real-completion admission; generation
  replacement/retirement; escaped leases block slot overwrite. Owner instance identity prevents
  counter reuse after owner reconstruction. Missing first-use contents refuse rather than sample
  uninitialized history. This does not allocate title banks or install lifecycle hooks yet.
- `tuple.rs`: seven initialized fields (56 bytes, not an invented eighth qword); each encoded blur
  draw publishes `(D,E,F,A,B,C,None)`. Main wrapper `G ?: A` and sampled source `G ?: C ?: A-default`
  are distinct. A second draw after a prepass samples new C (old F) when present, not necessarily
  new A (old D). A refused later draw preserves an already-recorded prepass permutation.
  The typed recipe model covers recovered techniques 0..3, **not all BlurFilters variants**.
- `compute.rs`: actual mounted-FXDB effect/technique/relative-pass selection, shared side-record
  link and ISA/SPIR-V lowering, native pipeline/layout/immutable descriptor-set allocation,
  native resource/constant/sampler validation, and Vulkan compute command encoding. It retains
  device/readiness/pipeline/pool/resource leases, returns an encoded-dispatch receipt, and never
  claims that submission or recording equals GPU completion. No fixture shaders/assets or guest
  renderer mirror are used.

`compute` requires owner-attested actual buffer/image/view/sampler creation facts and exact native
recording dependency/initialization proofs. There is **no producer in this checkpoint that mints
those proofs**. Image access setup remains with the existing resource owner; compute does not add
transitions or initialize tracker contents. The existing `tracked_runs` accessor can reap deferred
removals, so preflight is not advertised as a globally side-effect-free registry read.
Buffer histories union all outstanding writers and readers across submissions; accepted prefixes
must be committed immediately and only never-submitted suffix state may be rolled back on abort.

`PostFrame` is still the earlier view/temporal-only carrier. Required PO-16/20/25/27 recorders remain
absent and `RefuseOutput` remains in force. No service is falsely registered as a completed pass.

## Static seams closed/corrected

### Exact history event

Original ELF `0626AB70..0626AC24` (disassembly in `history-rotation.asm`):

- `0626ABA2` loads `B3D2138` (`ActiveReconstructionOwner`).
- `0626ABC3` checks non-null.
- `0626ABC8` compares raw `B3D2140` against zero; nonzero skips.
- `0626ABD4` invokes vtable `+0x88`, TAA2 slot17 / `062ED4E0`.

`062ED4E0` writes `write=1-old_write; read=old_write`. Never rotate on native submit.
Parent installer delta: route only the verified selected native TAA2 owner event to
`TemporalHistory::on_frame_bank_update_0626ab70`; keep other CPU frame-bank operations and
non-native owner dispatch intact. Resource init/reconfigure/removal must call replace/retire.
No installer was edited here.

### Blur tuple

Original ELF `062A1F35..56` proves sampled alias C is used whenever G is absent and C exists;
there is no caller Boolean suppressing C. `062A2554/2557` proves technique1's final variation is
`9*zero_extend(raw_byte)+2`, not a normalized Boolean. `062A2AC6..2AEE` proves the seven-field
permutation after the actual draw. Techniques0/1 prepass flag is parameter+0x80 bit0, recipes9/10;
there are other BlurFilters variants beyond this restricted typed model. Outer final-destination
CFG closure is still incomplete.

### Historical exposure label is not an exposure-feedback contract

`01FED3A0` selects effect at owner+39088. `029A0700` publishes **postfx_lut** there.
`03F70BFB -> 03F709C0` creates primary 33-cube root+40648 / companion+40656.
Its embedded records are the color/HDR/UI LUT bakes through `062A9550`; `CD260F8` is a LUT backing
publication on that path. Do not invent exposure ping-pong based on the historical function label.
Actual `avgLuminanceCompute` resources are separately created at `029936B0` under `01BC5CB0`;
complete exposure feedback writer/last-consumer/destructor ordering is still unclosed.
`contracts.tsv` and `temporal-detail.md` were corrected, not merely an addendum.

## Mounted selected-stage evidence

`fxdb_inventory.py` mirrors the existing `sv-effects` SGD5 framing, reads the local **1.0 reference**
`F:/GTAVIPS5/shaders.rpf` slice `0x40000`, length `0x0E900DBF`, and writes names/indices/side-record
metadata only. No shader payload is published. This is not a claim that the selected live1.002
catalogue has the same publication identity. The decoder consumed 244321722 of244321727 bytes
and verified the 5-byte `0100000000` trailer, finding912 effects and six requested effect records.
Input slice SHA256: `e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9`.

- TAA2 ordinal761, technique TAA2/hash688111F6: resolve recipe0=CS2640;
  PrepareFrameStats recipe6=CS2644; sharpen recipe8=CS2645.
- TAA2U ordinal762, same technique: resolve recipe0=CS2646; recipes6/8 share2644/2645.
- postfx ordinal222, PostFx/hash6E413D11; full selected metadata is in `fxdb-selected.json`.
- postfx_lut ordinal224, avgLuminanceCompute ordinal4, BlurFilters ordinal10.

Historical r43 census reports lowering failures for CS2640/2644/2646. Later decoder changes exist;
**current lowering success was not re-executed**. Recipe identity alone is not a supported native
pipeline, reflected access closure, first-use validity or output witness.

Reproduce metadata (CPU Python analysis, not a title or GPU test):

```sh
py -3.12 docs/engine/native-post-implementation/fxdb_inventory.py \
  F:/GTAVIPS5/shaders.rpf target/post-native-evidence/fxdb-selected.json \
  --offset 0x40000 --length 0x0E900DBF
py -3.12 docs/engine/native-post-implementation/scan_elf.py --start 0626AB70 --end 0626AC24
```

The RIP scan mode emits candidate decodes, including possible overlapping instructions; it does
not itself prove instruction boundaries. The contiguous disassembly above starts at a verified
function entry. `capstone` is installed in `py -3.12`, not in the Hermes language-server environment.

## Verification and independent review

- Private `cargo check -p skylinevice-arena-host --lib --tests`: passed after actual compile fixes.
  Final gate uses native `CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_5586e7e1/target/check`,
  serial CMake, no shared caches. Existing repository warnings remain.
- Added47 unit cases: compute24, history10, tuple13. Authored and compiled, **not run**.
- Two independent Codex review passes rejected the preceding compute versions. Corrections
  include RMW image accesses, actual view/buffer/sampler facts, full frame identity, deferred
  initialization versus layouts, lease drop order, source alias selection and counter reuse.
- The second review's remaining P1 points (disjoint writer unions, effective view usage/swizzle,
  accepted-prefix rollback) were corrected by the parent and recompiled. There is **no independent
  post-correction approval**. The conservative SPIR-V use scan still has false-positive read
  classification when a literal happens to equal a resource ID. No unsafe permission to omit an
  actual read is inferred, but fresh write-only outputs can be refused unnecessarily.
- Parent/QA commands after source integration, **not executed in this task**:
  `cargo test -p skylinevice-arena-host --lib native_post::compute::tests -- --nocapture` (expect24),
  analogous `native_post::history::tests` (10) and `native_post::tuple::tests` (13).
  Check actual nonzero counts; compile success is not a test result.

## Exact remaining implementation frontiers — task blocked

1. Reconstruct the branch-selected176-byte temporal input and BOTH distinct208-byte constant
   producers from actual selected camera/scheduler/settings state. The normal recipe6 first-use
   read/reset behavior must be proved from the selected shader; no dummy initial history.
2. Join actual native image/view/constant/sampler producers to each selected reflected resource
   path, including3D LUTs, sampler banks/arrays, storage formats and partial residency. Current
   compute refuses unsupported contracts and existing owners do not mint its dependency proofs.
3. Implement the exposure feedback chain under actual avgLuminanceCompute, not the mislabeled
   LUT method: complete creator, writer, last consumer, reconfigure and teardown relationships.
4. Close ALL selected branch-specific post tuple mutations/attachments through PO16/20/25/27,
   including secondary/HDR alternatives and indirect blur variants; instantiate actual raster and
   compute recorders, not parity labels or scalar descriptor-index uploads.
5. Extend PostFrame with the real leased resources/tuple/history and actual selected access sets,
   then drive existing frame/output owners. Keep BF0E1D0, E7BBB58[index], HDR/secondary alternatives
   and AFAEDF8/v205 overlay distinct. World/tonemap must already exist before ordinary UI blending.
6. Parent-owned installer/lifecycle delta and accepted-prefix/completion integration; independent
   review and actual selected shader/device execution, plus ordinary/secondary/HDR/resize/reload/
   failure tests. Reuse REGULAR_TARGETS and startup_composition; do not add another compositor.

These are unclosed engineering contracts, not a request for the user to choose architecture.
Do not boot, release the gameplay prerequisite, or call this complete T5/native post support.
