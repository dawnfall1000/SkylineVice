# S2 — state/targets, technique/pass, camera/viewport

[R] Scope is `renderer-boundary/boundary.tsv` (92+20 state/targets; 4+1 technique/pass). `entries.tsv` also covers internal and indirect-only candidates; a zero is a zero **mapped direct game edge**, not a reachability proof. [I] Use `spec.md` family contracts with `entries.tsv` and the per-address evidence appendix. Unresolved ABI/reflection items are implementation gates, not permission to fall back to stock encoding.

## Shared ABI and lifetime

[R] `docs/design/renderer-context.md` replaces the renderer, not its packet encoder. `[fs:0]-0x28` was the stock renderer context; `[fs:0]-0x20` is separately compared to camera identity in `019678A0` and `0196B950`. [I] Keep the latter title-visible only where a surviving reader needs it; check writes/restore and lifetime before redirecting it. Do not populate `-0x28` with a full or dummy context. Keep an opaque native lane key and replace surviving direct renderer-field readers at their game/renderer seam unless an engine-owned field already has an independent backing. A renderer field read in a MIXED function whose body is replaced does not imply a mirror.

[R] `sv-frame/src/renderer_context.rs` provides `RendererContextSlot`, `WorkerContextKey`, `CpuState`, attachment extent and camera viewport setters, and viewport recorded/invalidate/retire. [I] Extend that lane/generation owner with selected attachments, active camera snapshot, pipeline selection and push/pop state; do not make a separate global current camera/pipeline. Keep CPU camera-object construction legal outside a recording lane. Calls reached from a recording job execute on its owning lane, not the SDL thread by default; unrelated lanes may record concurrently. Exchange only immutable pass/attachment/constant snapshots and retained resource leases. Worker completion, frame retirement, and label interpretation belong to `sv-frame` lane tickets and sync owner; never translate a stock segment/ticket into a Vulkan resource lease. Exact callback registrations and lane acquisition for unproven entries are gates.

## TGT — target selection and preparation

- [R] `011EBD40(ctx, count, array, flag, …)` trims trailing null views, keeps interior null slots, writes selected pointers at `+124D0+8*i`, count at `+1251C`, per-view byte from `view+19`, clears stale tail, and derives metrics. `011EB9D0(ctx, view, flag3, flag4, …)` tracks depth pointer at `+12510` and flag at `+12518`; metrics prefer color slot 0 over depth, with dimensions from `resource+56/+58` and mip bits from `view+18`, clamped to at least one for non-null target; no-target arm clears metrics. Flags affect viewport/state recalculation; not Vulkan load/store op enums. Evidence: pseudo-C, straight-line and label arms; edge argument setup in boundary table. [I] Preserve count, sparse locations, pointer identity, mip extent and viewport-reset predicate; store generation-tagged native view identities. Verify every flag and any used return by following each edge past the call (register reuse in Hex-Rays is not a return contract).
- [R] `01989580(ctx, color_mask, use_depth, flag)` prepares selected views, drains deferred records, and contains color materialization edge `01989C88 -> 001945B0`, depth/metadata toolkit paths. `01988680` starts recording and performs gated one-shot auxiliary/secondary clears (`renderer-map.tsv`, `01988680` and `01989580`). [I] Treat selection as CPU-only; prepare validates leases and declares actual color/depth-stencil use; drain eligible deferred operations before rendering and consume pending clears only after recording succeeds. Use `sv-prim` texfamily/keyedtarget/rawview for views and generation, reader_chokes tracker/first-init/deferred for transitions and clear intent, `sv-frame` regular-target and frame recording owners for lifecycle. Never use native view handles as title pointers. Use actual aspect, mip, layer, render extent and sample count; UNDEFINED only for discarded/uninitialized content; use LOAD for surviving contents, typed CLEAR for pending full clears, scoped clear for partial clears. A target change terminates incompatible dynamic rendering; stored contents survive a later LOAD. Emit sync2 barriers based on actual earlier/later accesses and layouts, outside rendering where necessary. [R] Local Vulkan reference: `.Vulkan-Encyclopedia/notes/components/svtrace-readback.md` (STORE/LOAD and actual attachment layout), `scaleform-hal.md` (attachment usage).
- [R] `game_reads.tsv` records `00D29CC0` reading `+12510`. [I] Replace that read with selected *title depth-view identity*, preserving null; do not mirror the whole target table for removed readers. `+12574/+12578/+1257C` are logical size and reciprocals; only publish a getter for surviving readers and preserve stock zero/null behavior, including distinct stored-size vs reciprocal inputs if the mip shifts to zero. Preserve existing engine view backing destruction and timeline retirement; no target record ownership transfer merely from selecting.
- [I] Dead on this path: stock selectors/prepare, their packet tails and metadata paths; `001945B0`, `00001340`, `031DD2E0` cannot be declared globally dead until every other incoming edge is replaced. GPU-free fixtures: sparse/trailing-null MRT, color-to-depth dimension precedence, depth flags and empty selection, independent aspects/layers, mask exclusions not consuming a clear, duplicate prepare, retry on recording failure, no stale view after reuse. Close unresolved clear policy by decoding `01989580` branch predicates and mapping each to native clear intent including `a4`, not by equating all prepares to CLEAR.

## PASS — resolve/select/bind versus emission

