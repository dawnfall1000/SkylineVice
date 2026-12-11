# First-world lighting and post: static producer contracts

**Static contract handoff, not a rendered-world or complete shader-parity claim.** No build, test, title boot, GPU work, database mutation or runtime implementation was performed. Selected SARC0001-first-view gates remain **UNKNOWN**. Do not boot through the outstanding producer/shader joins below, remove required-output refusals, disable enabled GI/RT, or present a geometry debug blit as acceptance.

## Source pins and reading order

- Runtime under assessment: `984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2` (abbreviated **R**). All runtime paths below are relative to that git object, not this older documentation worktree.
- Parent report: `38c22329403a4bb743425815d5c5bee0ede1e1bf`, `docs/engine/gameplay-integration-status.md` (**D**). `wt/t_f72de62d` names this branch; `wt/t_f72de62d984c0e8f/report38c22329` in the brief denotes two pins, not a valid single revision token.
- Documentation workspace base: `461e7a9d52db32dce5b44a058eb4abb90e53e462`. No runtime branch was merged into it.
- Retail evidence: `D:/SkylineVice/target/pseudoc/<AA>/<VA>.c` (**P**, original ELF virtual addresses), `target/wk-spec-S5/post_dis.txt` (**A**), and `_decomp/ps5-retail/eboot.elf`. `evidence.json` pins the actually consulted local inputs by hash. A current export name/comment is not independent proof of its claimed identity; body/ELF corrections take precedence.
- Ordering roots: D:`docs/engine/native-renderer-spec/S5/passlist_mainview_0369E590.tsv`, `passlist_post_03837D00.tsv`; minimum D:`S6b/spec.md:65–100`.

**Implementation authority:** this README, `contracts.tsv`, `lighting-worklist-cut.md`, `shadows.md`, `temporal-detail.md`, `post-joins.md` for the tuple/format provenance, and `output-handoff.md` for the final overlay distinction. `lighting.md`, `lighting-joins.md` and `post.md` are retained recovery notes with explicit supersession warnings; their earlier guesses are NOT implementation contracts. `contracts.tsv` excludes superseded rows or corrects their facts. Per-shard TSVs remain provenance, not a second authority.

## Finished diagnosis

R:`crates/skylinevice-arena-host/src/post/native_lighting/passes.rs` exposes only `TileMaskReset` as a GPU-recording `NativeStep`. `GpuTimerBegin` is profiling replacement with no GPU work. Registration of seven `NativePass` objects is not execution of their selected producers. `Action::Skip` succeeds after logging; its comment that no *implemented sub-step* consumes the absent outputs does not establish that the real title's lighting/post consumers need no output.

R:`crates/skylinevice-arena-host/src/post/native_post/chain.rs:43–57` starts all recorder slots at `None`; no live installation is established by its registration API. R:`.../native_post/table.rs:91–102` labels PO-16/20/25/27 `RefuseOutput`, and `chain.rs:214–237` preflights them. Those labels are native policy, not proof that each span writes the same image. Branch-qualified actual destinations are below. Changing `RefuseOutput` to `Skip` cannot implement them.

The first-world requirement is **T0 + T1 + T2 + T5**; enabled T3 GI/RT becomes required. Tiled and legacy work are not proved to be mutually exclusive alternatives: `019850A0` has its own settings gate, and `062F6D30` appears later in the same mainview body. Preserve both selections. Loading-phase r350a values do not settle the selected world frame.

## Corrections that change implementation

1. `062FBA30`, previously named `BuildDeferredTiledCpuWorkLists`, sorts existing 32-byte entries and folds a depth maximum. Collection and post-sort production are inline in `062F6D30`. Retain the meaningful current name and add the correction as a canonical comment; do not install only the sort as a worklist owner.
2. `0x3472EF9E` in `019850A0` is a **texture dictionary hash**, not a proved lighting technique. `019874A0` records six vertices per item with 48-byte vertices, not three fullscreen triangles. Its caller also has a distinct three-vertex prepass.
3. Per-light records are `512 * light_count` bytes written into mapped **D6FF2F0**. The first subsequent copy to **D6FF2E8** is **0x1002 bytes** of depth bins plus half-float maximum. The two other copies are separate 0x30-byte bitsets. The pseudo-C's function-like expression for 0x1002 was wrong.
4. Proxy draws have no color/depth attachments in this scope. Their semantic output must be traced through shader storage accesses, not invented as a G-buffer MRT write.
5. The TAA2 result occupies a 64-byte caller record but only **56 bytes are initialized/copied**. `062ED320` copies **previous history into current output**, not current output into history. Persistent bank rotation and transient output-triplet swapping are different operations.
6. **BF0E1D0 working post image, final selected output image, and AFAEDF8 UI-overlay source are distinct identities.** PO-20's four-byte BF0BFB0 transfer is a descriptor-index payload, not a full-image copy into presentation. Do not carry that PS5 descriptor index into the native shader ABI.

