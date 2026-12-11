# Native lighting CPU producer — t_cd58d72d

## Delivery and limits

The CPU implementation is complete for the supplied native N1 producer contract:
nonempty gathers now produce the complete512-byte numerical record and all eight
optional planes, not an unconditional refusal/default record. No static numerical
or resource2-selection diagnosis remains open. This does **not** install the
runtime owner, validate a rendered world or complete lighting. Integration and
actual parent-run validation remain t_733921fd and its review/parent graph.

Base: coherent7cefa165 + prerequisite9a803cf3 + CPUcheckpointcbe3885d;
recipe prerequisite8d7a9ad6 was cherry-picked as8bde027c. All delivered changes
are within `post/native_lighting/**`; no native_post, geometry, RT, installer,
shared-interface or final mod.rs changes. No main-tree or wk-r57 source edits.

## Implemented contract

- Reverse gather/filter,384 accepted rows, independent source bitsets, exact
  original CPU-only sort via SysV48-byte closure/32-byte opaque-transport rows.
  The original primitive defines tie/NaN/max-fold visitation, not total_cmp or a
  synthetic ID ordering. Singleton pre-fold remains separate and exact.
- `cpu_helpers::OriginalCpuHelpers`: actual typed calls to build-resolved
  E414F0 and01FA93A0 CPU leaves and executing-base sincos. Preserves source
  pointer/a2/dirty/cache semantics, angle multiplication and distinct sine/cosine
  outputs. Unsafe constructor requires the original live CPU publications and
  same producer exclusion interval; no renderer context or padded root.
- `numeric_kernel.S` implements all512initialized bytes/eight planes, instruction-
  ordered from the completed source recipe; native-only light/args/environment
  reads, output/stack writes, mathematical constants, no calls/guestTLS/console
  indices. Both+30store arms are adapted; +34 remains numerical. No original
  C90510 call or post-clearing. See numeric_kernel.md for checked SEH adaptation.
- `NumericEnvironment` is captured in `GatherInputs` under ProducerBorrow,
  carried by SortedGather; camera bits are checked at gather AND prepare. It is
  a compact numeric snapshot, not renderer-thread state. Numerical FP controls
  are not changed. Intrinsic/instruction order is exact on the executing host;
  RCPPS/RSQRTPS seeds are hardware approximations, not a cross-vendor PS5-capture
  bit-equality claim.
- `deferred_numeric_args` uses **pending history transaction slots**, actual
  E414F0 slot, light30C, dimensions/mode, original override/source/list/depth/class
  gates. Only bytes2A/2B/2F/30 initialized0 by this deferred caller are fixed;
  direct emit_numeric accepts actual other-caller selectors/frame-index values.
  Indexed source halves are bounds-checked against the976-byte record.
- Resource0/1 select before heap arithmetic with original null/residency gates,
  u16dimensions/mode. Resource2 snapshot is acquired **once per nonempty batch**,
  retaining a single scene generation and all its slot owners until selection.
  CPU code implements base/profile100/profile80/last-active-key override plus
  CPUflags26 scheduler bank; missing selected slot is error, neverNone/fallback.
  Explicit AccelerationPointer16 versus separately proved SampledT32 domains,
  scene/publication/slot provenance. BE77800 snapshot byte must equal the gather
  override byte. `R:Clone` clones retained ownership, normally Arc, not a raw GPU
  handle with no lifetime. Unselected leases drop; selected clones survive in
  the batch. Provider snapshots/resolves existing owners, not new registries.
- Bins preserve f32 reciprocal then multiplication and SSE operands, inclusive
  intervals and f16RTZ footer. Exceptional source range gate now follows original
  `062F7606..7615` **before** final address clamps, then `CMOVLE` at763A yields
  `hi=max(far,lo)`: positive-near/NaN-far skips; (0,NaN)/(NaN,NaN) write bin0.
  No invented NaN refusal. Exact transfer0x1002, no extra uncopied halfword.
- Separate0x30flags, four136-byte proxy buckets, duplicate-last-wins history
  including-1, pending flip/reset/abort/stale/foreign checks remain intact.
- Uploads validate384x512capacity, exact512*n prefix, frame/child/alias generation
  and complete bound-consumer admission tokens. Unknown selected readers may
  not see shared N1. Upload plans borrow leases; recording/submission completion
  retention and atomic final history commit belong to integration/GPU owner.

## Exact parent hooks and call order

Integrator adds once (the temporary compile registration was restored):

```rust
#[path = "contracts/interface.rs"]
pub mod interface;
pub mod worklists; // automatically includes cpu_helpers.rs
pub mod light_numeric; // includes numeric_abi.rs and global_asm numeric_kernel.S
pub mod light_resources;
```

1. Acquire real buffered title array/camera/config/thread flags/scene+source
   tables under the title producer's real exclusion interval. Resolve CPU sort,
   slot/radius/sincos symbols by build, not raw original ELF VAs. Construct
   `ProducerBorrow::new(sort, &inputs, &mut interval)` and, if retaining the
   helpers, `OriginalCpuHelpers::new(actual_array, snapshots, symbols, lanes)`
   under their explicit unsafe obligations. No CPU generation may retire while
   original sort/helpers read it. Owned snapshots alone are not this exclusion.
