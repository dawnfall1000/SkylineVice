# CPU lighting checkpoint — t_cd58d72d

**Task incomplete; do not admit nonempty lighting or mark this card complete.**
This is implementation of gather/sort transport, resource selection, proxy,
bins/flags/history and upload-range kernels, not a complete C90510 numeric port.
All changes are below `post/native_lighting/`. Base is prerequisite commit
`9a803cf3da5f139e95663c37db04b06825b94d8e` on coherent `7cefa165`.
No main tree, mirror, wk-r57, installer, native_post, geometry or RT changes.

## Implemented code

| Component | State |
|---|---|
| Reverse buffered-index gather, type/filter gates, accepted count <=384 | Implemented; SHIDWORD selection is explicit input; validates source spans |
| E414F0 dirty/slot/a2 operation | Typed CpuHelpers seam preserving the original CPU helper; no invented key-only cache |
| Resource0/resource1 source gates, CPU residency lookup, u16 dimensions/mode | Implemented before descriptor arithmetic, with requested object/lease identity checked |
| Resource2 | Mandatory SourceResources selection operation; selected resources remain typed/leased, including non-sampled domains; actual override/TLS adapter is integrator input, not a forced-off gate |
| Exact original CPU sort | SysV64 callback with 32-byte rows, count budget and by-value 48-byte closure; singleton pre-fold; no alternative sorting/tie/NaN rule |
| Scheduling interval | Unsafe ProducerBorrow constructor binds immutable native snapshots to the original live title array generation; !Send/!Sync; actual external title scheduling exclusion remains caller's explicit unsafe obligation |
| Proxy records | Four 136-byte buckets; types/variations/index roots exported; numeric geometry/tails/high-bit predicate implemented; 01FA93A0 and base sincos outputs stay explicit same-source helper inputs |
| Depth bins / two flag masks | Implemented exact 0x1002 / 0x30 / 0x30 ranges, f32 reciprocal*normalization and RTZ half footer; no extra last halfword |
| History | Existing coherent kernels selectively reused: pending transaction, old-bank lookup, duplicate last-wins including -1, empty flip/reset, abort/stale/foreign/version-overflow rejection |
| Upload plan | Serializes N1 without heap words; validates capacity and exact prefix, selected child/alias identity+publication, frame identity, preflight manifest identity; retains references to batch/target leases |
| GPU completion retention | GPU recorder's responsibility; plan is not a recorded step and CPU flip is not completion |
| Complete 512-byte numeric arithmetic / optional planes | **NOT IMPLEMENTED; nonempty prepare fails explicitly** |
| Runtime owner installation | Not installed; integrator owns mod.rs/passes.rs |

## Required unfinished numerical diagnosis / implementation

`contracts/cpu.md` establishes the N1 layout and corrected scalar clamps, but
not a full executable numerical recipe for the flag-dependent C90510 branches.
The original pseudoc at `target/pseudoc/00/00C90510.c:174–181` has a further
`flags124 & 0x200` branch with `qword_A3E9C98` and an indirect target rendered
`sub_0`; the provided interface carries no identity/effect contract for that
callback. This is a **pseudoc lead needing orchestrator ELF/REA verification**,
not a claim the source is lost or irrecoverable. Do not execute it or force its
gate off on this evidence alone.

A complete native packer also must translate all initialized numeric fields,
all eight 32-byte plane blocks and their active count, previous/current/aux slot
packing, dimensions/mode, frame-selected and optional-source inputs. The
current `light_numeric::emit_numeric` returns
`UnimplementedC90510NumericTranslation` for every nonempty record. It is an
explicit frontier, not an implementation of those fields. `prepare_batch`
propagates that error without committing history or publishing any GPU bytes.

Needed from the diagnosing orchestrator: identify the above callback's source
contract if reachable, finish the per-branch numerical inputs/store recipe
(including the known incorrect eflags pseudo-C), and then implement the numeric
port. A successful empty batch is not evidence that first-world lighting works.

## Integration API / order

Integrator adds exactly once:

```rust
#[path = "contracts/interface.rs"]
pub mod interface;
pub mod worklists;
pub mod light_numeric;
pub mod light_resources;
```

1. Acquire real buffered title inputs and the original producer scheduling
   interval. Acquire the original build-resolved sort symbol, not a hardcoded
   original ELF VA. Construct `ProducerBorrow::new(sort, &inputs, &mut interval)`
   under its documented unsafe invariants.
2. Call `gather_and_sort(&mut borrow, resource_provider, cpu_helpers)` during that
   interval. Snapshots and resource leases are owned on return; original roots
   are never patched to point at native memory. A copy/Arc alone is not a title
   borrow. CpuHelpers must preserve E414F0 dirty/a2 semantics.