Evidence for 1–4: `lighting-worklist-cut.md`, P:`019850A0:231–285`, `019874A0`, ELF `062F7483–7DB1`. Evidence for 5: P:`062ED320:33–70`, `062EAE60:1688–1696`; A:`03842D56–03842D76`. Evidence for 6: `post-joins.md`, `output-handoff.md`, P:`05307AC0:81–129`, `0113C130:831–1293`, `02F5F0C0:118–142`.

## Ordered ownership graph

```text
T0 frame/camera + T1 real geometry/depth publications
  | same-generation views, camera T/P/K, material/pass identity
  +-- range 68: gated legacy 019850A0
  |      item draw -> child+7FE8 -> mipgen
  |      item draw -> child+8028 -> [optional child+8030 draw] -> mipgen(8028)
  |      next CPU binds: 0093F9B0; weathering 0633B760
  +-- range 69: cascade setup 0644F760 (NOT caster geometry)
  |      caster geometry is separate shadow job/list work
  +-- range 70: tiled 062F6D30
  |      gather/sort -> D6FF2F0 light records
  |                  -> D6FF2E8 bins; B9AAB20/B9AAB28 flags
  |      depth-prefix -> selected laser/cluster/mask/portal/proxy work
  |      exact storage consumers must bind reflected shader resources
  +-- range 70: cascade classification 0644AFF0
  +-- range 71: composite 0644C9C0 OR async handoff
  |      local classification/minmax may also run inside composite
  +-- ranges 72..75: selected GI/RT/probe/SR dependency chain (if enabled)
  +-- range 81: selected im records / deferred fullscreen helpers
  +-- range 82: selected async reveal 0643D350 (or distinct async-other arm)
  v
03837D00(-1), PO spans in code/CFG order (not one unconditional call per row)
  render scene tuple -> selected temporal owner -> 56-byte result tuple
  bloom/exposure/LUT/tonemap/selected post -> scene/output ping-pong tuple
  final selected output primary E7BBB58[E7BB968], or branch-specific output
  |
  | post returns; independent ordered UI writes overlay view v205
  | normal no-secondary/non-transient source often [AFAEDF8]+8
  v
02F5F0C0: source = v205 view; backing = [v205+8]
           destination = explicit a2 OR indexed primary / HDR transient target
           blend overlay into already-produced world output -> callback finish
```

This describes static branch-qualified edges, not a live SARC0001 execution. Tuple swaps and secondary/HDR alternatives must be represented explicitly. No direct post assignment into the ordinary callback overlay was established; producing the world into that overlay instead of the selected primary would conflate two independently owned images.

## Producer / next consumer / why it cannot be skipped

| Publication | Exact identity / range and next consumer | Required consequence |
|---|---|---|
| Legacy item targets | child `+7FE8` RGBA8 512² mip6; `+8028` RG8 1024² mip6; `+8030` R8 1024² mip1. In-function bindings, P:`0093F9B0:498–503`, P:`0633B760:638–648`. | A selected draw and mip chain initialize sampled inputs; allocation/clear alone is not the selected result. Feature is required only when its own title gate selects it. |
| Sorted tiled light records | D6FF2F0 current rotating child, 384-record capacity, written prefix count×512. `009296F0:142–188` binds through `0092E5C0`, word C036AA8. | Classifier/deferred-lighting payload must agree with the selected shader ABI. Native descriptor-free records are not a drop-in replacement for the packed console payload. |
| Depth bins | D6FF2E8 typed view, copied bytes `[0,0x1002)`; next bind word C036AAC in `009296F0:188`. | Wrongly uploading light records here destroys the depth/light interval lookup. Empty input still publishes initialized bins/footer. |
| Tiled flag masks | B9AAB20 and B9AAB28, 12×u32 each, sorted-light namespace. Proxy pass record `+16` consumes B9AAB20. | Preserve permutation and distinct predicates. An all-zero replacement drops selected light/shadow work. |
| Cascade processing/resolve | BE85BE8 format 0x3D and BF0 companion share backing. `00931B10:247–248` binds BE8 backing sampled via C0369F4; `0092F9B0:320–328,628–638` binds BF0 storage via owner word+120. `0633B210:214–222` declares BE8 sampled access before weathering driver. | Shared aliases require a coherent publication. These are actual CPU bindings; shader byte/read liveness and first-world branch remain separate proof obligations. No claim that range-71 composite feeds earlier range-70 tiled work in the same frame. |
| Cascade indirect payload | BE7EF20 CPU records and BE846A0 quad count from `0298FF80`; reveal uploads count×64 bytes, reads 18 indirect slots at 32-byte stride from owner+10. | Label readiness is not argument generation. Writer allocation join and final storage consumers remain OPEN, so selected reveal is not implementation-ready merely from the wrapper. |
| Temporal histories | owner B3D2DB0 bank root/view pairs listed in `temporal-detail.md`; recipe 6 current render history -> recipe 0 main resolve -> optional recipe 8 transient filter; sampled output history read by owner vslot6 before the next recorder. | Keep old-read/current-write indices, init/reset, sampler updates and escaped output leases. Skipping reconstruction yields stale/uninitialized downstream tuple resources, even when UI can present. |
| Post staging/final output | Initial tuple BF1A3A0/BF1A3A8 and BF0F148/BF0F150; later scene/output tuple CD4E250 and selected primary E7BBB58[index], with conditional permutations. Final overlay compositor loads/writes selected destination and separately samples v205. | A valid overlay draw cannot replace absent world/tonemap output. Correct source/destination identity is required before recorders can be admitted. |
| Exposure/LUT | `01FED3A0` embedded active subrecords write their own UAVs; PO-16/18/25 use exposure/LUT/working intermediates; temporal-detail enumerates exact raw owner fields. | If selected consumer samples them, they are dependency outputs, not optional cosmetics. Feedback creator/retirement is still OPEN. |