2. Implement `SourceResources<R>` storage hooks:
   `lookup_resident(key,tree) -> Result<bool,ResourceError>`,
   `resolve_view(object) -> Result<ObjectView<R>,ResourceError>`,
   `resource2_snapshot() -> Result<Resource2Snapshot<R>,ResourceError>`.
   The snapshot has frame/scene identity+publication, exact runtime gates,
   schedulerindices, overrides and retained slots(base/profile100/profile80/
   then overrides). Selected slots carry Resource2Provenance. No descriptor
   ordinal or AS-to-image cast. Actual AS readiness/build completion must be
   part of the existing retained native owner.
3. `gather_and_sort(&mut borrow, &mut provider, &mut helpers)` returns
   `SortedGather<R>`. Resource2 snapshot is lazily acquired once here, not once
   per light. Input/profile/CPUstate bits refer to this same interval/frame.
4. `prepare_batch(gather, &history, manifest)` returns
   `PreparedLightBatch<ResourceLease<R>, PreparedWorklist>`. Nonempty is now
   implemented. Numeric/resource/proxy failure drops temporaries; history stays
   untouched. Native numerical backend requires Windowsx64 AVX2/FMA/F16C/BMI1/
   BMI2; unsupported backend returns explicit error, never a successful empty.
5. GPU owner completes actual N1 consumer preflight (all shared readers or checked
   private binding), then `prepare_uploads(&batch, &targets, admission)` returns
   exact four writes. Keep resource and target owners through every selected or
   escaped consumer and completion, not just map-bank flip or CPU return.
6. Consume the noncloneable `batch.history` via `history.commit` **once** after
   complete selected producer submission acceptance. Dropping/abort never flips.
   This CPU card does not invent the GPU integration transaction coordinator.

## Real verification (no execution of fixtures)

- Source/CFG/constants/fixed-stack audit passed:2125source labels,2239native
  instruction lines,329branches, all branch targets closed; constant bytes equal.
- COFF assembler and llvm-readobj show static .pdata/.xdata,440-byte allocation
  and all six saved nonvolatiles; no body pushes/pops. Library/test linker also
  includes the same global_asm. Production ABI has compile-time offset assertions.
- Standalone production rlib and66-fixture executable linked with-Dwarnings.
- Final explicitly native-path private host `cargo check --lib --tests`,
  `cargo build --lib`, and `cargo test --lib --no-run` all exited0 with temporary
  registration. Existing host warnings remain; no claim of warning-free crate.
- Cross-family Claude first review approved kernel ABI/stack/inputs/field decode;
  its bins finding was corrected. A second targeted final review approved bin
  source semantics, once-per-batch scene capture, identity checks and actual CPU
  helper adapter. No blocking findings remain. See cpu-review.md.

An earlier check used MSYS`$PWD` in CARGO_TARGET_DIR; Cargo interpreted its /d/
path as D:/d/... . That was a private compile-cache path mistake, not a main-tree
source change. Final checks were rerun with the explicit native workspace cache
below. Do not copy the earlier `$PWD` command from historical comments.

Reproduce compilation from this worktree (NO test execution):

```bash
P=crates/skylinevice-arena-host/src/post/native_lighting
python "$P/cpu_kernel_audit.py"
rustc --edition 2024 -D warnings --crate-type lib --crate-name lighting_cpu   "$P/cpu_compile.rs" --out-dir target/cpu-lighting-private
rustc --edition 2024 -D warnings --test --crate-name lighting_cpu   "$P/cpu_compile.rs" -o target/cpu-lighting-private/lighting_cpu_tests.exe
# After the integrator registers the three production modules once:
export CARGO_TARGET_DIR='D:/SkylineVice/.worktrees/t_cd58d72d/target/private-host'
cargo check -p skylinevice-arena-host --lib --tests
cargo build -p skylinevice-arena-host --lib
cargo test -p skylinevice-arena-host --lib --no-run
```

**Parent-run commands (not executed here):**

```bash
# Exact one-test filters; rejects vacuous zero-test successes,66fixtures:
python "$P/cpu_run_parent_fixtures.py"   --binary target/cpu-lighting-private/lighting_cpu_tests.exe
# Or use the parent's registered host test binary from cargo --no-run:
python "$P/cpu_run_parent_fixtures.py" --binary <native-host-test.exe>   --module-prefix post::native_lighting::
```

`cpu-parent-fixtures.json` enumerates all66exact filters. Coverage includes layout,
scalar bounds/NaN, axes/half/type bits, all plane-prefix stops and sentinel tails,
signed-zero/NaN plane bits, slots/frame/mode/optional tail, capability/source
bounds, MXCSR controls, Windows unwind coverage, reverse-gather/tie/NaN transport,
original-helper SysV witness, flags/bins/history/abort, coherent resource2 gates,
profiles/last-match/scheduler banks, owner lifetimes and exact upload ranges.

Not executed: unit tests, original CPU helpers/sort, native numeric kernel,
GPU/window/audio/title. Witnesses are not an original-sort behavioral oracle;
production retains the exact original primitive, and the parent still validates
live build symbol/exclusion and original visitation. No rendered-world parity,
source-image completeness or installed GPU output is claimed by this handoff.