- [R] `011DE090(effect, ctx, technique_index, pass_offset)` reads `(effect[397][index]>>15)&0x1ff`, adds offset, selects `effect[399][row]` pair and `effect[398]+24*row` recipe. Recipe byte `+10` gates overrides and early return. The routine saves prior state in recipe-side cells `+125E0..+125E4` (check per-width stores at `+75232/+75234/+75236`); pair and recipe at `+121D8/+125D8`. [R] `0197A7F0(words, rows, ctx, record, selector, variant)` has same-record and null branches, pair from `record+8`, recipe reselection even for same record; `startup_config_bind.rs::BindArgs/bind_native` gives executable lane/row and stencil behavior, but current `bind_entry` admits stock replay. [I] Preserve algorithm, saved override values and callers' used return branches, not dirty bit numeric encodings or console stage-object comparisons. Use immutable native effect/technique/variant/pass identity from sv-effects, reflection and `startup_sv_binder`, and coalesce state flush using a native dirty-key; actual pipeline emission belongs to reader_draws or compute owner, not selection. Pipeline compatibility key includes effective attachment formats/sample count, depth/stencil, topology, vertex input, shader layout and non-dynamic state. A null/unbind invalidates prior native selection, not an arbitrary effect fallback. Do not preserve the old state-flush stock replay.
- [R] `01A238B0` material selection dispatches selector through a jump table, effect-row lookup `09EBBF90`, technique-key table `09EB9368`, linked pass at `01A23A3B`, then reads `HAL+9BA0` at `01A23A60` (`renderer-map.tsv` top-ui-present). [I] Edge split: leave selector/effect decision while independently callable; route the decision to existing UI material resolver and native Scaleform HAL before the first inline HAL-context read. If installed as a whole entry, port the decision table 1:1, including all default/failed-lookup paths. Never publish `HAL+9BA0`. Preserve any nonrenderer HAL mutation by auditing post-lookup uses, including nested/replay paths. [R] Known selectors `1005/100D/100E` are witness rows, not exhaustive.
- [I] For weather variant `0633D990`, port selection and forward every resulting recipe to PASS; warmup `062B0250` must not run title configuration encode (resolve registration before declaring it unreachable). Keep title effect records and recipe pointers only for proven surviving identity readers. GPU-free fixtures: same-record different row, null and unbind, variant offset, recipe override and restoration, unknown selector follows stock CPU branch, no bound-state leakage across lane generations, pipeline key change only when effective state changes. Close ABI by checking return register use at every mapped edge and identify all surviving recipe-pointer readers from `game_reads.tsv` and object aliases; no speculative context mirror.

## CAM — CPU record and shader binding are separate contracts

- [R] `0196B950` initializes a 0x730-byte camera object (pseudo-C, `+1728=-1`, `+1736=0`, `+1740=0` among other stores); it also conditionally writes viewport state after testing TLS active-camera identity. `0196C4A0`, `01969FC0`, `01963F50`, and `0195A3D0` have 480-byte copies from their local constant aggregate to the stock publication destination; `019678A0` uses matrix input and has its own inlined publication path. `0196D630` uses a context allocation/publication path. `fields.tsv` distinguishes the 408×64-byte camera/raw-range resource metadata records (`+73C0..D9C0`) from the 480-byte *payload*; both are distinct from the 0x730 camera object. [I] Keep CPU objects at their original addresses with exact constructor/default/derived fields and stock lifetime (including embedded/stack copies); snapshot transient matrices before returning and never hold borrowed stack addresses in native draws. Keep previous camera identity/restore stack per lane and preserve stock same-camera/update predicates; do not make them safety guards.
- [R] `sv-shader/src/reflect.rs::{Origin,ReflectedBinding,Reflection,EngineSlot,bind_map,reflect}` and `src/bin/reflect_probe.rs` give stage resource origin/path, descriptor kind and engine slot join. `ReflectOptions` explicitly distinguishes `s_buffer_load` uniform buffers from other paths. [I] Contract to derive layout: for each reached FXDB effect/technique/pass/variant, enumerate stage bindings joined by `bind_map` to the camera record role, enumerate ISA loads for that origin including widths, constant and dynamic offsets, and map each byte interval back to actual 480-byte producer store/copy lanes in the above pseudo-C. Preserve float bit patterns, matrix row order, alignment, padding read by shader and transpose only if proven by producer/consumer join. Reflect alone is not a typed member-layout oracle; descriptor binding is not a byte-offset proof. Upload exact bytes or a proven per-variant remap via `sv_binder` and existing constant range owner (`sv-prim` ctx-inline buffer/reader bindings), align native uniform offsets to Vulkan device requirements, retain allocation until lane retirement, and use the reflected UBO/storage kind rather than a universal camera binding.
- [I] **Open, blocks shader-visible implementation:** no recovered per-stage camera load-to-producer byte table is included here. Close by recording `(effect, technique, pass, variant, stage, shader PC, origin, engine slot, byte interval, source producer VA/store, meaning)` for menu/loading/gameplay shader variants; establish all dynamic index bounds from the ISA. Capture per-variant typed layout only after joining both sources. Do not call 480 bytes a universal Vulkan uniform layout. Also close return/status and CPU object aliases by tracing every direct edge and phase vslot receiver to its constructor and frees; separate renderer bookkeeping returns from used game decisions.
- [I] Native CAM family: activate/evaluate/build derived rows, stage viewport/scissor metrics, bind immutable uploaded snapshot at draw/dispatch and restore/reset on phase exit where stock does so. No descriptor write, command cursor, publish ticket, context dirty mask, or 64-byte renderer record mirror unless a surviving reader genuinely consumes identity; examine strong-offset-only `08C9F0F0 +A0B0` and replace its renderer read once base is proved, rather than backfilling 408 records. GPU-free tests: non-symmetric matrix and exact raw-byte golden vectors; perspective/ortho, near/far, jitter and degenerate branch values; active vs inactive camera, nested activation/restoration, constructor on worker/no lane, stack-address reuse and generation rollover; reflected binding/byte intervals and bounds, old allocation alive across rebind.

## MIXED seams

[I] **Whole** means port CPU predicates, memory writes, helper/virtual invocation order and externally used returns 1:1 from named pseudo-C, substituting native ops at their original semantic sequence points. **Edge** means stock CPU orchestration only up to the stated seam; any inlined context use disqualifies letting the original body run unmodified. Keep engine-owned object fields in place; no synthetic renderer context. [R] Evidence for direct context accesses: each VA's pseudo-C and the matching rows in `game_reads.tsv`; for UI HAL see fields below. [I] For each row, use the family fixtures plus one branch/side-effect fixture for the named split; the old renderer-writing branch (or whole body) goes dead once direct and indirect routes are covered.

