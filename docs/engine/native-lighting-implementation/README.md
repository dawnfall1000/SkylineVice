# Native lighting implementation checkpoint — INCOMPLETE

This is a blocked implementation checkpoint for `t_8f8a6199`, **not** completion of T2, cascade reveal, or the first-world milestone. Baseline: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. No legacy mirror branch was merged. The authority remains `../native-firstframe-lightpost-contracts/README.md` and its corrected contracts. No title boot, GPU fixture, unit-test execution, installer edit, RT/native_post/native_geometry edit, or IDA database mutation occurred.

## Implemented code (not a full lighting producer)

* `post/native_lighting/worklists.rs`: sorted-input CPU kernels for the **exact 0x1002-byte** bin/footer transfer, separate two 12-word flag masks, and double-buffered key-to-slot history. It preserves f32 reciprocal/multiply order, SSE second-operand min/max semantics, signed conversion and inclusive bin ranges, toward-zero half conversion, distinct flag predicates, duplicate last-wins including -1, empty flip/reset, transactional prepare/commit/abort, foreign-owner and stale/version-overflow rejection. The auxiliary input is a signed i16 (retail `movsx` at `062F7794`). A prepared transaction is not cloneable.
* This kernel **does not gather, sort, resolve E414F0, build the 512-byte light payload, build proxy buckets or upload resources**. It accepts a semantically sorted snapshot and the original sort's M; it does not invent an ordering for ties/NaNs. No full CPU-producer claim.
* `startup_deferred_tiled_bounds.rs`: `record_native_bounds_reset(image, count)` shares the actual CS278 kernel with the legacy thunk. Count is original job+0x28, not the selected-light count. It acquires the existing selected native owner and enforces 8-byte stride and capacity for the entire rounded 64-lane grid.
* `startup_deferred_tiled_laser_fallback.rs`: `record_native_laser_fallback(image, count)` shares the actual CS282 kernel. Count is job+0 selected lights; its entire rounded 32-lane grid must fit. **The caller must have selected the real non-RT arm.** Nothing forces enabled RT off.
* Both entries return distinct `Recorded { groups }`, `NoWork`, missing effect/alias and missing-recorder outcomes. Zero counts return NoWork before mounted state lookup. Native/guest alias contradictions refuse. They have **no live caller yet** and are not substituted for the unresolved full MV-08 plan.
* Buffer leases are retained **before** the first barrier in bounds, laser and the existing mask owner. A later descriptor-bind failure can leave a retained dependency, not a command referencing an unretained allocation. The dispatch owner already retains its bound descriptors/pipeline before encoding GPU work.
* `TiledPipeline::dispatch`: removed the incorrect `!rec.dynamic_rendering` test. That field describes capability on `startup_output::reader_recorder` (always true), not whether a rendering scope is open. The existing unsafe outside-rendering precondition remains; current frame-owned raster scopes end before returning across the guest/native-pass boundary. No scope-state field was fabricated. Callers must preserve that invariant.
* `native_lighting/passes.rs`: a selected `Action::Skip` is no longer successful lighting. It preflights/refuses the whole plan before its first native step. Missing mask recording/image/snapshot is an error. Profiling-only timer work is not counted as a GPU step. This intentionally exposes incomplete native-job plans rather than presenting uninitialized outputs.

**Behavior change:** with native jobs enabled, these incomplete required lighting plans now refuse rather than logging successful skips. The existing mask step is therefore not reached through the full MV-08 plan. Do not boot as though this checkpoint implements lighting.

## Fresh static shader execution

Using the original retail reference `F:/GTAVIPS5/shaders.rpf`, the repository parser/extractor, current `sv-shader` source, and Vulkan SDK `spirv-val.exe --target-env vulkan1.3`:

| Effect | Unique stages | Lower + SPIR-V validation pass |
|---|---:|---:|
| cascadeshadows_classify | 11 | 11 |
| cascadeshadows_processing | 8 | 8 |
| cascadeshadows_rendering | 96 | 84 |
| deferred_lighting | 27 | 27 |
| deferred_tiled | 27 | 23 |
| **Total** | **169** | **153** |

