# Closed C90510 numeric/plane diagnosis — implementation handoff

Baseline: coherent `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`, prerequisite
`9a803cf3da5f139e95663c37db04b06825b94d8e`, CPU checkpoint
`cbe3885d21d27f954907f52540c4be867ca20e38`. All new work is under this directory.
This closes the missing static numerical recipe. **It does not install a runtime
owner, complete t_cd58d72d, establish GPU parity or complete lighting.**

## Implementation decision: exact native numeric kernel, not original C90510

Use `api.rs` and `numeric_recipe.S` as the implementation recipe. The latter is
an **executable, assembled native CPU-only translation**, with one source-VA
label per retained instruction. It covers the entire 512-byte initialized
result, not just resource scalars or a layout. It is intentionally instruction-
ordered rather than a re-association of the thousands of SIMD expressions in
the broken pseudo-C. `make_recipe.py` reproduces it from the original ELF.
`C90510.asm` and `C90510.instructions.json` preserve original instruction bytes;
`edits.tsv` lists numerical ABI/cut changes; `global-operands.tsv` pins every
original RIP source. `fields.md` and `output-stores.tsv` join all output fields.

The native function receives `out, light, NumericArgs, NumericEnvironment` in
SysV64 RDI/RSI/RDX/RCX. It loads the camera vector from the environment, has no
call instructions, no guest addresses or FS/GS access, and no console resource
inputs. Its constants are immutable mathematical data extracted from the ELF.
It is **not** copying or calling original C90510 in a loaded guest; it never
creates descriptors or erases indices after a console pack. Resource selection
is a separate native operation returning retained typed identities.

The arithmetic may be included via Rust `global_asm!` or assembled as a private
native object and called by Rust. This is the chosen exact implementation seam:
no reverse engineering remains for the implementation worker. A future Rust
intrinsic translation must match this whole instruction CFG, including NaNs,
FMA, reciprocal/rsqrt refinements and both +30 store arms; it is not required to
invent a second numerical algorithm now. Do not copy production files from this
card into unrelated renderer/RT owners. The CPU worker owns those integrations.

### Why a literal native numerical recipe

Original `00C90510..00C933B6` has 2,336 instructions. Its seven external-looking
calls are all direct VA0 diagnostic holes, not an actual dynamic target set.
Only the resource2 extraction is console-facing. Keeping exact numerical SIMD
inside a new native kernel avoids replacing hardware reciprocal estimates with
`1/x`, changing MAX/MIN operand order, folding NaNs differently or trusting IDA's
mis-recovered eflags. No dummy descriptor word is ever passed to this kernel.
The two unused args holes at +0C/+10 are not read and are not resource parameters.

The assembly is x86-64 AVX2/FMA3/F16C/BMI1/BMI2. Detect those features before use;
a missing capability needs an exact intrinsic/software implementation, not a
successful empty record. SSE4a INSERTQ16/16 is replaced by low16 insertion using
VPINSRW; there is no AMD-only instruction left. The native SysV calling convention
must be explicit on Windows (MS-x64 would corrupt callee-saved XMM6–15 and RSI/RDI).
The reference has no SEH unwind registration; the CPU worker must either provide
production unwind support for its native kernel or use the exact intrinsic form.
No FP control register is changed; preserve caller MXCSR/DAZ/FTZ/rounding.

## Typed runtime inputs — no loading-screen constants

`api.rs` is the authoritative proposed semantic API and compile-checked layout.

* `light: [u8;976]`: same-generation CPU light values. The native arithmetic reads
  numeric lanes only; original resource-object words are not interpreted. Snapshot
  during the producer's existing exclusion interval, before any source can retire.
* `NumericArgs`: actual engine/current/previous/aux slots, source lane30C,
  dimensions/mode, distinct source/override/depth/list gates and frame-half index.
  The full field-to-producer map is in `inputs.md`. Nothing forces the runtime
  frame index, profile flags, timecycle or source dimensions to a loading value.
* `NumericEnvironment` is a compact **numerical** snapshot, not an old renderer
  context. It has origin, ordinary CPU thread flags, six source configuration
  bytes, four CPU auxiliary-state scalar fields, colour/default vectors, packed
  world origin and the two timecycle numerical banks. It contains no command
  span, descriptor table, mirror, scratch arena or fake guest TLS.
* Keep all referenced scalar/vector **bits**, including signed-zero/NaN payloads.
  Environment capture and selected resources must refer to the same `FrameIdentity`
  and CPU scheduling interval as gather/sort/numeric preparation. An acquire fence
  alone does not make unsynchronized foreign writes safe.
* Source registry resolution still retains backing/view/AS publication generation,
  range and readiness/build completion through all consumers. A numeric snapshot
  or map-bank flip is not a GPU lifetime token.

## Callback diagnosis: the prerequisite's premise was a decompiler trap