| VA | CPU side to preserve / evidence | Renderer side and cut |
|---|---|---|
| `00512B40` | [R] Type-one content traversal calls viewport and UI blend methods. | [I] Edge candidate: retain traversal and dispatch through native HAL viewport, blend and draw methods; prove no HAL-context dereference in body or direct aliases first, else whole. |
| `00514670` | [R] Set display viewport/transform and conditional HAL callback (`+2A0` comparison); calls `00514F10`. | [I] Whole: HAL writes and renderer state are mixed. Port viewport and callback branch, route device update to native UI; recheck all HAL fields read by push/pop and ordered replay. |
| `00514F10` | [R] HAL slot method uses `+120/+130` rows and feeds affine viewport composition; called by target push/pop. | [I] Whole: retain HAL CPU rows and composition, publish native viewport/clip, not ctx `+121E8/+121F8/+12258/+12268`. |
| `01952E40` | [R] Multiple temporary cameras (`v2272`, `v2113`, `v2223`, `v2246`) and nested activate/restore calls. | [I] Whole: preserve sequence and restore on each exit, inline viewport updates become CAM calls. |
| `0195A3D0` | [R] Starts from TLS, computes/copies camera payload. | [I] Whole: derive from active lane camera and publish native constants, no inline rollover. |
| `0195B1B0` | [R] Type44 slot `+60` override with embedded camera and active identity checks. | [I] Whole: preserve phase camera updates and compare behavior; inline viewport set and CAM evaluation become native. |
| `0195B800` | [R] Explicit context reads across target work, camera activation and prepare. | [I] Whole: port target choice, temporary camera and prior-state restoration in pseudo-C order; call TGT/CAM, including prepare. |
| `01962A10` | [R] Tests active identity against `v192`, calls evaluate/core. | [I] Whole: preserve camera setup/evaluate predicates and replace inline viewport stores. |
| `01963C70` | [R] Compares TLS camera with `a1+2` (qword pointer arithmetic), evaluates. | [I] Whole: keep embedded-camera identity, native inline viewport update/evaluation. |
| `01963F50` | [R] Compares/evaluates camera and publishes 480-byte aggregate on a branch. | [I] Whole: preserve compare result and math; publish only on original predicate. |
| `01965E70` | [R] Temporary `v262`, multiple active tests, evaluate and activate variants. | [I] Whole: preserve temporary/restoration and both inline viewport writes through CAM. |
| `019669D0` | [R] Primary setup slot `+60`; temporary `v354`, phase update and activation branches. | [I] Whole: preserve phase-owned camera object and calls, replace inline context write. |
| `019678A0` | [R] Tests camera identity, consumes transform from RSI and inlines publication. | [I] Whole: exact matrix arithmetic/activation gate, publish immutable camera snapshot through CAM. |
| `01968280` | [R] Type18 slot `+60`, temporary `v364`, mixed activation chain. | [I] Whole: distinct Type18 branches from pseudo-C; do not use Type44 as a surrogate. |
| `01969820` | [R] Tests identity against first argument in multiple places; invokes camera and core variants. | [I] Whole: preserve identity-dependent matrix edits and activation ordering, replace inline writes. |
| `01969FC0` | [R] Derives payload, copies 480 bytes, binds. | [I] Whole: preserve camera data and conditions; replace both inline and explicit publication. |
| `0196B950` | [R] CPU constructor with inlined active-camera viewport tail. | [I] Whole at current ABI: extract pure constructor and keep all object writes, invoke native viewport update only on original condition; pin constructor stores and aliases byte-for-byte before reuse. |
| `0196C4A0` | [R] Camera flags/clip inputs around `+6CC/+6D0..+6DC`, 480-byte derived copy and binding. | [I] Whole: port projection/viewport and condition order; publish native viewport and shader snapshot. |
| `0196E600` | [R] Repeated active-camera context updates and calls to worker/core/constants variants. | [I] Whole: preserve branch-specific camera choice and activation/reset, no stock context path. |
| `01A238B0` | [R] Selector, effect, linked pass selection. | [I] Edge split (or whole wrapper port) per PASS; do not execute inline `01A23A60` tail. |
| `0654C590` | [R] Projection callback uses nonrenderer TLS gates (`-4289`, `-4496`, `-240`, `-1016`) and reads renderer TLS separately. | [I] Whole: preserve callback CPU guards, TLS ownership, initialization and return/control-flow branches; replace renderer bracket/publish with CAM/lane ops. Do not equate TLS reentrancy with command recording. |

## PHASE, STATE, INTERNAL

- [I] PHASE (`011F6070/011F61E0` and phase-related wrappers): preserve nested begin/end and observable callback sequencing; map to `sv-frame` job/lane recording, not command segment rollover. Test nesting, early return, frame-generation reuse, publication-before-submit and no completion before ticket. Close which inputs and return tokens escape by caller def-use; phase-level entries with real draws must lower actual work, not only open/close labels.
- [I] STATE (stack/default/reset/immediate/UI state): extend native lane graphics state; snapshot/restore only fields the pseudo-C copies, with resource lifetimes through restoration. Use native Vulkan dynamic state at draw where supported and pipeline keys otherwise. Tests: nested push/pop, stack reset, defaults, repeats, stencil/blend/viewport changes and two-lane isolation. Exact `011DA9C0/0648E6C0` snapshot width and its cross-callee readers, and `011EC970` all mode-specific inputs beyond mode 15, are gates. No legacy dirty bits kept for removed readers.
- [I] INTERNAL/REVIEW rows are not buildable contracts by name alone. Before removal, prove transitive unreachability using direct callers and vtable relocations from `boundary.tsv`, ELF vtable/address-taken targets and `ctx-interface-slots.tsv`; for a reachable row with unknown effects, decode referenced record layouts, branch exits and pre/post-call register uses before classifying it. For each `gap_after_*`, prove predecessor tail/dispatcher/slot target disassembly, not that lack of pseudo-C equals dead. GPU-free inventory fixture should fail on any live stock renderer edge or lost vslot. The appendix records evidence/status per individual address; blocked rows must not silently collapse to a no-op.

## Implementation order