## Typed handoff interfaces (design contract, not implemented Rust API)

Reuse existing registries, roots, bind tables, ring, frame graph and completion leases. These records are native-only, not padded guest objects:

```text
FrameSelection = {view_id, render_extent, output_extent, title_gate_snapshot,
                  scene_row_identity, selected_primary, selected_secondary, hdr_mode}
TargetRef      = {engine_view_identity, backing_identity, publication_generation,
                  leased_native_view, normalized_subresource_range, format, extent}
PassSelection  = {mounted_effect_identity, selector_ordinal, relative_variation,
                  matched_recipe/pass, reflected_stage_resource_paths}
LightBatch     = {buffered_title_list_identity, sorted_light_ids, camera_inputs,
                  semantic_light_inputs, optional_resource_TargetRefs,
                  four_proxy_buckets, depth_bins_0x1002, flags_A_0x30, flags_B_0x30,
                  previous/current_slot_map, pending_title_CPU_writes}
TemporalFrame  = {176_byte_input_field_provenance, resident_history_bank,
                  independent_history_read_write_indices, transient_triplets,
                  56_byte_result_publication, pending_title_CPU_writes}
PostFrameState = {view_id, scene_tuple_7_refs, output_tuple_7_refs,
                  temporal_selection, working_targets, selected_output_TargetRef}
RecordedStep   = {actual_shader_or_copy_identity, read_ranges, write_ranges,
                  completion_leases, committed_CPU_publications}
```

`PostFrame` at R:`.../native_post/chain.rs:33–40` currently has only view/temporal; it cannot carry the recovered tuple/resource/history ownership by itself. Extend the native producer state, not the console thread-state mirror. A resource must be acquired as a coherent generation+range+lease before preparing bindings. Do not independently relookup a reused address between header acquisition and submission.

Constants: keep camera T/P/K delta semantics and title-selected per-pass updates. Legacy settings publish 48 bytes and item helper publishes a separate 32-byte record; TAA owner publishes 208 bytes at owner+B8 and nested TAA uses another 208-byte block, not the same allocation. Persistent bind-table constants pin content pages as well as native allocation lifetime. CPU slot/dirty bookkeeping that only emulates console state is not a new game-visible output; sampler LOD policy, jitter, history indices, capability cache and published view references are.

Retirement: stock owner-release/rebuild is a CPU ownership event. Preserve it, but hold native target/view/descriptor/upload leases through all actual recorded consumers and escaped tuple references. GPU last-use is native completion, not title parity, job return or a speculative retail label value. Exact usage masks/queue transfers belong to the owning recorder after the selected shader access set is known. Vulkan synchronization chapter was consulted and cached locally; this report does not supply a tested Vulkan barrier implementation.

## Disjoint implementation ownership

These are file boundaries for the parent integrator; **not extra tasks automatically dispatched**. Broad shader-liveness/frontier work remains with the diagnosing orchestrator until it can issue a finished brief.