`inventory.tsv` contains 320 actual technique/variation/stage links. `lower-report.tsv` records every result (16 failures remain). This is offline compilation/validation, **not device pipeline creation, numerical parity, or a recorded title pass**. Shader blobs and generated SPIR-V remain private under `target/lighting-closure`; none is committed or attached.

The 149 compute semantic-route rows in `semantic-routes.tsv` distinguish declaration-only from reflected descriptor loads (32 rows). The scope is these five effects' compute stages, not every material shader in the FXDB. The file's `kind` means side-table class A/B/C/D/F, **not a shader stage**. Side-record `u16 +6` is a qword position for address formation (multiply by 8), despite the historical `SlotKey.dword` field name.

## Concrete static seam progress

### C036AA8 / C036AAC

* `0654D070.c:1395–1400` registers C036AA8 as class-0 hash `0x738C9838` and C036AAC as `0x4A536606`. `0092E5C0` binds the former from the current D6FF2F0 lane; `009296F0` binds the latter to D6FF2E8.
* CC56958's in-job selector AAA23C2 is initialized at `03113D70:247–258` by hash **0x7019A3E2 = infiniteRR** (recomputed using the repository's name-hash algorithm), not a generic tiled lighting technique. Mounted selector 11, variations 0/1 are CS272 clear and CS273 compute.
* CS273 has a real light-record descriptor load at **USER[2]+0x1B0**. Its code PC0x50 loads that V#, and PC0x6C/0xF8 issue record loads at offsets 0x10 and 0, respectively. USER[2]+0x1E0 is **another** hash (`0x8B4F7D5F`), not C036AA8. Its PC0x180 load must not be attributed to the 512-byte record. There is no reflected C036AAC descriptor in CS273.
* CS124 (`CS_ShadowTileBalanceRTCost`) also genuinely loads C036AA8 at **USER[2]+0xB0**. Thus CS278/282 remain no proof of the array ABI. The remaining C90510 resource-index bit use/native replacement ABI is **not closed**. No console indices were cleared or uploaded as native bindings.

### Cascade argument allocation / writer / consumer

The allocation join is now concrete, rather than a label-wait inference:

1. `02996430:59–64` allocates owner+0x10 as **200 × 4 bytes = 800 bytes** and publishes its raw alias at owner+0x18. Owner+0x20 is a distinct classification-list allocation; its raw alias is owner+0x28. Do not conflate them.
2. Constructor semantic owner+0x6E is class-1 hash **0xD539CE53**; `0092F9B0:340–348` binds it to owner+0x18. The adjacent owner+0x6A hash **0x7BBDA276** instead binds owner+0x28 (`:351–359`).
3. The mounted classify side-table join places these at **USER[0]+0x630** (indirect alias) and **USER[0]+0x620** (classification list), respectively. With a bindless bank present the same table moves to USER[2]. Both are real reflected shader resource loads, not fabricated bindings.
4. **CS121 unified raster clear, PC0x44–0x80:** invocations with linear index <25 write `(0,1,1)` with `buffer_store_dwordx3` at `32 * index` through USER[0]+0x630. CS122 is the selected RT sibling and must be audited/admitted separately, not silently replaced by CS121.
5. **CS127 copy tile counts, PC0x144–0x164:** computes the class's dispatch X and writes **one dword** at `32 * class` through that same USER[0]+0x630. The Y/Z values come from the earlier clear, not a guessed upload template.
6. `0643D350:98–170` selects 18 ShadowRenderTiled variants and dispatches at offsets `32*i`, i=0..17, against **owner+0x10**. `00227890:101–110` declares the owner+0x18 alias before the indirect read. Native argument usage must include both shader storage writes and indirect-command reads, with a matching buffer/lease generation.
7. BE7EF20/BE846A0 remains a separate CPU record payload: the reveal wrapper uploads `count * 64` bytes at stride16, publishes `i + 32*count`, and consumes classification-list storage as well as arguments. That upload is not the argument buffer.

This closes the **allocation/argument-writer/argument-reader identity**. It does not implement classification, claim full storage-bit semantics/last-reader closure, or establish that a Vulkan argument buffer with the right dimensions alone implements shadow reveal.