1. [R] `PROGRESS.md` records r188 reaching the title loading screen; this does not establish gameplay or all menu paths. [I] First land lane-state shape and reader severance, Scaleform viewport/clip, UI blend/material PASS, TGT for frame/UI attachment switches and state stack. Use existing native Scaleform draw and frame paths; prove menu/intro/loading snapshots first.
2. [R] `renderer-decomp/top-phase.md` orders initial frame setup, `000B55E0` post-admission, then regular attachments/prepare, camera and UI; `ps5-vehicle-2lyr-compute-c25.md` maps the active emitter under post-admission. [I] Loading-to-world gate: entity resolve `00351970`, post-admission scheduler and vehicle compute are inherited dependencies, not S2 substitute arms. Implement dispatch-side state/pass and reflected constants as well as scene attachment prepare before the transition; the exact ordering of the entity resolve versus active-emitter arms is not established by this static sequence.
3. [I] Extend to in-game camera and per-phase variants, depth/MRT and post/weather pass selection, including nested/secondary rendering. Prove Phase/UI cuts and direct+vslot closure before deleting fences and renderer bodies. Use lane-local GPU-free fixtures first; a later integrated normal boot is required for path claims, not part of this read-only task.

## Per-address evidence appendix

### `0012B530` EmitRetailDrawIndexedWithCameraStateFlush

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/00/0012B530.c. Census class `R-ctx`. [I] Contract REVIEW.


[R] Prior static map evidence: 001341F0 DcbDrawIndex; 001341AC SetNumInstances; 0013453E SetUcRegisterDirect; 00134B82 CbNopGetSize (rollover); 00136247 RW 0E6B6668; 0012D80B RW 0E3BED98. [I] Prior map interpretation (verify at the entry): Mesh-batch draw pass: for the batch record a3 (+896 pass/technique table with u16 count at +64 and sorted {u32 key,u8 idx} pairs at +56; key matched against the current frame/phase id at fs:[-328]) selects the effect pass, binds effect/state, loops over instances/sub-ranges, activates camera + viewport constants (ActivateCameraForRendererWorker, ActivateViewportCameraConstants, UpdateCameraConstantBinding, sub_40A7040/sub_853E3E0), pushes constant data into the command segment (CbSetShRegisterRangeDirect x8 for per-draw SH constants at regs 130/258), then flushes state (FlushRetailPendingDrawState), emits SetNumInstances + DrawIndex (or 1279C0 indirect / EmitRetailInstancedIndexedDraw) and rolls the command context (RolloverRendererCommandContext) when the segment is >half used..


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `00136AE0` ActivateCameraForRendererWorker

[R] Boundary side `RENDERER`; mapped direct game sites 33; scanner direct callers 73; relocation locations `-`. Pseudo-C: target/pseudoc/00/00136AE0.c. Census class `-`. [I] Contract CAM.


[R] Representative edge `00136ACC` from `00136AA0`; recorded setup `rdi=mov rdi, rbx ; rsi=mov esi, 1`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `002E8490` sub_2E8490

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/00/002E8490.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `002EA2F2` from `002E88C0`; recorded setup `rdi=mov rdi, qword ptr [rsp + 0x18] ; rsi=mov rsi, qword ptr [rsp + 0x28]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `00300000` SetRetailContextSlotAndRetirePriorTransientSpan

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/00/00300000.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `003324B0` sub_3324B0

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 6; relocation locations `-`. Pseudo-C: target/pseudoc/00/003324B0.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `037496D1` from `037492A0`; recorded setup `rdi=mov rdi, qword ptr [rbp - 0xc8] ; rsi=mov rsi, rbx ; rdx=mov edx, 0xffff ; rcx=mov rcx, qword ptr [rbp - 0xb8] ; r8=mov r8, r15 ; r9=lea r9, [rbp - 0x70]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `00512B40` RenderRetailTypeOneUiViewportContent

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/00/00512B40.c. Census class `-`. [I] Contract UI.


[R] Prior static map evidence: 00512E63,00514750,00513490,00511EA0. [I] Prior map interpretation (verify at the entry): Scaleform Display(root): validate viewport, BeginDisplay 00514670 (viewport + default target 0050E380 + push 0050C0F0 + BeginScene 0050DFB0), ordered ring 00513D50 (draw 00513FC3) or flush 005126D0 (00513490), EndScene 00511EA0, restore, pop 00510D00.

### `00514670` SetRetailScaleformViewport

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/00/00514670.c. Census class `-`. [I] Contract UI.

### `00514F10` UpdateRetailViewportMatrices

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/00/00514F10.c. Census class `-`. [I] Contract UI.

### `011D89B0` sub_11D89B0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/01/011D89B0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011DA9C0` PopRendererStateStack

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 25; relocation locations `-`. Pseudo-C: target/pseudoc/01/011DA9C0.c. Census class `-`. [I] Contract STATE.


[R] Representative edge `0113D170` from `0113C130`; recorded setup `rdi=mov rdi, qword ptr [rax - 0x28]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011DE090` ResolveRetailTechniquePassAndRecipe

[R] Boundary side `RENDERER`; mapped direct game sites 40; scanner direct callers 76; relocation locations `-`. Pseudo-C: target/pseudoc/01/011DE090.c. Census class `-`. [I] Contract PASS.


[R] Representative edge `035AC1C2` from `035AAAC0`; recorded setup `rdi=mov rdi, r14 ; rsi=mov rsi, qword ptr [rax - 0x28] ; rdx=movzx edx, byte ptr [rip + 0x795da06] ; rcx=xor ecx, ecx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011E0630` ResetCameraAndDefaultConstantBinding

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 16; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E0630.c. Census class `-`. [I] Contract CAM.


[R] Representative edge `00136AB8` from `00136AA0`; recorded setup ``. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011E3040` sub_11E3040

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 3; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E3040.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011E3B20` sub_11E3B20

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 3; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E3B20.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011E6830` sub_11E6830

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E6830.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011E6BB0` BindRenderPhaseDefaultState

[R] Boundary side `RENDERER`; mapped direct game sites 8; scanner direct callers 39; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E6BB0.c. Census class `-`. [I] Contract STATE.