3. Call `prepare_batch(sorted, &history, actual_consumer_manifest)`. This is
   currently supported only for empty gathered input; nonempty must stay gated
   pending the real numeric port above. History is still unchanged.
4. GPU owner validates actual selected consumers, including all shared-root
   readers if using a shared publication. It may mint the unsafe
   `SharedN1Admission::from_complete_preflight(frame, manifest)` only after that
   proof, or a recorder-private token after private binding validation. Tokens
   snapshot full pass/stage identities and cannot validate a different manifest.
5. `prepare_uploads(&batch, &targets, admission)` returns four exact transfer
   payloads/ranges. A private numerical buffer does not prevent bins/flags from
   using their original shared roots. Never call this output GPU execution.
6. GPU owner retains the batch resource leases, target aliases and upload pages
   through every selected/escaped consumer completion. After complete selected
   producer admission, consume `batch.history` via `LightHistory::commit` once.
   Dropping/aborting it never flips. No independent commit at sort time.

## Authored fixtures and real compilation

`cpu_compile.rs` is a dependency-free compile/test root only, never a new host
registrar. It compiles the production modules plus their test modules. There
are 48 test functions: 25 reused history/bin/flag fixtures and 23 new CPU/resource/
proxy fixtures. None were executed.

Fixtures cover sizes/offsets, empty and counts 1/32/33/41/42/384, reverse filter
and capacity, signed zeros/NaN transport, SysV aggregate and count-budget call
contract, singleton pre-fold, descriptor-independent scalar edge cases with
actual source-presence toggles, f16 conversions, proxy flags/buckets/tails,
source dimensions, selected-resource failures, exact transfer ranges and child/
manifest coherence, duplicate history/abort/no-flip.

**Limits:** ABI witness functions are explicitly not a replacement original-sort
oracle. Original introsort permutations, comparison/max-fold visitation and
budget fallback were not executed or differentially validated. Their production
contract is preserved by calling the exact original primitive, not by using
Rust sort/total_cmp. Full C90510 numeric/plane regression fixtures and live
resource adapters are still outstanding along with their implementation.

Actual checks, all successful:

```bash
# Private production-module library compile (exit 0)
rustc --edition 2024 -D warnings --crate-type lib --crate-name lighting_cpu \
  crates/skylinevice-arena-host/src/post/native_lighting/cpu_compile.rs \
  --out-dir target/cpu-lighting-private
# Test binary compiled, NOT executed (exit 0)
rustc --edition 2024 -D warnings --test --crate-name lighting_cpu \
  crates/skylinevice-arena-host/src/post/native_lighting/cpu_compile.rs \
  -o target/cpu-lighting-private/lighting_cpu_tests.exe
# Full private host library/test-target check (exit 0); also repeated with
# temporary module declarations above, then restored mod.rs before handoff.
CARGO_TARGET_DIR="$PWD/target/private-host" \
  cargo check -p skylinevice-arena-host --lib --tests
```

Parent-run commands (not executed here):

```bash
./target/cpu-lighting-private/lighting_cpu_tests.exe --test-threads=1
# After integrator registers the three production modules:
CARGO_TARGET_DIR="$PWD/target/private-host" cargo test \
  -p skylinevice-arena-host --lib post::native_lighting::worklists::
CARGO_TARGET_DIR="$PWD/target/private-host" cargo test \
  -p skylinevice-arena-host --lib post::native_lighting::light_numeric::
CARGO_TARGET_DIR="$PWD/target/private-host" cargo test \
  -p skylinevice-arena-host --lib post::native_lighting::light_resources::
```

No unit tests, original CPU helper, GPU/window/audio fixtures or title were run.
No first-world integration or shader numerical parity is claimed.

## Review disposition

Read-only Reviewer-Claude review was performed. Nested test import errors were
fixed to use `super::super`, resolver object identity is now checked, N1 proof
is coupled to the exact pass/stage manifest, private-record binding no longer
requires private bins/flags, and the vacuous presence loop was replaced with
real source-selection cases. Production modules/test targets recompiled.

Two review suggestions conflict with the already supplied source:
`062F6D30.c:2914` has `vmaxss xmm0,xmm0,[0.01]` (radius first, floor second;
NaN becomes floor); `:753` and `:771–779` explicitly check resource-object
pointers before extraction. Those original null/predicate/max semantics are
retained. A selected non-null unresolved view still errors, never becomes absent.
Resource2 may legitimately be sampled or a different typed domain, and resource
publication generations are not equated to an unrelated frame number.

No second independent post-fix approval, test execution or runtime acceptance.