| Owner | Exclusive files | Exact diagnosed change / gate |
|---|---|---|
| L0 CPU tiled producer | new `post/native_lighting/worklists.rs` (+ own tests file) | Implement collect/filter/sort/bin/flag/history/bucket contract of `lighting-worklist-cut.md`; retain resource identities before descriptor extraction. CPU algorithm can be authored independently; do not bind the typed payload to stock shader consumers until their ABI is recovered. |
| L1 native selected lighting | new `post/native_lighting/record.rs` | Bind real light/bin/flag resources and selected effect recipes to existing TiledPipeline/laser/bounds owners. Requires listed shader load/bit-use join; no default binding numbers or heap-index emulation. |
| L2 legacy items | new `post/native_lighting/legacy.rs` | Separate prepass/item streams, three target identities and two mipgen points from `lighting-joins.md`; acquire dictionary texture by hash as a resource, never as a technique. Runtime selector ordinals remain frame inputs. |
| S cascade | new `post/native_lighting/cascade_record.rs` | Carry shadow view/scene row and selected pass-list/FXDB identities through setup, classify/minmax, composite/reveal branches of `shadows.md`. Caster geometry stays with existing shadow-list job owner; do not count target preparation/copy as caster rendering. Indirect producer/storage consumer gaps must close before reveal admission. |
| T temporal | `native_post/temporal.rs`, new `temporal_record.rs` and own tests | Preserve original mode selection separately from native PSML replacement policy; build typed input/history/result publication and recipes 6/0/8, branch-specific copy/nested work. Find exact rotation call before installing persistent bank advancement. |
| P post output | new `native_post/output_record.rs` (+ pass-specific submodules) | Reproduce selected scene/output permutations, exposure/LUT/tonemap accesses and final primary publication; no aliasing BF0E1D0 to overlay owner and no four-byte descriptor upload treated as image content. Requires remaining indirect tuple and shader payload joins. |
| I integration, one writer | `native_lighting/{passes,mod}.rs`, `native_post/{chain,table,entry,mod}.rs`, installer wiring | Land all owners together, extend PostFrame state, register real recorders. Replace `Skip` only for actual selected writes and retain explicit refusal for required missing native operations. Keep profiling-only no-ops separate. Existing `startup_composition.rs` remains final overlay owner, not a duplicate post renderer. R:startup_output.rs:3395–3412 already adopts the ordinary 05307B86 view into REGULAR_TARGETS; abi/startup_arena_regular_composition.rs:254–268 uses the frame's primary lease and startup_composition.rs:950–954 uses LOAD/STORE. Preserve these ordinary-path owners, with HDR/secondary arms separately unresolved. |

No new loader, resource registry, dummy targets, dummy renderer context, fixture pipeline or stock console renderer continuation is proposed.

## Open inputs and promotion rules

1. **Shader payload seam (static):** map selected C036AA8/C036AAC consumers to reflected ResourcePaths, exact loads/bit use, optional resource identities and native descriptor lowering. C90510 mixes numeric payload and console indices; clearing indices is not a valid implementation. Sort equality/NaN paths also remain unproved. See `lighting-worklist-cut.md`.
2. **Shadow writer/consumer seam (static):** exact per-recipe storage sets, indirect-argument producer allocation and async-other arm; no full shader-level last-reader proof for resolve/reveal. Resource-level readers above are closed, not pixel liveness.
3. **Post state seam (static):** indirect tuple writers (blur callbacks), all final destination permutations and resulting initialized overlay/load requirements; ELF 053084E0–05308572 resolves arg5 zero as skipping the explicit PrepareSelectedRenderTargets tail call, not as proof of initialized contents; some raw effect-object identities/selector producers and exposure feedback allocation/destruction remain unclosed. Direct-store inventory is 66 instructions across 38 destinations, not an exhaustive indirect-store audit.
4. **TAA history rotation (static):** vslot17 body and read/write layout are known; enclosing live callsite not yet proved. Do not advance it at an invented submit point.
5. **Selected-world gates/data (dynamic only after static owners/census gate):** real SARC0001 view/scene row, selected output/HDR/secondary routing, selectors/variations and GI/RT gates. A selector ordinal may be runtime data without its algorithm being unknown; read title values, do not hardcode a loading sample. Any selected GI/RT, cascades or exposure dependency is promoted into the required minimum.
6. **Version binding:** these are original retail ELF identities. Resolve 1.002 through the existing symbol map and verify actual registration/body identity; raw original VAs are evidence, not a universal hook offset.

The parent may implement the finished CPU/lifetime/identity portions now. It must not issue an all-pass GPU implementation brief pretending items 1–4 are closed. The downstream integration task owns those final diagnoses and implementation scheduling; actual title validation remains `t_5d9de319`. No boot was used to discover any contract in this report.

## Validation performed on this deliverable

Only documentation/data checks: consistent 14-column TSVs, accepted layer enum, machine-joined authoritative rows with provenance, name queue merged by VA with alternatives retained, evidence file hashes, named-file git diff/whitespace and independent static review. See `validation.json` and `review.md` for actual results; they are not test/build/title results.