`callback.md` has exact bytes, protection, relocation and publication evidence.
The instruction at C90613 is `E8 E8 F9 36 FF`, **direct relative call to VA0**.
It is not `call [A3E9C98]`, not a vtable dispatch and not a CPU-light callback.
A3E9C98 is a zero qword in file-backed GNU_RELRO. The complete executable RIP
reference scan finds no store or address publication to it; neither RELA table
relocates the cell or these callsites. Source target set is empty for this
pinned retail image. The flag124 bit0x200 numerical operation remains live and
is implemented in full; only the non-installed diagnostic hole disappears.
No source gate is patched in the title and no live callback is forced off.
A modified/instrumented build that publishes this slot needs a new build proof,
not a fabricated callback contract.

## Resource2 diagnosis and complete source selection

See `resource2.md`, exact original resource region in `C90510.asm`, and the pure
`select_resource2_slot` implementation in `api.rs`. The selected scene's actual
factory `014A2AA0 -> 0148C4D0 -> 0011FFF0` creates **16-byte acceleration-pointer
slots**, not textures (even though the auxiliary vtable has a sampled-texture
historical name). Never cast BE779F8 to an image handle. Preserve the native
scene/bucket owner and build/readiness completion; sampled T32 is a distinct
proved-owner case, not an assumption made from a numeric heap range.

Order is base0, optional profile1/2, then all matching enabled light-key rows
(last match wins), with the original CPU thread-selected scheduler bank. The
base presence gate is authoritative even when a profile/override exists.
Selected-but-unavailable is an error, not absent. Scalar +60 is computed
independently of every resource-presence branch.

## Exact implementation changes required in the CPU checkpoint

### light_numeric.rs

1. Replace `emit_numeric(&LightBytes)` refusal with
   `emit_numeric(&LightBytes, &NumericArgs, &NumericEnvironment) -> Result<NumericLightN1,NumericError>`.
   Wire the new native numerical kernel or exact intrinsics from this directory.
   Initialize and write all512 bytes. Keep shared `NumericLightN1` unchanged.
2. Do not call original C90510, supply dummy resources, or post-clear its output.
   Resource0/1 input extraction is removed at C9105D/62/D7 and C912C1/C6/C91314;
   resource2 selection is cut at C913F8 with live numerical values preserved.
   Both +30 stores (C91135 **and C928E5**) and +4C/+60 write unshifted scalar.
   C928E5 must preserve CF from BT C928E1 through JB C92907 (RORX used).
3. Preserve source quantization clamps, F16C RTZ immediate3, CVTT widths, bitfield
   wrapping, signed dimension conversion, SIMD upper-lane/merge behavior and
   active-plane sentinel logic. See fields.md, not the pseudo-C's integer tests.
4. Keep proxy geometry separate. Its base sincos outputs and radius helper are
   same-source CPU inputs; no renderer invocation is needed for either.

### worklists.rs

1. Carry a `NumericEnvironment` snapshot in the gathered/sorted CPU batch, taken
   in `ProducerBorrow`; never re-read arbitrary mutable frame state after sort.
2. Preserve original CPU sort, row permutation and singleton pre-fold unchanged.
   Keep native resource identities in sidecars indexed by the moved snapshot ordinal.
3. `prepare_batch` already prepares a history transaction **before** its numeric
   loop. Read that transaction's `slots[i]` to populate current/previous/aux.
   Do not commit history early and do not manufacture slots inside emit_numeric.
4. Carry per-light override_p, source BE77700/BE77760 state, source-index bits,
   dimensions/mode and source lane30C. Build all args from the exact per-item
   producer map in inputs.md. Current slot comes from the provisional transaction,
   not from the source light index; engine slot is the original E414F0 result.
5. Deferred producer initializes bytes2A/2B/2F/30 to0 in its selected call. Preserve
   that **caller fact**, while keeping the API able to carry other caller's actual
   frame/index/direct-radius input. No API-wide constant frame0 shortcut.
6. Retain all-or-nothing publication/history behavior on numeric/resource failure.

### light_resources.rs

1. Implement the existing mandatory `SourceResources::resource2` from typed scene
   selection in api.rs/resource2.md. It must not stay an unexplained integrator
   callback or blanket None. Snapshot source gates/rows and choose slot first;
   join that scene generation and slot to existing native retained owners.
2. Split the old vague `TypedResource2` domain into explicit native acceleration-
   pointer and proved sampled/T32 domains (or equivalent enum carrying the actual
   owner type). Do not reinterpret a legacy heap ordinal as native identity.
3. Resource0/1 optional-source and dimensions/mode logic stays unchanged. `Option`
   reflects source presence, not table ordinal0. Never erase native identities
   because current bounded GPU readers do not load +60.

### Integrator

Supply the real source snapshot/CPU scheduling interval and existing native
resource/AS publication service; wire shared modules once. This is runtime input
plumbing, not unfinished discovery. No installer/native_post/geometry/RT changes
are assigned to the CPU worker. Preserve all-bound-consumer N1 admission before
shared-root upload. Do not mark lighting complete when this prerequisite lands.

## Verification and limits

`verification.json` records actual static/compile checks. `fixtures.md` supplies
source-backed vectors and differential-fixture authoring instructions. No title,
GPU/window, unit test, original helper, native recipe or fixture was executed.
No full host build is needed for this diagnosis-only card. Assembly and Rust
contract compilation are real; behavioral differential validation remains parent-
run verification after implementing t_cd58d72d, not a missing static recipe.