[R] Representative edge `011E6B66` from `011E6B30`; recorded setup `rdi=mov rdi, r14`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011E9820` sub_11E9820

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/011E9820.c. Census class `R-ctx`. [I] Contract REVIEW.


[R] Prior static map evidence: job record type 79 fn 011E9820. [I] Prior map interpretation (verify at the entry): Render job type 79 (0x4F): default-state job, rotating constants, sub_11EA2A0/11EA170 helpers.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011EA670` sub_11EA670

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/01/011EA670.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `011EB9D0` SelectRenderPhaseDepthTarget

[R] Boundary side `RENDERER`; mapped direct game sites 87; scanner direct callers 155; relocation locations `-`. Pseudo-C: target/pseudoc/01/011EB9D0.c. Census class `-`. [I] Contract TGT.


[R] Representative edge `0113CBDE` from `0113C130`; recorded setup `rdi=mov rdi, r15 ; rsi=xor esi, esi ; rdx=mov edx, 1 ; rcx=xor ecx, ecx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011EBD40` SelectRenderPhaseColorTargets

[R] Boundary side `RENDERER`; mapped direct game sites 130; scanner direct callers 159; relocation locations `-`. Pseudo-C: target/pseudoc/01/011EBD40.c. Census class `-`. [I] Contract TGT.


[R] Representative edge `0113CBCD` from `0113C130`; recorded setup `rdi=mov rdi, r15 ; rsi=xor esi, esi ; rdx=lea rdx, [rbp - 0x90] ; rcx=mov ecx, 1`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011EC970` SetRetailImDrawModeAndInputs

[R] Boundary side `RENDERER`; mapped direct game sites 5; scanner direct callers 23; relocation locations `-`. Pseudo-C: target/pseudoc/01/011EC970.c. Census class `-`. [I] Contract STATE.


[R] Representative edge `0113CFD5` from `0113C130`; recorded setup `rdi=lea rdi, [rbp - 0x90] ; rsi=mov esi, 0xf ; rdx=xor edx, edx ; rcx=mov rcx, 0xffffffffffefffff`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011ED530` sub_11ED530

[R] Boundary side `RENDERER`; mapped direct game sites 6; scanner direct callers 23; relocation locations `-`. Pseudo-C: target/pseudoc/01/011ED530.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `0113D113` from `0113C130`; recorded setup `rdi=lea rdi, [rbp - 0x90]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `011F6070` BeginRenderPhaseJob

[R] Boundary side `RENDERER`; mapped direct game sites 9; scanner direct callers 33; relocation locations `-`. Pseudo-C: target/pseudoc/01/011F6070.c. Census class `-`. [I] Contract PHASE.


[R] Representative edge `00136AB3` from `00136AA0`; recorded setup `rsi=mov esi, 0x13 ; rdx=mov edx, 1`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011F61E0` EndRenderPhaseJob

[R] Boundary side `RENDERER`; mapped direct game sites 9; scanner direct callers 55; relocation locations `-`. Pseudo-C: target/pseudoc/01/011F61E0.c. Census class `-`. [I] Contract PHASE.


[R] Representative edge `00136AD7` from `00136AA0`; recorded setup ``. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `011FEE30` sub_11FEE30

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/01/011FEE30.c. Census class `R-ctx`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01200C70` sub_1200C70

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 12; relocation locations `-`. Pseudo-C: target/pseudoc/01/01200C70.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01201640` sub_1201640

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 13; relocation locations `-`. Pseudo-C: target/pseudoc/01/01201640.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `012031A0` sub_12031A0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/012031A0.c. Census class `-`. [I] Contract REVIEW.


[R] Prior static map evidence: job record type 68 fn 012031A0. [I] Prior map interpretation (verify at the entry): Render job type 68 (0x44): visibility-phase-2 compute job + SubmitAndRolloverRendererCommandSpanAlt (enqueued from BillboardDepthRenderPhase_Slot25@01917610).


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01203BA0` sub_1203BA0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/01203BA0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01205290` sub_1205290

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/01205290.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01317B80` RasterizeAndReduceQueuedColorPickerRequests

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/01317B80.c. Census class `R-ctx`. [I] Contract REVIEW.


[R] Prior static map evidence: job record type 45 fn 01317B80. [I] Prior map interpretation (verify at the entry): Render job type 45 (0x2D): ColorPicker raster: nonempty gate, target binding, DrawColorPickerRequestMaterialLanes, queued request reduction compute, SubmitAndRolloverRendererCommandSpanAlt.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `01952E40` ActivateViewportForRender_1952E40

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/01/01952E40.c. Census class `-`. [I] Contract CAM.

### `0195A3D0` UpdateRendererForActiveCamera

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 61; relocation locations `-`. Pseudo-C: target/pseudoc/01/0195A3D0.c. Census class `-`. [I] Contract CAM.

### `0195B1B0` RenderPhaseType44_UpdateViewport

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/0195B1B0.c. Census class `-`. [I] Contract CAM.

### `0195B800` ActivateViewportForRender_195B800

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/01/0195B800.c. Census class `-`. [I] Contract CAM.

### `01962A10` ActivateViewportForRender_1962A10

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 3; relocation locations `-`. Pseudo-C: target/pseudoc/01/01962A10.c. Census class `-`. [I] Contract CAM.

### `01963C70` ActivateViewportForRender_1963C70

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/01/01963C70.c. Census class `-`. [I] Contract CAM.

### `01963F50` EvaluateRetailCameraAgainstTlsActiveCamera

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 42; relocation locations `-`. Pseudo-C: target/pseudoc/01/01963F50.c. Census class `-`. [I] Contract CAM.

### `01965E70` ActivateViewportForRender_1965E70

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/01/01965E70.c. Census class `-`. [I] Contract CAM.

### `019669D0` PrimaryCameraSetupRenderPhase_UpdateViewport

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/019669D0.c. Census class `-`. [I] Contract CAM.

### `019678A0` ActivateViewportCameraConstants

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 80; relocation locations `-`. Pseudo-C: target/pseudoc/01/019678A0.c. Census class `-`. [I] Contract CAM.

### `01968280` RenderPhaseType18_UpdateViewport

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/01/01968280.c. Census class `-`. [I] Contract CAM.

### `01969820` ActivateViewportForRender_1969820

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 7; relocation locations `-`. Pseudo-C: target/pseudoc/01/01969820.c. Census class `-`. [I] Contract CAM.

### `01969FC0` ActivateRetailCameraConstants

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 54; relocation locations `-`. Pseudo-C: target/pseudoc/01/01969FC0.c. Census class `-`. [I] Contract CAM.

### `0196B950` ConstructCameraCpuObject

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 54; relocation locations `-`. Pseudo-C: target/pseudoc/01/0196B950.c. Census class `-`. [I] Contract CAM.

### `0196C4A0` ActivateViewportCore

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 59; relocation locations `-`. Pseudo-C: target/pseudoc/01/0196C4A0.c. Census class `-`. [I] Contract CAM.

### `0196D630` UpdateCameraConstantBinding

[R] Boundary side `RENDERER`; mapped direct game sites 19; scanner direct callers 28; relocation locations `-`. Pseudo-C: target/pseudoc/01/0196D630.c. Census class `-`. [I] Contract CAM.


[R] Representative edge `002EA997` from `002E88C0`; recorded setup `rdi=mov rdi, r15`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `0196E600` ActivateViewportForRender_196E600

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 3; relocation locations `-`. Pseudo-C: target/pseudoc/01/0196E600.c. Census class `-`. [I] Contract CAM.

### `0197A7F0` BindRenderConfigurationToContext

[R] Boundary side `RENDERER`; mapped direct game sites 51; scanner direct callers 70; relocation locations `-`. Pseudo-C: target/pseudoc/01/0197A7F0.c. Census class `-`. [I] Contract PASS.


[R] Representative edge `02BB605A` from `02BB3BA0`; recorded setup `rdi=mov rdi, qword ptr [rdx + 0xc68] ; rsi=mov rsi, qword ptr [rdx + 0xc70] ; rdx=mov rdx, r12 ; rcx=mov rcx, qword ptr [rsi + rax*8 + 0x188] ; r8=movzx r8d, byte ptr [rsi + 0x658] ; r9=mov r9d, dword ptr [rbp - 0x95c]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `01988680` SetupInitialFrameTargets

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 1; relocation locations `A398B68,A398BE8`. Pseudo-C: target/pseudoc/01/01988680.c. Census class `R-ctx`. [I] Contract TGT.