## Hard remaining admission frontier

The existing compute backend cannot execute the selected full reveal programs simply because their offline SPIR-V validates:

* All 18 ShadowRenderTiled compute variants **CS137–154** reflect a `RuntimeSampledImageArray` at `USER[0]{0x10}+0x0[]` and its count binding. `TiledPipeline::build_with_features` explicitly rejects `source.dynamic` and array BindingDetail (current fixed-single-descriptor contract at lines469–481). These stages also include sampler encodings outside its admitted static-sampler set (for example CS137 includes first words 0, 12434 and 438, while that backend admits 146). A zeroed heap/padded context/fixed-descriptor substitution is not equivalent.
* Classifier CS124 also has the actual light-record consumer and runtime sampled-array route. Its C90510-derived numeric/resource-index join cannot be represented by the new sorted-input bins/history kernel. The source-feature lowering must consume typed native resources; shipping a copy of the console heap words is forbidden.
* Non-compute cascade variants PS92/93/94/109/110/111/126/127/128/143/144/145 still fail exact Wave64 control-flow preparation. Deferred-tiled CS283/284 have descriptor-provenance failures; Trinity CS285/286 have decode/control-flow frontiers. Exact failures are retained in lower-report.tsv. None was converted to success or forced off.
* Full native gather/sort/proxy generation, complete native light-record ABI, legacy item/prepass/mip recording, classification/minmax/composite/reveal GPU owners and live per-frame publication are still absent. Sort ties/NaNs remain unresolved; the sorted-input kernel deliberately does not choose a new total order.

These are unresolved implementation/semantic capability frontiers, **not proof that source evidence does not exist**. This checkpoint must not release the dependent gameplay task. Further static diagnosis and native implementation are required; do not treat another partial map or this successful compile as acceptance.

## Verification and parent commands

Private `CARGO_TARGET_DIR=.../.worktrees/t_8f8a6199/target/build` only; no main tree/wk-r57 build.

Executed (the committed `recover.py` also reproduced extraction into a separate private output and regenerated the identical route join):

```
python docs/engine/native-lighting-implementation/recover.py extract --archive F:/GTAVIPS5/shaders.rpf --out target/lighting-closure/reproduce
python docs/engine/native-lighting-implementation/recover.py join --out target/lighting-closure
cargo build -p sv-shader --features fxdb --bin disasm --bin lower_all
lower_all --manifest target/lighting-closure/in/manifest.tsv --out target/lighting-closure/lower --report target/lighting-closure/lower-report.tsv --jobs 4 --spirv-val D:/VulkanSDK/1.4.363.1/Bin/spirv-val.exe
cargo check -p skylinevice-arena-host --lib --tests
git diff --check
```

All commands returned 0; lower_all's TSV, **not its exit code**, supplies per-stage failures. Host compilation has existing warnings and is not warning-free. `verification.json` contains counts and hashes. **32 added tests are authored and compiled, not executed.** Parent execution filters (retain exact nonzero counts):

```
cargo test -p skylinevice-arena-host --lib native_lighting::worklists::worklists_tests -- --nocapture
cargo test -p skylinevice-arena-host --lib native_lighting::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib startup_deferred_tiled_bounds::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib startup_deferred_tiled_laser_fallback::tests -- --nocapture
```

Current expected counts: 25, 12, 5, 4 respectively (include pre-existing tests; dump-dependent tests can early-return when no dump is configured). GPU/fixture/title validation remains pending, not delegated away as a success claim.

Independent reviews: Reviewer-Codex examined the CPU/ELF equivalence; Reviewer-Claude examined GPU owner lifetime/admission changes. Corrections removed cloneable history transactions, narrowed signed auxiliary input, added a reciprocal-boundary regression and a distinguishing duplicate-history case. A proposed combined initialization recorder was **removed**, not shipped: it could record a partial prefix on a later failure and also obscured intervening stock-selected work. The native reset entry points stay separate at their actual ordered producer positions. Pre-barrier buffer leases and mixed-owner refusal were added. There was no second full independent post-fix review or test/GPU run.