[R] Prior static map evidence: 019886BF calls 019889D0; 0198873E; 01988766 aux color bind; 019887xx. [I] Prior map interpretation (verify at the entry): Initial frame setup: call BeginRendererFrameRecording; store TSC at RendererInitialFrameSetupObject+8; record GPU frame-start timer into the frame-timer ring (ring RendererFrameRecordingReadyByte+616, slot = low dword of setup object +16): ready byte, EventWrite 57/ReleaseMem 40; once-only: when StartupAuxiliaryClearSelectionMode in set 0x3FB9E (mode<=17) select aux colour view RendererInitialAuxiliaryColorView + depth view RendererInitialAuxiliaryDepthView, PrepareSelectedRenderTargets(ctx,0xFF,1,1) (clears them) and record access 131; once-only secondary output target (RendererAlternateOutputTargetArray[RendererSelectedOutputIndex]) cleared the same way when RendererConfiguredSecondaryOutputEnable==1; store TSC to a1+16; return 1..


[R] Representative edge `0318C899` from `0318C870`; recorded setup `rdi=mov rdi, qword ptr [rip + 0xb52a80f]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `01989580` PrepareSelectedRenderTargets

[R] Boundary side `RENDERER`; mapped direct game sites 22; scanner direct callers 62; relocation locations `-`. Pseudo-C: target/pseudoc/01/01989580.c. Census class `R-ctx`. [I] Contract TGT.


[R] Prior static map evidence: 01989580; DmaData at ~01989xxx x2; 01989C88 Materialize call. [I] Prior map interpretation (verify at the entry): Begin-render-pass equivalent: make the currently selected colour targets (mask a2 over ctx+0x1250..: view records at ctx+74960+8*i, count ctx+75036) and depth view (ctx+75024) ready for rendering: record resource access (157 = write-color), per-subresource fast-clear/metadata state (resource flags +90/+92/+63 format class) via DcbDmaData writes of clear-state dwords into the target metadata (registry entry +124), flush/sort deferred operation records (ctx+75408, 24 B each) with SortRetailDeferredOperationRecords/ProcessDeferredRendererOperations, materialise pending colour fast-clears (MaterializeColorTargetClear@001945B0, PackClearColorForFormat), perform depth/HTILE and aux clears by toolkit compute (InitAgcToolkitProgramBank, DispatchToolkitComputeWithBufferView) or a default clear draw (RecordDefaultClearDraw), then bookkeeping for the next draw..


[R] Representative edge `0113CC07` from `0113C130`; recorded setup `rdi=mov rdi, r15 ; rsi=mov esi, 0xff ; rdx=xor edx, edx ; rcx=xor ecx, ecx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `01A238B0` ApplyRetailUiMaterialSelection

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 15; relocation locations `-`. Pseudo-C: target/pseudoc/01/01A238B0.c. Census class `-`. [I] Contract PASS.


[R] Prior static map evidence: 01A239B0,01A24287,0299AFCA. [I] Prior map interpretation (verify at the entry): Select Scaleform material: selector -> jump table 01A2390B -> key -> effect-row (g_uiMaterialEffectIndex 09EBBF90) -> technique hash (g_uiMaterialTechniqueKeys 09EB9368) -> SelectRetailUiMaterialLinkedPass 01A23A3B; 01A23A60 reads [HAL+0x9BA0].

### `021E5EE0` sub_21E5EE0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/02/021E5EE0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `022ED9F0` BindRetailRenderTargetBacking

[R] Boundary side `RENDERER`; mapped direct game sites 3; scanner direct callers 3; relocation locations `A3E6378`. Pseudo-C: target/pseudoc/02/022ED9F0.c. Census class `R-ctx`. [I] Contract TGT.


[R] Representative edge `0050CC50` from `0050C0F0`; recorded setup `rdi=mov rdi, rbx ; rsi=mov rsi, qword ptr [r10 + 0x18] ; rdx=mov edx, r9d ; rcx=mov rcx, r8`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `02601860` sub_2601860

[R] Boundary side `RENDERER`; mapped direct game sites 4; scanner direct callers 15; relocation locations `-`. Pseudo-C: target/pseudoc/02/02601860.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `00322506` from `0031E420`; recorded setup `rdi=mov rdi, qword ptr [rsp + 0x30] ; rsi=mov rsi, r15 ; rdx=xor edx, edx ; rcx=xor ecx, ecx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `02605850` sub_2605850

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A34D578`. Pseudo-C: target/pseudoc/02/02605850.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `02609760` draw_row181_sphere_record0

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/02/02609760.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `036B95FD` from `0369E590`; recorded setup `rdi=mov edi, 3 ; rsi=mov esi, dword ptr [rbx + 8]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `026A4070` sub_26A4070

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/02/026A4070.c. Census class `-`. [I] Contract REVIEW.


[R] Prior static map evidence: job record type 80 fn 026A4070. [I] Prior map interpretation (verify at the entry): Render job type 80 (0x50): camera reset + visibility compute helpers (no direct AGC).


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `028AC9A0` sub_28AC9A0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 3; relocation locations `A1B8408,A1B85C0,A1B8758`. Pseudo-C: target/pseudoc/02/028AC9A0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `035BAF40` sub_35BAF40

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/03/035BAF40.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `040094A0` sub_40094A0

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 15; relocation locations `-`. Pseudo-C: target/pseudoc/04/040094A0.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `00322551` from `0031E420`; recorded setup ``. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `053084E0` BindRetailRegularCallbackTargets

[R] Boundary side `RENDERER`; mapped direct game sites 6; scanner direct callers 2; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract TGT.


[R] Representative edge `0113D74E` from `0113C130`; recorded setup `rdi=mov rdi, qword ptr [rax - 0x28] ; rsi=xor esi, esi ; rdx=lea rdx, [rbp - 0x90] ; rcx=xor ecx, ecx ; r8=mov r8d, 1`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `062B0250` WarmPostFxRenderConfigurationsA

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract PASS.

### `062DB7A9` gap_after_sub_62DAE60

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `062DCB80` sub_62DCB80

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A34E178`. Pseudo-C: target/pseudoc/06/062DCB80.c. Census class `R-ctx`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `062F6C70` BindAttachmentPairWithOptionalDepth

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/062F6C70.c. Census class `R-ctx`. [I] Contract TGT.

### `0632BC00` PrepareRetailSrCameraConstants

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0632BC00.c. Census class `R-ctx`. [I] Contract CAM.


[R] Representative edge `0369E8FD` from `0369E590`; recorded setup ``. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `06339D89` gap_after_BeginRetailVisibilityPhaseOne

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0633A020` sub_633A020

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/06/0633A020.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `064556AF` from `06455680`; recorded setup ``. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `0633D990` BindWeatheringVariantRenderConfig

[R] Boundary side `RENDERER`; mapped direct game sites 64; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0633D990.c. Census class `-`. [I] Contract PASS.


[R] Representative edge `0633CCBC` from `0633B760`; recorded setup `rdi=mov rdi, rbx ; rsi=mov esi, r14d ; rdx=xor edx, edx ; rcx=xor ecx, ecx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `0634FAA9` gap_after_sub_634FA80

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `063509E0` sub_63509E0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A34DB48`. Pseudo-C: target/pseudoc/06/063509E0.c. Census class `R-ctx`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `0635409B` gap_after_sub_6353FE0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0638A060` sub_638A060

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 2; relocation locations `A38C098`. Pseudo-C: target/pseudoc/06/0638A060.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `0638A050` from `06389FF5`; recorded setup `rdi=mov rdi, r14 ; rsi=mov rsi, rbx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `0638B780` sub_638B780

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0638B780.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `063DFAF2` gap_after_sub_63DFAD0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `063DFD20` sub_63DFD20

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A38C258`. Pseudo-C: target/pseudoc/06/063DFD20.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `06455A40` sub_6455A40

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `9ED2A00`. Pseudo-C: target/pseudoc/06/06455A40.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `0645C010` sub_645C010

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/06/0645C010.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `036BC1BD` from `0369E590`; recorded setup `rdi=lea rdi, [rip + 0x8815aa3] ; rsi=mov esi, dword ptr [rip + 0x725d8ea]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `0645C430` sub_645C430

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0645C430.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0646D340` sub_646D340

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/06/0646D340.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0646DC80` sub_646DC80

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0646DC80.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0646E570` sub_646E570

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/0646E570.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0648E6C0` PushRendererStateStack

[R] Boundary side `RENDERER`; mapped direct game sites 3; scanner direct callers 4; relocation locations `-`. Pseudo-C: target/pseudoc/06/0648E6C0.c. Census class `-`. [I] Contract STATE.


[R] Representative edge `0113EBCA` from `0113EB20`; recorded setup `rdi=mov rdi, qword ptr [rax - 0x28]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `064A88A0` sub_64A88A0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/06/064A88A0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `06506980` sub_6506980

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/06506980.c. Census class `R-ctx`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `06509020` sub_6509020

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/06/06509020.c. Census class `R-ctx`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0654C590` RetailFullReadyCameraProjectionCallback

[R] Boundary side `MIXED`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/06/0654C590.c. Census class `-`. [I] Contract CAM.

### `06560540` sub_6560540

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/06/06560540.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `06560580` sub_6560580

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/06/06560580.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `06577140` sub_6577140

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A34EC20`. Pseudo-C: target/pseudoc/06/06577140.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `06583400` sub_6583400

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A34EC60`. Pseudo-C: target/pseudoc/06/06583400.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `065C1D80` sub_65C1D80

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A1BDD28`. Pseudo-C: target/pseudoc/06/065C1D80.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `0819E310` sub_819E310

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A284458`. Pseudo-C: target/pseudoc/08/0819E310.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `081B4040` sub_81B4040

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/08/081B4040.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `081B4100` sub_81B4100

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/08/081B4100.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `081B41C0` sub_81B41C0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/08/081B41C0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `081B426A` gap_after_sub_81B41C0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `081D2BF0` sub_81D2BF0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/08/081D2BF0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `081D2C70` sub_81D2C70

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: target/pseudoc/08/081D2C70.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `0821818C` gap_after_sub_8218160

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `-`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `084E1C10` sub_84E1C10

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/08/084E1C10.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `084E2CB0` sub_84E2CB0

[R] Boundary side `RENDERER`; mapped direct game sites 3; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/08/084E2CB0.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `003298B9` from `00329690`; recorded setup `rdi=mov rdi, r14 ; rsi=xor esi, esi ; rdx=mov rdx, r12 ; rcx=mov rcx, qword ptr [rbp - 0x48] ; r8=mov r8d, ebx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `085277B0` BuildTargetBindingRecords

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 3; relocation locations `-`. Pseudo-C: target/pseudoc/08/085277B0.c. Census class `-`. [I] Contract TGT.


[R] Representative edge `0855295A` from `085528CF`; recorded setup `rcx=movzx ecx, ax ; r8=movzx r8d, r9b`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

### `08541C10` sub_8541C10

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC528`. Pseudo-C: target/pseudoc/08/08541C10.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08550C40` gap_after_sub_8550BB0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC530`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08550C90` gap_after_sub_8550BB0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC538`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08550CE0` sub_8550CE0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC540`. Pseudo-C: target/pseudoc/08/08550CE0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08552A90` sub_8552A90

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC848`. Pseudo-C: target/pseudoc/08/08552A90.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08552CE0` sub_8552CE0

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC850`. Pseudo-C: target/pseudoc/08/08552CE0.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08552F10` sub_8552F10

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC858`. Pseudo-C: target/pseudoc/08/08552F10.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `08553170` gap_after_sub_8552F10

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 0; relocation locations `A3DC860`. Pseudo-C: -. Census class `-`. [I] Contract REVIEW.


[I] Gate: resolve the relocation receiver constructor and indirect caller, then its first reachable state or graphics effect.

### `089E2A50` sub_89E2A50

[R] Boundary side `RENDERER`; mapped direct game sites 0; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/08/089E2A50.c. Census class `-`. [I] Contract REVIEW.


[I] Gate: prove no surviving incoming edge from relocated data and adjacent tails; otherwise recover first effect and exact signature.

### `08C827E0` sub_8C827E0

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/08/08C827E0.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `035AEAC4` from `035AAAC0`; recorded setup `rdi=mov rdi, qword ptr [rip + 0xb1bb44f] ; rsi=lea rsi, [rbp - 0x8c0]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `08C87730` sub_8C87730

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/08/08C87730.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `035AD2D3` from `035AAAC0`; recorded setup `rdi=mov rdi, qword ptr [rbx + 0x758]`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `08D55630` sub_8D55630

[R] Boundary side `RENDERER`; mapped direct game sites 1; scanner direct callers 1; relocation locations `-`. Pseudo-C: target/pseudoc/08/08D55630.c. Census class `-`. [I] Contract REVIEW.


[R] Representative edge `08D55610` from `08D555D0`; recorded setup `rdi=mov rdi, r15 ; rsi=mov esi, r14d ; rdx=mov edx, ebx`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.


[I] Gate: resolve actual GPR/XMM or stack inputs at the listed game edges and result/field uses after return; then assign the exact owner and derive fixtures.

### `08ED15A0` SetRetailUiBlendMode

[R] Boundary side `RENDERER`; mapped direct game sites 2; scanner direct callers 2; relocation locations `-`. Pseudo-C: target/pseudoc/08/08ED15A0.c. Census class `-`. [I] Contract STATE.


[R] Representative edge `00513754` from `00512B40`; recorded setup `rdi=mov rdi, rbx ; rsi=mov esi, 1 ; rdx=mov edx, 1 ; rcx=mov ecx, 1`. [I] Full per-site inputs are in `boundary_edges.tsv` filtered by this VA.

## Additional integration evidence for review rows

- [R] `sv-frame/src/startup_frame_projection.rs` has `RegularProjectionActivation::{prepare,capture}` and a **different** 0x120-byte parameter snapshot plus 15 phase masks. It checks publication against `0654C590`, limits its ordinary route to selector/override/TLS conditions and uses the existing CPU activation. [I] Reuse the capture/model inputs, not the shape refusals or stock execution as the final implementation of the MIXED callback. Compare the ordinary-row TLS handshake and bytes first, then recover the override/alternate-row branch roles from the callback. Do not equate this snapshot to the 480-byte GPU payload.
- [R] `002E8490` and `084E2CB0` call `ApplyEffectTechniqueBindingsToContext`; `084E2CB0` also calls `UpdateModelGeometryContextState`. [I] Join these to PASS only after classifying the geometry-state mutation and bind ownership; verify technique switch with unchanged mesh and mesh change with unchanged technique separately.
- [R] `02601860` has `PublishTransientShaderConstantRecord`, slot replacement/release and `UploadAndBindTransientBufferViewDcb`; `040094A0` invokes rotating-frame constant bind and phase constant flush. [I] Extend the existing constant-range and binding owners; preserve replacement order and the old owner release on overwritten slots. Pin size and slot from each incoming edge and verify same-slot replacement under two outstanding generations.
- [R] `02609760` sequences target selection, technique recipe, transient uploads, frame state publication and state pop; `08D55630` adds prepare, DrawAuto and a worker semaphore path. [I] These are composite emitters, not replaceable with TGT alone. Recover ordered branch transcripts and attach TGT/PASS/constant/draw/sync at the respective operations; include GPU-free transcript tests for target -> prepare -> draw -> restore and early return.
- [R] `003324B0` reaches technique-group lookup and scene model batches; `08C827E0` reaches transient rectangle construction and technique selection; `08C87730` reaches camera constants, publication and drawable LOD drawing. [I] Preserve producer data at those calls, resolve remaining inline operations before identifying the exact seam. Test sparse/no-op batch and conditional restore rather than just a nonempty launch.
- [R] `011ED530` calls `ReplaceLegacyTextureSlotRefAndRelease`. [I] Find the slot index and old/new object ownership before delegating to the existing bind owner; GPU-free test should distinguish replacing the same object, clearing, and retiring a distinct previous object.
