# Renderer context map (`[fs:0]-0x28`): creation, layout, binding, boundary

Static, read-only. Tags: **[R]** read from code (ELF disassembly with capstone over the whole `.text`, `target/pseudoc`, `_decomp-text`, the repo at `D:/SkylineVice-wt/integ`, branch `integ/r267`), **[I]** inferred. Addresses are ELF VA (PE RVA = +0x10000). Nothing under the repo was edited, built or booted. All outputs are in `target/wk-ctxmap/`. Design context: `docs/design/renderer-context.md` (the earlier "CPU-side context with a scratch arena", option A, is dropped, so there is no build-spec section).

## 0. Findings that change the picture

1. **The context is one 0x49100-byte object per thread, created by two constructors only** [R]: `03B2A590` (main, from `InitializeAgcDeviceState 08517CA0` at `0851BEBC`) and `03B2A640` (job workers, from `FrameMarkerWorkerThreadEntry 08BD10E0` at `08BD1488`). A companion object (0x48C80 bytes, `03B2A240`) is built per worker when the post-device flag byte (`RendererPostDeviceFlag`, read at `08BD149A`) is 1 [R branch, I flag identity]. No other site allocates a context. `InitializeRendererContextObjects 0853EBA0` is **not** a context constructor: it builds the six startup camera objects (`ConstructCameraCpuObject 0196B950`), the name is a misnomer [R: callees `0196B950`, `03B23410`].
2. **Only six functions write `[fs:0]-0x28`** [R, ELF scan of all 245k text ranges]: `SubmitRendererCommandSpan 000B44E0` (swap to `0E3BEB70` while interpreting a span, restore at `000B46D2`), `InitializeAgcDeviceState` (`0851BF03`), `StopAndReleaseLegacyAgcOutputs 08532030` (`0853400C`), `RunRetailModeZeroWorkerChild 08BBCF30` (`08BBD16C` set, `08BC1E7A` clear), `StopRetailModeZeroWorkerBank 08BBC850` (`08BBCE2C` clear, not in the brief), `FrameMarkerWorkerThreadEntry 08BD10E0` (`08BD1B2F` clear, `08BD1FAA`/`08BD2767` restore a saved value, `08BD2509` clear).
3. **947 functions load the context from TLS; 1,423 functions touch context fields** (ctx-field signature, see 6.1). Of those, **1,321 are renderer by role, 68 are game-core by role but contain inline context writes (MIXED), 34 are game-core**. The boundary runs *through* the 68 MIXED functions (frame/phase/scene drivers), not between functions. Their inline renderer writes must be split out or the function replaced.
3b. **5,116 call sites** go from game-side code (592 caller functions: 536 outside the context set, the rest MIXED/game-core) into 462 renderer entry points. Two families dominate: resource retirement (`ReleaseRetailBufferRoot 00C95770` 859 sites, `ReleaseTextureBackingReference 00C87990` 373) and resource-access declaration (`RecordResourceAccessBookkeeping 0023F890`, 739 sites in 28 functions).
4. **`[HAL+0x9BA0]` (Scaleform) is not a separate context**: it is a copy of the thread's `[fs:0]-0x28` pointer, re-published from TLS per movie submit (`018E4AAD`, `018E4B28`) [R: `startup_sf_hal_init.rs` header, top-ui-present.md]. The wrapper objects behind `0A3DC2C8/0A3DC5E8` are 16-byte `{vptr, ctx}` objects, one per context id.
5. **Resource retirement reaches other threads' contexts without TLS**: `ReleaseRetailBufferRoot`/`ReleaseTextureBackingReference` decrement a command-segment refcount and append the segment record to its owner's release list `[ctx+0x12180]` through the record's owner pointer (`00C95A26..00C95A3B`) [R]. This is game-core code touching a renderer context with no TLS load.

## 1. Method and limits

- `scan.py` (capstone over the whole code segment, 245,249 function ranges = the 217,128 `pseudoc` ranges plus 28,121 ranges for functions missing from `pseudoc`, among them `08517CA0`, `0853EBA0`, rebuilt from range gaps in `funcs_ext.tsv`; 37 s on 15 cores) tracks registers that hold `fs:[0]`, the loaded context, and `mov`-copies of it, and records every memory operand `[base+disp]` whose base is such a register, or whose displacement lies in the context-signature ranges `0x12100..0x126A0` / `0x1E690..0x1E7B0` (plus indexed table displacements `0x5540, 0x6200, 0x7080, 0x73C0, 0xDAC0, 0xE780`). A function is "context-touching" if it loads the slot from TLS, or touches at least two distinct signature offsets, or uses two indexed table displacements. 
- **Not found by the scan** [I]: functions that only receive the context as an argument and pass it on without touching a signature field or table. They are not in the 1,423. The 46 outside-set functions whose callers are all renderer functions are marked `RENDERER-fwd` in the edge list (fixpoint). Other pass-through forwarders called from game-core appear as `GAME-CORE(outside-set)` callers although they are renderer-side; treat the edge list as a superset on the caller side.
- Reader/writer counts for low offsets (`< 0x12000`) rely on the base register being tracked as the context; functions without a TLS load that use only the strong-offset heuristic are flagged in `game_reads.tsv` (`base_basis`).
- The side classification is **[I]**; its basis per function is in `boundary.tsv` (`evidence`, `confidence`). The rmap module labels (`not-renderer`, ...) were not used as a deciding signal: 4,434 of the 7,211 raw hits were in `not-renderer` ranges and a sample showed they are pass code (so the range labels are unreliable here).

## 2. (a) Creation

### 2.1 Objects, sizes, vtables [R unless marked]

| object | created by | size / align | allocator | vtable chain | count |
|---|---|---|---|---|---|
| main (mode-one) context | `03B2A590 AllocateAndConstructRendererContext` called at `0851BEBC` in `08517CA0`; then `03B2A820` at `0851BECC` (mode 1); published at `0851BF03` | **0x49100 (299,264), align 0x100** (`03B2A59D`: `edi=0x49100, esi=0x100`) | `RetailTlsAllocatorAllocate 005D0100` (engine host allocator), zeroed by `memset` | `0A398FA8 BaseRendererContextVtable` (set by `03B2A6F0`), then `0A399028 DerivedRendererContextVtable` (`03B2A590` end); relocated slots: derived dtor `0854EB60`, deleting dtor `0854EC40`; base `08526680`/`08526730` | 1 |
| mode-zero worker contexts | `03B2A640 ConstructSiblingRendererWorkerContext`, called at `08BD1488` inside the loop of `FrameMarkerWorkerThreadEntry 08BD10E0` (4 iterations, count word set to 4 at `08BD1457`); same allocation and constructors, then `03B2A820(ctx, 0)`; stored in the scheduler record `[rec+0x28]` (record stride 0x40; `[rbx+0x10]` after `lea rbx,[r14+base+0x18]`) | 0x49100 / 0x100 | same | same | 4 [R loop bound, I that all four iterations run] |
| mode-zero companion (compute/ACB twin) | `03B2A240 ConstructRetailModeZeroCompanionContext` called at `08BD163B` when the post-device flag byte is 1; stored at `[rec+0x30]`; installed in `[fs:0]-0x3F0` by `08BBCF30` (`08BBCF30: *(fs:0 - 1008) = v17`) | **0x48C80 (297,984), align 0x400** | same | `0A3990A8 RetailBaseRendererContextAlternateVtable` (`03B2A3D0`), then `0A398FE8 RetailModeZeroCompanionRendererContextVtable` | up to 4 (`g_retailModeZeroCompanionIdBitmap 0E3CF378`, byte) |
| context-interface wrapper | `GetOrCreateRetailContextInterfaceWrapper 03E95CD0`, indexed by the context id `[ctx+0x12110]`, cached in `g_RetailContextInterfaceWrappers 0E3CF390` | 16 bytes `{vptr, ctx}` | `RetailAllocateFromCurrentThreadAllocator16` | mode byte `[ctx+0x12192]`: 0 -> `0A3DC2C8 RetailGfxContextWrapperVtable`; 1 or 2 -> `0A3DC5E8 RetailComputeContextWrapperVtable`; both 96 slots (0x300 B). Names are inverted (`0A3DC2C8` runs ACB code) [I, ctx-interface-slots.tsv] | one per live context id |

Capacity: `RendererContextFreeIdBitmap 0E3CF388` is seeded to `0x03FF` (`08504FBE`), so at most 10 contexts exist at once [R doc tls-owner]. The Scaleform/UI "context" is the main context (4. above). There is no separate ACB-twin object for the main context: the ACB writer is a sub-object (`+0x121B0` region) of the same 0x49100 block; companions are the separate compute lane contexts.

### 2.2 Constructor sequence, classed

(i) pure CPU engine state, (ii) engine allocator, (iii) console resource or AGC/AgcDriver/VideoOut import, (iv) other (kernel object, global publication).

| step | function / site | what it does | class |
|---|---|---|---|
| 1 | `03B2A59D` | `RetailTlsAllocatorAllocate(0x49100, 0x100)` | (ii) |
| 2 | `03B2A5BC` | `memset(ctx, 0, 0x49100)` | (i) |
| 3 | `03B2A6F0 ConstructBaseRendererContext` | vptr `0A398FA8`; 408 raw-range/camera-constant records at `+0x73C0` stride 0x40 (zero, vptr `0A3DB3B0` per record); zero 16 B at `+0x12130`; `+0x12140=4`, `+0x12150/58=0`; **`sceKernelCreateSema("sema",1,0,0x7FFF)`** -> `+0x12160 = handle+1` (on failure `int 41h`); `+0x12168=0`, `+0x12192=4`; atomic claim of the lowest set bit of `0E3CF388` -> `+0x12110`; link into the neighbour chain through `+0x12108`; `+0x1218C=1` | (i) + one kernel import (iv: `sceKernelCreateSema`, not AGC) |
| 4 | `03B2A5C4..03B2A62C` (rest of `03B2A590`) | clear `+0x121E0 (qword idx 9276)`, `+0x12250`, `+0x122A0`, `+0x122A8`, 32 B each at `+0x12530`/`+0x12548`; embedded vptr `0A3DB270` at `+0x12528`; `03B2A2D0(ctx+0x12610)`: zero the 2,052 deferred-operation record slots (24 B), init 1,840 sampled-descriptor entries (32 B, vptr `RetailTextureSampledAuxiliaryVtable`, type 532) and 880 view entries (vptr `RetailTextureViewVtable`, type 788); zero `+0x40..+0x50`; derived vptr `0A399028`; `+0x490C8=0x7F`; store to the caller's slot (`03B2A62C`) | (i) |
| 5 | `03B2A820 ConfigureRendererContextAndCommandBacking(ctx, mode)` | `InitializeRendererContextDescriptorSubobject(ctx+0x12610)` (`08513E50`): descriptor cursor `+0x12680 = g_retailLegacyRendererContextDescriptorBank + 32*[ctx+0x12110]`, free-list links of the in-object descriptor arrays; `+0x1E798/+0x1E7A8 = ctx+0x49070/+0x49078` | (i) (reads the global descriptor bank created by the device stage) |
| 6 | `02C1FFD0 InitializeRetailRendererContextCommandBacking` | `02C20100`: `+0x0C=0`, mode byte `+0x12192 = 2-mode`, allocate the command-word backing (`RetailTlsAllocatorAllocate(dword_E7BBB1C,4)`) -> `+0x12130` (size `+0x12138`), `+0x12178` list zero, `+0x1218D=1`; mode 0: claim a bit of `RendererContextCommandSlotBitmap 0E3BD3E0` -> `+0x121B0` (else -1); `+0x8=-1`; `InitializeRetailCountStrideBufferBacking(ctx+0x12528, 0x20000,...)` = `02C1F370` (engine buffer-backing creation, calls `01375740`, `01BCB3A0`; **no AGC import in its body**); `+0x125EC = slot` popped from the timing free list `E3B52D0` | (ii) + (iii) via the buffer-backing factory (a native owner stands behind it on our build) |
| 7 | rest of `03B2A820` | `+0x49098/+0x490A0 = qword_ABD5AF8/ABD5AC0` (AGC-derived globals); `+0x490C8` CAS claim (`0x4000000000`, or `0x10000000000` for mode 1); `+0x490D8 = alloc(size from DcbRewind+Jump+EndOfPipe packet-size globals, 128)` from `RenderConfigurationBucketAllocator`; `+0x490E0 = alloc(512 or 2048, 16)` zeroed from the thread tail allocator | (ii); reads the nine packet-size words that only `CacheDcbEventPacketSizes 03E47C10` writes |
| 8 | `0851BED1..0851BF03` | `+0x12118 = &0E384150` (submission-accounting word), `0E7BBBBC=0`, `0E7BBBC0/4 = -7`, then `mov [fs:0-0x28], ctx` | (iv) |
| 9 | `0851C38A` | `+0x12114=0`, publish `0E3BEB70 RendererBootstrapContextSubmitAlias = ctx` | (iv) |
| 10 | `0853EBA0` (reached from the initializer, not a context constructor) | six startup camera objects via `ConstructCameraCpuObject`; first callback can roll the command context over | (i) + context reads |

AGC/AgcDriver/VideoOut imports reached around the main-context constructor, in call order, all inside `08517CA0` [R, `init_calls.txt`]: `sceAgcInit 08517D4A`, `GetRegisterDefaults2 08517D5C/085195F9`, `GetIsTrinityMode 08519860`, `CacheAcbPacketSizes 0851D9B0` (`AcbEventWriteGetSize` + 5 `*GetSize`), `CacheDcbEventPacketSizes 03E47C10`, `InitializeCommandSegmentPool 0851D9F0` (mtype-protects the command storage, builds the 80-byte segment ring), `sceAgcDriverSetTFRing 0851A27C`, `SetHsOffchipParam 0851A2FC`, then (after context publication) `InitAgcToolkitProgramBank 00001340` (62 `sceAgcCreateShader`), `sceVideoOutOpen/SetGlobalBlendSpace/SetBufferAttribute2/Submit.../SetFlipRate/AddFlipEvent/Close`, `DriverRegisterOwner/CreateShader/RegisterResource`. None sits inside the three context constructors themselves: the constructors are class (i)/(ii)/(iv) and the semaphore, with the one buffer-backing factory call.

### 2.3 What our build does at creation today [R]
`InitializeAgcDeviceState` never runs (native device stage replaces it). The device stage runs the title's `CacheDcbEventPacketSizes 03E47C10` (`abi/startup_legacy_descriptor_pools.rs:236`, called with the attached image base before any frame code) and creates the two legacy descriptor pools natively with the title allocator (`startup_legacy_descriptor_pools.rs` header: stock pops/frees them in 26 functions, shutdown `08532030` frees the bases with the title free). No context constructor runs; `skylinevice_reserve_regular_context` (`startup_output.rs:2561`) asserts `[rec+0x28]` and `[rec+0x30]` are zero and registers the slot in `ModeZeroWorkerPool` (sv-frame `renderer_mode_zero.rs`), returning `mode+1`.

## 3. (b) Layout

Full table: **`fields.tsv`** (81 curated ranges, each with class, reader and writer function counts, read and write access counts, the constructor value, the native plan and evidence). Counts come from the 1,423 context-touching functions. Class totals by accesses: engine 59,993; console-cmd 16,861; console-object 3,546; unknown 4,029 (accesses to curated ranges only).

Condensed [R unless marked; per-range evidence in `fields.tsv`]:

| range | meaning | class | readers / writers (fns) |
|---|---|---|---|
| `+0x00` | vptr (`0A398FA8` -> `0A399028`) | engine | 18 / - |
| `+0x10 / +0x18 / +0x20` | current state or program ptr; last-flushed ptr; dirty mask 1 (u64) | engine | 165/148; -; 650/640 |
| `+0x40..+0x39C0`, `+0x39C0..+0x5540` [I], `+0x5540..+0x6200` | bound-pointer tables (class 0, class 1/2, class 3), index `id>>2`, dirty lane `id&3` | engine | 522/522; 167/162; ~544 accesses |
| `+0x6200..+0x73C0` | per-slot length cells (zeroed on every bind) | engine | 62/790 |
| `+0x73C0..+0xD9C0` | 408 raw-range records (64 B, vptr `0A3DB3B0`) | engine | - |
| `+0xDAC0`, `+0xE780` | previous-record and per-slot record tables (republish) | engine | 153/147 |
| `+0x12100..+0x12124` | interface hook ptr, chain link, flag, **context id (+0x12110)**, generation, **accounting-word pointer (+0x12118)**, rollover counter, **work-recorded byte (+0x12124)** | mixed | 208 readers of the id; 472 readers of `+0x12118`; 501 writers of `+0x12124` |
| `+0x12130..+0x12198` | command backing and credit words, semaphore handle, segment release list (`+0x12178..+0x12188`), mode byte `+0x12192` | console-cmd/object | 451/43 (backing); 329/310 (release list) |
| `+0x121B0` | ACB command slot index | console-object | - |
| `+0x121D0..+0x12300` | vertex decl ptr, linked pass (`+0x121D8`), render configuration (`+0x121E0`, conflicts with the ACB reserve word), viewport `+0x121E8`, cached state words, compare cache | engine | 164/170 (decl); 437/429 (cached words) |
| `+0x123B0..+0x123C0` | dirty mask 2 and pending merge word | engine | 500/506 |
| `+0x124D0..+0x12560` | colour view array (8), depth view, count, derived extents | engine | - |
| `+0x125D0..+0x12610` | recipe row pointer and mode bytes | engine | 218/265 |
| `+0x12610..+0x12690` | **DCB sub-object**: begin/end/cur/tail/callback/reserve/segment record/patch/CondExec/descriptor-bank cursor | console-cmd | 153/38 (begin/end); 45/47 (cur/tail) |
| `+0x12690..+0x1E690` | deferred-operation records, 2,048 x 24 B | console-cmd | 100/62 |
| `+0x1E690..+0x1E760` | deferred count, dispatch flag word `+0x1E6A0`, user-data slot tables, slot-valid ymm | console-cmd (count) / engine | 50/52 |
| `+0x1E848..+0x2CC48`, `+0x2CE40..+0x33B40` | 1,840 sampled-descriptor and 880 view entries (32 B each) | console-object | 60/10 |
| `+0x49040..+0x490E8` | hardware-state cache, in-object backing, claim counter, command backing block, tail scratch block | console-cmd/object | - |

Engine fields the renderer functions both read and write (dirty masks, bind tables, cached state, targets, recipe row) are the renderer's own state; they are what the native renderer keeps in Vulkan-shaped native state (design point 2). Console-cmd and console-object ranges have no native counterpart.

### 3.1 Console-state values that make stock code take its non-rollover path (reference only; option A is dropped)
From the reserve idiom [R, families.md]: `p = ([+0x12628] - size) & ~0xF; if p < [+0x12620] + 4*[+0x12640] -> rollover (F1)`. A permanently non-rolling state needs `+0x12620 <= +0x12628` with ample room and `+0x12640 = 0`, deferred count `+0x1E690 = 0` (flush skips the sort/process step), `+0x12670 = 0` (no CondExec), and a valid 80-byte segment record for the refcount increment at `(p-RendererLegacyStorageBaseInput)/CommandSegmentSize*80`. Every one of those is a console-cmd field; none is needed once the renderer is native. `0023F890` first tests `[ctx+0x1218C] == 1` (init 1).

## 4. (c) Binding

| when | who [R] | effect |
|---|---|---|
| renderer init worker | `InitializeAgcDeviceState` `0851BF03` | `[fs:0]-0x28 = main ctx`; alias `0E3BEB70 = ctx` at `0851C38A` |
| mode-zero worker child start | `RunRetailModeZeroWorkerChild 08BBCF30` (`08BBD16C`): `[fs:0]-0x28 = [rec+0x28]`, `[fs:0]-0x3F0 = [rec+0x30]` (companion, only if `RendererPostDeviceFlag==1`); `[fs:0]-0x418` (the dequeued job item) is also written [R pseudo-C 08BBCF30 ~line 620] | per-job context |
| worker exit | `08BC1E7A` clears `-0x28`; `StopRetailModeZeroWorkerBank 08BBC850` (`08BBCE2C`) clears | |
| frame-marker thread | `08BD10E0`: creates the four contexts, saves/restores `-0x28` around its own phases (`08BD1FAA`, `08BD2767`), clears at `08BD1B2F`/`08BD2509` | |
| span interpretation | `SubmitRendererCommandSpan 000B44E0`: swaps the thread's context for `0E3BEB70` for `InterpretRendererCommandSpanBody 0022AA90` and restores (`000B457B/000B45C4/000B46D2`) | submit path only |
| UI | `018E4AAD/018E4B28` copy the thread's context into the Scaleform mesh cache `+0xB0` and `[HAL+0x9BA0]` per movie submit | |
| teardown | `StopAndReleaseLegacyAgcOutputs 08532030`: frees `+0x490E0`, calls `ctx->vt[1]` (deleting dtor `0854EC40`: unlink via `+0x12108`, return id to `0E3CF388`), clears the slot at `0853400C` | |

**Threads that run the renderer code in the boundary list** [I from the code above plus the job queue map in `renderer-decomp/README.md`]: (1) the renderer init/frame worker (owns the main context; runs `RenderFrameWithTemporalReconstruction 03837D00`, UI, device stage); (2) the four mode-zero job workers (`RunRetailModeZeroWorkerChild`; `MainViewRenderPhase_ExecuteJob 0369E590` and the 51 `RenderJobQueue 0E6B70A0` job types run here, with context `[rec+0x28]`); (3) the frame-marker thread (context lifecycle only). There is no separate UI thread: Scaleform runs on whichever thread holds a context.

**What our build does on those threads today** [R]: no guest pointer is ever installed. The native owners keep per-thread identity in Rust: `WORKER_CONTEXT` thread-local (`abi/startup_worker_context.rs:175`, a `RendererContextSlot` from sv-frame `renderer_context.rs`, "no guest pointer is installed or cleared"), `REGULAR_CONTEXT_KEY` thread-local plus `REGULAR_CONTEXT_POOL` (`ModeZeroWorkerPool`) for the four worker records (`startup_output.rs:2561..`), reserved at scheduler reserve (`skylinevice_reserve_regular_context`), attached on the child (`skylinevice_attach_regular_context`), detached at exit. `[fs:-0x28]` stays 0 on every thread; `[fs:-0x3F0]` likewise.

## 5. (d) Our own code that branches on a null context

Mechanisms: (1) Rust or installer thunks that admit only a null context ("`ensure!(.. == 0)`", "admits only a null TLS-0x28"); (2) code that needs a non-null ctx argument; (3) comments recording the assumption. File:line in `D:/SkylineVice-wt/integ`.

| file:line | test | with a real context [I where marked] |
|---|---|---|
| `sched/startup_c25_post_admission.rs:208` | `if self.ctx == 0 { return Ok(0) }` in `pending_deferred` (r137) | would read `[ctx+0x1E690]` and stop the upload if records are pending |
| `sched/startup_c25_post_admission.rs:273` | comment: deferred recorder proves a live context; with none the upload records on the active native recording | would take the legacy deferred recorder route [I] |
| `ui/startup_sf_child_begin.rs:202-206, 741` | `ensure!(hal+0x9ba0 == 0, "child begin with a legacy context")` ("KEEP-b") | refuses the native half, replays stock or stops |
| `ui/startup_sf_default_target.rs:85` | `ensure!(word(hal+HAL_CONTEXT) == 0)` | stop |
| `ui/startup_sf_hal_init.rs:145,146,159,568` | `ensure!(HAL+0x9BA0 == 0)`, mesh cache context 0, params cut with ctx==0, BeginFrame stock-console-only | each refuses; HAL init would take the stock console path (`02C16B20` stores it into `+0xB0`) |
| `ui/startup_sf_hal_draw.rs:975` | `ensure!(hal != 0 && HAL_CONTEXT == 0, "Scaleform draw with a console context")` | refuses the prepared-batch draw |
| `ui/startup_ui_restore.rs:1845, 1960` | `if renderer.is_null() \|\| word(renderer,0x9ba0) != 0 { return Ok(0) }` (stock-only acquire); `arm_restore` gate at `0051373D` for a null context | stock-only acquire path |
| `ui/startup_ordered_ui_viewport.rs:72` | "only a live console context `+9BA0` is refused" | refused |
| `ui/startup_sf_null_texture.rs:292` | `discard()` of pending null binds on a live-context submit | drops the native binds |
| `ui/startup_bink_ui_frame.rs:886` | route 0 = stock replay if live context with a guest effect, else native | stock replay |
| `ui/startup_ui_composite.rs:355-361, 462` | `ABSENT_CONTEXT` op: `context_absent()` then bail ("needs the legacy context (TLS-0x28 absent)") | the absent-context gates would not fire; passes run stock |
| `abi/startup_regular_alias_camera.rs:25` | "the legacy-context arm (`TLS[-0x28] != 0`, `00136B91 -> 0013741A`) is refused here" | refused |
| `abi/startup_nested_display_grid_buffers_facade.rs:12` | null cell / stock context stop | stop |
| `post/startup_ambient_compute.rs:2271-2272, 2351` | `ctx = rd(tls-0x28); ensure!(ctx != 0, "no renderer context at TLS-0x28")`; then writes `ctx+0x12124 = 1` | **this one needs a real context** (currently errors; the test at `:2744` installs a scratch ctx in TLS to exercise it) |
| `prim/startup_state_flush.rs:149`; `sv-prim/startup_reader_draws.rs:946`; `startup_reader_chokes.rs:749, 950`; `startup_toolkit_ops.rs:1251`; `prim/startup_water_draws.rs:390`; `prim/startup_weathering_tiled_draw.rs:98`; `prim/startup_config_bind.rs:178`; `sched/startup_row180_hair_global_buffers.rs:770` | `ctx == 0 -> Err` / `ensure!(ctx != 0)` | these owners take the ctx **argument** of the stock call (rdi) and read CPU fields (`CTX_PRIMITIVE 0x1222D`, `CTX_COLOR_COUNT 0x1251C`, `CTX_DEFERRED_COUNT 0x1E690`, `+0x121D8`) from it; with a null ctx they stop. They show which engine fields the native owners already mirror: primitive id, colour count/views, deferred count, pass handle |
| `sv-prim/startup_reader_deferred.rs:330` | reads `ctx` from `tls-0x28` | with a real ctx reads `[ctx+0x1E690]` etc. |
| `tools/title-startup/installers/ui/attach_ps5_ui_composite.py:5,138`; `.../attach_ps5_bink_ui_frame.py:3`; `.../abi/attach_ps5_arena.py:2469`; `.../abi/attach_ps5_regular_pixel_arm.py:11` | thunks "admit only a null TLS-0x28": `RAX = TLS block`, branch to stock when TLS-0x28 is live | would replay stock (console path) |
| `sched/startup_row180_ph_g5.rs:19`, `startup_row180_render_family.rs:11`, `startup_row181_terrain_ped.rs:11` | fences "in front of a console continuation (AGC import or `fs:[0]-0x28`)" | n/a: these are the fences the renderer design removes with the functions behind them |

Not covered by the static grep [I]: sites that test the context via a symbol table row (`sym!`) rather than a literal; the census of cut rows (`target/cutcensus.tsv`) lists the fence population (the brief's ~1,500).

## 6. Boundary

Files: **`boundary.tsv`** (1,423 rows: every context-touching function plus the wrapper-vtable method bodies), **`boundary_edges.tsv`** (5,116 call sites game side -> renderer, with the argument set-up instructions at each site), **`subsystems.tsv`** (every renderer function by subsystem with caller counts), **`game_reads.tsv`** (every context field read or written by a game-core or MIXED function, 1,600 rows), `fields.tsv`, `ctxscan.jsonl` (raw scan), `edges.tsv` (all direct call/jmp edges of the text), `scan.py`, `classify.py`, `fields.py`, `fieldnames.py`.

### 6.1 Classification rules (all **[I]**; per-function basis in `boundary.tsv`)
Order of rules, first match wins:
1. Wrapper-vtable method body (`0A3DC2C8`/`0A3DC5E8`, 96 slots each, `ctx-interface-slots.tsv`) -> RENDERER (177 bodies matched by this rule; others are classified earlier by name).
2. Context constructor/destructor/command-backing/interface-wrapper functions, and console command plumbing by name (rollover, submit, out-of-space, tail allocation, label/epoch/ticket, deferred-op flush, `FrameMarker...`) -> RENDERER (`lifecycle`, `command-plumbing`).
3. Role by name = scene/phase/schedule/camera/draw-list/frame driver (`*_RenderSceneContent`, `*_UpdateViewport`, `ActivateViewport*`, `RunRetailSchedulerFrameCallback*`, `ProcessSceneModelRenderBatches`, `ProcessRetailDecorationSceneLists`, `MainViewRenderPhase_ExecuteJob`, `RenderFrameWithTemporalReconstruction`, ...) -> GAME-CORE; if the body also writes context state, imports or the bookkeeping byte it is **MIXED**.
4. Calls AGC/VideoOut imports; or writes console command state (`0x12118..0x12200` excluding the bookkeeping byte, `0x12610..0x12700`, `0x1E690..0x1E6A0`); or writes renderer state fields (dirty masks, bind tables, cached state, targets, recipe row, vertex decl) -> RENDERER.
5. Sets only the resource-access bookkeeping byte -> RENDERER (pass code).
6. Reads or forwards the context only: RENDERER if it has an rmap row, or lies in a `grcore.*`, `render.*` or `unknown-renderer` range; otherwise GAME-CORE (low confidence).

Confidence: high = imports, console-command writes, wrapper slot, lifecycle/plumbing/game-role by name; medium = state writes only; low = read-only inference.

### 6.2 Counts (rule application over 1,423 functions)

| subsystem | RENDERER | MIXED | GAME-CORE |
|---|---|---|---|
| binds | 207 | 2 | 0 |
| command-plumbing | 306 | 6 | 0 |
| constants | 44 | 2 | 0 |
| copy-clear | 20 | 0 | 0 |
| draw-dispatch | 125 | 8 | 0 |
| lifecycle | 16 | 0 | 0 |
| phase-job | 354 | 27 | 18 |
| resource-access | 66 | 0 | 0 |
| resource-lifecycle | 14 | 2 | 0 |
| state-targets | 92 | 20 | 0 |
| technique-pass | 4 | 1 | 0 |
| unknown | 73 | 0 | 16 |
| total | 1321 | 68 | 34 |


By subsystem the RENDERER set splits as above; the `unknown` row (73 renderer + 16 game) are unnamed functions whose fields fit no subsystem signature, mostly TLS-load-only forwarders.

**GAME-CORE (34)** [I]. Named: `RunRetailFrameRendererJob 011E6B30`, `RunTerrainCallbackGatedByEnableByte 011F5060`, `SetUpRetailOrderedUiOutput 018E4430`, `SubmitRetailUiMovieCaptureToRenderer 018E4A50`, `FinishRetailRegularFrameAndRunCpuTail 01A1E520`, `RenderPhaseType22_RenderSceneContent 06452780`, `StageThreeUpdateCallbackWithAllocatorScopes 069A1170`, `StopRetailModeZeroWorkerBank 08BBC850`. The unnamed ones are read-only users; the ones with TLS-tracked base are the trustworthy readers (`sub_A776F0`, `sub_4066CC0`, `sub_4066E30`, `sub_6EEE890` read the attachment extent `+0x12574/+0x12578`; `gap 0816F555` reads the context id `+0x12110` 8 times; `StopRetailModeZeroWorkerBank` reads the teardown pointers `+0x490D8/+0x490E0`). Those with no TLS load (`sub_D22BA0`, `sub_D29CC0`, `sub_D2C6D0`, `sub_45643F0`, `sub_4564E50`, `sub_8C9F0F0`, ...) were included by the offset heuristic and may be reading other structures that share displacements: **treat as unconfirmed**.

| va | name | range label | field reads | TLS loads | basis |
|---|---|---|---|---|---|
| 009DDD10 | sub_9DDD10 | not-renderer | 9 | 0 | offset heuristic |
| 00A776F0 | sub_A776F0 | not-renderer | 3 | 1 | TLS-tracked |
| 00D22BA0 | sub_D22BA0 | not-renderer | 35 | 0 | offset heuristic |
| 00D29CC0 | sub_D29CC0 | not-renderer | 19 | 0 | offset heuristic |
| 00D2C6D0 | sub_D2C6D0 | not-renderer | 159 | 0 | offset heuristic |
| 011E6B30 | RunRetailFrameRendererJob | unknown-renderer | 0 | 1 | TLS-tracked |
| 011F5060 | RunTerrainCallbackGatedByEnableByte | unknown-renderer | 0 | 2 | TLS-tracked |
| 018E4430 | SetUpRetailOrderedUiOutput | render.ui | 2 | 4 | TLS-tracked |
| 018E4A50 | SubmitRetailUiMovieCaptureToRenderer | render.ui | 0 | 1 | TLS-tracked |
| 01A1E520 | FinishRetailRegularFrameAndRunCpuTail | render.ui | 0 | 1 | TLS-tracked |
| 02296A60 | sub_2296A60 | not-renderer | 0 | 1 | TLS-tracked |
| 02724A10 | sub_2724A10 | not-renderer | 3 | 0 | offset heuristic |
| 0308EE20 | sub_308EE20 | not-renderer | 5 | 0 | offset heuristic |
| 0359DA80 | sub_359DA80 | not-renderer | 3 | 0 | offset heuristic |
| 038E0C50 | sub_38E0C50 | not-renderer | 4 | 0 | offset heuristic |
| 04066CC0 | sub_4066CC0 | not-renderer | 4 | 7 | TLS-tracked |
| 04066E30 | sub_4066E30 | not-renderer | 4 | 7 | TLS-tracked |
| 040A7920 | sub_40A7920 | not-renderer | 0 | 2 | TLS-tracked |
| 045643F0 | sub_45643F0 | not-renderer | 42 | 0 | offset heuristic |
| 04564E50 | sub_4564E50 | not-renderer | 21 | 0 | offset heuristic |
| 048EABC7 | gap_after_sub_48EAB50 | not-renderer | 41 | 0 | offset heuristic |
| 04925B30 | gap_after_sub_4925B00 | not-renderer | 19 | 0 | offset heuristic |
| 04A57E70 | sub_4A57E70 | not-renderer | 14 | 0 | offset heuristic |
| 06452780 | RenderPhaseType22_RenderSceneContent | unknown-renderer | 3 | 4 | TLS-tracked |
| 065C1ED0 | sub_65C1ED0 | mixed | 8 | 0 | offset heuristic |
| 0667D8E0 | sub_667D8E0 | not-renderer | 6 | 0 | offset heuristic |
| 069A1170 | StageThreeUpdateCallbackWithAllocatorScopes | render.lighting | 134 | 1 | TLS-tracked |
| 06EEE890 | sub_6EEE890 | not-renderer | 4 | 8 | TLS-tracked |
| 08160F35 | gap_after_sub_8160E60 | mixed | 0 | 1 | TLS-tracked |
| 0816F555 | gap_after_sub_816D650 | mixed | 8 | 8 | TLS-tracked |
| 0820EBCF | gap_after_sub_820EA90 | mixed | 0 | 1 | TLS-tracked |
| 082124EA | gap_after_RowPassBindBlockBuilder_08210420 | mixed | 0 | 1 | TLS-tracked |
| 08BBC850 | StopRetailModeZeroWorkerBank | unknown-renderer | 9 | 3 | TLS-tracked |
| 08C9F0F0 | sub_8C9F0F0 | not-renderer | 17 | 0 | offset heuristic |


**MIXED (68): the functions the boundary crosses.** Top 24 by context writes (they contain inline renderer state writes, binds, flushes and imports next to game-side logic):

| va | name | ctx writes | ctx reads | imports | TLS loads | direct callers |
|---|---|---|---|---|---|---|
| 0369E590 | MainViewRenderPhase_ExecuteJob | 1745 | 1807 | 31 | 424 | 1 |
| 03837D00 | RenderFrameWithTemporalReconstruction | 1519 | 2110 | 7 | 507 | 3 |
| 035AAAC0 | SelectRetailImRectangleFallback | 316 | 529 | 0 | 131 | 1 |
| 06F684C0 | RunHairKeyBankTransferCallback | 210 | 370 | 0 | 100 | 0 |
| 08BBCF30 | RunRetailModeZeroWorkerChild | 180 | 178 | 6 | 4 | 0 |
| 02BB3BA0 | ProcessRetailDecorationSceneLists | 152 | 200 | 1 | 26 | 3 |
| 0354A0F0 | UpdateTerrainVirtualTextureState | 134 | 147 | 0 | 90 | 1 |
| 081571D0 | UpdateProjDecalTrails_Candidate | 133 | 117 | 0 | 93 | 1 |
| 0633B760 | RunRetailWeatheringFrameDriver_Candidate | 122 | 135 | 0 | 5 | 3 |
| 002FE400 | ProcessRetailMeshVisibilityIndirectByPhase | 79 | 140 | 2 | 28 | 3 |
| 024A0420 | BuildScheduledComputeItemBatches | 73 | 91 | 2 | 6 | 1 |
| 002E88C0 | ProcessDrawableModelVirtualOperation | 72 | 98 | 2 | 14 | 6 |
| 00309B60 | DrawSceneBatchBeforeModelGeometryRun | 61 | 86 | 0 | 15 | 2 |
| 05309A50 | RenderRetailStartupCallback | 61 | 78 | 0 | 27 | 0 |
| 00316860 | ProcessSceneModelRenderBatches | 39 | 56 | 0 | 8 | 1 |
| 032325E0 | RunRetailRendererFrameWithRtUpdate | 31 | 36 | 3 | 3 | 1 |
| 0113C130 | RenderRetailRegularCallback | 29 | 25 | 0 | 24 | 1 |
| 06F64750 | RunRetailSchedulerFrameCallbackFirst | 26 | 36 | 0 | 15 | 0 |
| 064FE840 | SelectWaterMicroGeomOrWaterPoolSlod3ByShaderEffectHash_064FE840 | 24 | 38 | 0 | 10 | 2 |
| 03745390 | RunTerrainWarmup | 23 | 2 | 0 | 21 | 1 |
| 0318C870 | RunInitialFrameSetup | 22 | 12 | 2 | 7 | 5 |
| 019678A0 | ActivateViewportCameraConstants | 18 | 24 | 0 | 1 | 80 |
| 0195B800 | ActivateViewportForRender_195B800 | 17 | 36 | 0 | 16 | 2 |
| 0633B210 | RunRetailWeatheringFramePass_Candidate | 17 | 6 | 1 | 1 | 1 |


The census (`docs/engine/inline-console-census`) puts 3,112 `0023F890` brackets, 106 rollover copies and the flush bodies largely in these functions and in the 1,321 renderer ones [I: the census was not re-joined against this set]: `MainViewRenderPhase_ExecuteJob` alone has 1,745 writes, 424 TLS loads, 354 bookkeeping brackets. Replacing them is replacing the *pass code*, which the design assigns to the renderer; what stays game-side from each is the decision logic (which passes, which inputs), which has to be kept by splitting the function at the engine-meaning calls.

### 6.3 Game-side call edges into the renderer

5,116 call sites, 592 caller functions, 462 renderer callees (`boundary_edges.tsv`: caller, call-site VA, callee, subsystem, rdi/rsi/rdx/rcx/r8/r9 set-up instructions within the previous 14 instructions of the site, callee argument meaning from `renderer-map.tsv` where a row exists). Caller side column: `GAME-CORE(outside-set)` 2,194 sites, `MIXED` 2,905, `GAME-CORE` 17. Argument meaning for the callees without an rmap row is not recovered here (the edge list says so on the row); the arguments at the site are what a native entry must accept.

**Important non-edges** [R/I]: (1) 261 renderer functions have no direct caller and are reached only through vtable relocations (render-phase classes, wrapper vtables, scheduler jobs); `subsystems.tsv` gives the relocation location. Game-core reaches them with indirect `call [reg+slot]`; those call sites are not in the edge list. (2) 177 renderer functions have neither direct callers nor vtable relocations (called through function pointers/callbacks, or tails). (3) Pass-through forwarders are invisible to the scan (section 1).

### 6.4 Renderer entry points by subsystem (callers = direct callers in the whole text; game side = callers outside the renderer set)

**binds**: 207 renderer functions, 55 with a game-side direct caller, 199 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 012DE4A0 | BindClassedDictionaryTextureBacking | 3 | 1 | 34 |
| 0092A310 | BindRetailTextureSampledSemanticFromAuxiliary | 29 | 7 | 31 |
| 085425C0 | sub_85425C0 | 4 | 2 | 9 |
| 01A22D20 | BindRetailScaleformTexturePlanes | 15 | 6 | 8 |
| 00931B10 | sub_931B10 | 5 | 5 | 6 |
| 0091CF40 | sub_91CF40 | 13 | 1 | 6 |
| 011FE0F0 | BeginRetailVisibilityPhaseTwo | 16 | 5 | 5 |
| 00929C60 | sub_929C60 | 18 | 3 | 5 |
| 038B01D0 | sub_38B01D0 | 8 | 3 | 5 |
| 012DE6D0 | sub_12DE6D0 | 4 | 2 | 5 |

**command-plumbing**: 306 renderer functions, 104 with a game-side direct caller, 967 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 0092E0D0 | sub_92E0D0 | 363 | 14 | 268 |
| 011F7180 | RolloverRendererCommandContext | 440 | 28 | 191 |
| 011F5120 | SwitchRetailLegacyCommandRange | 51 | 14 | 75 |
| 009308D0 | sub_9308D0 | 230 | 14 | 73 |
| 064ABB60 | sub_64ABB60 | 1 | 1 | 30 |
| 000012D0 | NullVirtual_ret | 14 | 14 | 29 |
| 003C10B0 | sub_3C10B0 | 11 | 11 | 25 |
| 002EB080 | sub_2EB080 | 22 | 11 | 23 |
| 0120ACB0 | sub_120ACB0 | 24 | 3 | 17 |
| 011DE310 | sub_11DE310 | 16 | 6 | 14 |

**constants**: 44 renderer functions, 11 with a game-side direct caller, 248 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 01202760 | FlushRenderPhaseFrameConstants | 137 | 7 | 78 |
| 01208090 | BindRetailRotatingFrameConstantRows_1208090 | 110 | 4 | 62 |
| 00090520 | PublishTransientShaderConstantRecord | 144 | 9 | 51 |
| 001537B0 | WriteComputeScalarArguments | 62 | 8 | 28 |
| 000FC310 | ReserveRetailTransientVertexStream | 56 | 7 | 11 |
| 00090C10 | UploadAndBindTransientBufferViewDcb | 36 | 5 | 9 |
| 062A6940 | BindDepthOfFieldConstants | 2 | 1 | 3 |
| 009210C0 | PackAndPublishUiStageConstantsAndRegisterDrawState | 10 | 2 | 2 |
| 00855100 | SetAcbShUserDataRangeShadowed | 4 | 1 | 2 |
| 01140C00 | BindRegularFrameRotatingConstants | 2 | 1 | 1 |

**copy-clear**: 20 renderer functions, 8 with a game-side direct caller, 40 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 0026A900 | RendererCopyRegion | 40 | 13 | 27 |
| 022EDB90 | ClearRetailBoundRenderTargets | 16 | 3 | 4 |
| 03745CE0 | RunTextureCompressionMipComputeJob | 3 | 3 | 3 |
| 062B6420 | RecordTemporalReconstructionInputCopy | 1 | 1 | 2 |
| 01987BE0 | GenerateMipsComputeArm | 2 | 1 | 1 |
| 062A0E40 | RecordBlurFiltersCopy | 2 | 1 | 1 |
| 062A0F50 | RecordBlurFiltersHdrCopy | 2 | 1 | 1 |
| 08540930 | GenerateMipsLibraryArm | 2 | 1 | 1 |

**draw-dispatch**: 125 renderer functions, 66 with a game-side direct caller, 351 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 00920B80 | RecordScheduledItemComputeDispatch | 120 | 10 | 69 |
| 0006E830 | RendererDrawAuto | 78 | 5 | 39 |
| 00312A10 | PrepareGeometryMeshletDispatch | 5 | 5 | 38 |
| 0009B250 | RunRetailPassDrawIndirectAndDispatch_9B250 | 4 | 4 | 21 |
| 00923CB0 | DcbDispatchIndirectWithStateFlush | 44 | 2 | 20 |
| 00301320 | RunRetailPassDrawIndirectAndDispatch_301320 | 3 | 3 | 19 |
| 000AF2A0 | EmitRetailComputeDispatchStateFlush_AF2A0 | 42 | 9 | 14 |
| 00313920 | DrawModelGeometryRanges | 3 | 3 | 14 |
| 0008DF30 | RendererDrawIndexed | 18 | 4 | 9 |
| 01A1FFA0 | DrawRetailUiPreparedPrimitiveBatches | 7 | 7 | 7 |

**lifecycle**: 16 renderer functions, 3 with a game-side direct caller, 3 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 03B2A590 | AllocateAndConstructRendererContext | 1 | 1 | 1 |
| 03B2A820 | ConfigureRendererContextAndCommandBacking | 2 | 1 | 1 |
| 08532030 | StopAndReleaseLegacyAgcOutputs | 1 | 1 | 1 |

**phase-job**: 354 renderer functions, 142 with a game-side direct caller, 370 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 002CDFE0 | sub_2CDFE0 | 49 | 40 | 63 |
| 02611960 | sub_2611960 | 21 | 3 | 11 |
| 062A1300 | RecordBlurFiltersPass | 4 | 2 | 11 |
| 06492830 | RecordPostFxLutBake | 3 | 1 | 11 |
| 06455FF0 | sub_6455FF0 | 11 | 8 | 9 |
| 012DE9B0 | sub_12DE9B0 | 2 | 1 | 9 |
| 062A0350 | RecordBloomMipPass | 1 | 1 | 7 |
| 002C7050 | sub_2C7050 | 27 | 5 | 6 |
| 0164BE20 | sub_164BE20 | 17 | 5 | 6 |
| 036DD280 | sub_36DD280 | 7 | 5 | 5 |

**resource-access**: 66 renderer functions, 4 with a game-side direct caller, 747 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 0023F890 | RecordResourceAccessBookkeeping | 361 | 28 | 739 |
| 00240C50 | ProjectRetailRegistryAccessIntoContext | 19 | 3 | 6 |
| 062FDC60 | TrackWeatheringTileResourceAccess | 2 | 1 | 1 |
| 064137D0 | PrepareRetailRtSceneResourceAccess | 3 | 1 | 1 |

**resource-lifecycle**: 14 renderer functions, 13 with a game-side direct caller, 1612 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 00C95770 | ReleaseRetailBufferRoot | 92 | 86 | 859 |
| 00C87990 | ReleaseTextureBackingReference | 96 | 93 | 373 |
| 0386BC10 | CreateKeyedTransientBuffer | 17 | 17 | 108 |
| 0330C590 | ReleaseCameraConstantResourceRecordBacking | 54 | 43 | 81 |
| 01BC7E10 | CreateColorTargetBacking | 25 | 24 | 71 |
| 01BCBCD0 | CreateRetailTextureBacking | 33 | 31 | 47 |
| 002F20C0 | DestroyRetailBufferWithOwnedVertexLayout | 23 | 18 | 28 |
| 002F0BE0 | DestroyRetailTypedGridRootDefault | 12 | 12 | 25 |
| 040D4180 | InitTransientTextureBackingNode | 8 | 8 | 15 |
| 01A1AFD0 | MaterializeRetailScaleformTextureBacking | 3 | 2 | 2 |

**state-targets**: 92 renderer functions, 31 with a game-side direct caller, 371 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 011EBD40 | SelectRenderPhaseColorTargets | 159 | 14 | 130 |
| 011EB9D0 | SelectRenderPhaseDepthTarget | 155 | 12 | 87 |
| 00136AE0 | ActivateCameraForRendererWorker | 73 | 17 | 33 |
| 01989580 | PrepareSelectedRenderTargets | 62 | 8 | 22 |
| 0196D630 | UpdateCameraConstantBinding | 28 | 10 | 19 |
| 011F6070 | BeginRenderPhaseJob | 33 | 9 | 9 |
| 011F61E0 | EndRenderPhaseJob | 55 | 9 | 9 |
| 011E6BB0 | BindRenderPhaseDefaultState | 39 | 5 | 8 |
| 011ED530 | sub_11ED530 | 23 | 3 | 6 |
| 053084E0 | BindRetailRegularCallbackTargets | 2 | 2 | 6 |

**technique-pass**: 4 renderer functions, 3 with a game-side direct caller, 155 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 0633D990 | BindWeatheringVariantRenderConfig | 1 | 1 | 64 |
| 0197A7F0 | BindRenderConfigurationToContext | 70 | 5 | 51 |
| 011DE090 | ResolveRetailTechniquePassAndRecipe | 76 | 6 | 40 |

**unknown**: 73 renderer functions, 22 with a game-side direct caller, 53 game-side call sites

| entry | name | callers (all) | game-side caller fns | game-side sites |
|---|---|---|---|---|
| 03636900 | sub_3636900 | 2 | 2 | 8 |
| 02BDBEB0 | sub_2BDBEB0 | 2 | 1 | 7 |
| 0021C160 | sub_21C160 | 2 | 1 | 6 |
| 034EC500 | sub_34EC500 | 3 | 3 | 4 |
| 04B74A10 | sub_4B74A10 | 2 | 2 | 4 |
| 02588A20 | sub_2588A20 | 3 | 3 | 3 |
| 0523A240 | sub_523A240 | 3 | 3 | 3 |
| 00265D70 | sub_265D70 | 3 | 2 | 2 |
| 04B73590 | sub_4B73590 | 1 | 1 | 2 |
| 0853D5F0 | WriteRetailRtComputeShaderRegisterBatch | 3 | 1 | 2 |


Notes:
- **resource-access**: `0023F890 RecordResourceAccessBookkeeping` is the single funnel for ~45 wrapper slots (`+0x178..+0x2D0`) and 3,112 inlined brackets; 28 game-side functions call it directly 739 times.
- **resource-lifecycle**: `ReleaseRetailBufferRoot`, `ReleaseTextureBackingReference`, `CreateRetailTextureBacking`, `CreateColorTargetBacking`, `CreateKeyedTransientBuffer`, `DestroyRetail*` are called from 86 to 93 game-side functions each. They touch context state only through the segment owner pointer (section 0, point 5) and the legacy descriptor pools; their creation half is already owned by the native texture family / keyed targets, so what is left of them is the retirement protocol (refcount on a legacy segment record that no longer exists).
- **command-plumbing** has 2,145 callers in total but only 104 game-side callee functions: these are `RolloverRendererCommandContext 011F7180` (191 game-side sites in 28 functions), `SwitchRetailLegacyCommandRange 011F5120` (75 sites), `011F5120`, `0092E0D0`, `009308D0` (flush/deferred helpers): console segment management that the native renderer replaces by *not existing*; each game-side call is a no-op in native terms and the call site must disappear with its function or be replaced by a native nothing.
- **state-targets** (92 + 19 MIXED): `SelectRenderPhaseColorTargets 011EBD40` (130 sites / 14 fns), `SelectRenderPhaseDepthTarget 011EB9D0` (87 / 12), `PrepareSelectedRenderTargets 01989580` (22 / 8), `Begin/EndRenderPhaseJob`, `ActivateCameraForRendererWorker 00136AE0`, `UpdateCameraConstantBinding 0196D630`, viewport/camera activation clones `ActivateViewportForRender_*`.
- **technique-pass**: `BindRenderConfigurationToContext 0197A7F0` (51 sites / 5 fns), `ResolveRetailTechniquePassAndRecipe 011DE090` (40 / 6), `BindWeatheringVariantRenderConfig 0633D990` (64 sites from one function).
- **constants**: `PublishTransientShaderConstantRecord 00090520` (51 / 9), `FlushRenderPhaseFrameConstants 01202760` (78 / 7), `BindRetailRotatingFrameConstantRows_1208090` (62 / 4), `WriteComputeScalarArguments 001537B0` (28 / 8).
- **draw-dispatch**: `RecordScheduledItemComputeDispatch 00920B80` (69 / 10), `RendererDrawAuto 0006E830` (39 / 5), `PrepareGeometryMeshletDispatch 00312A10` (38 / 5), `RunRetailPassDrawIndirectAndDispatch_9B250/2E2040/301320`, `DcbDispatchIndirectWithStateFlush 00923CB0`, `EmitRetail*StateFlush_*` (flush-and-draw bodies, mostly called from the pass code).
- **copy-clear**: `RendererCopyRegion 0026A900` (27 sites / 13 fns), `ClearRetailBoundRenderTargets`, `RecordDefaultClearDraw`, mip generators.
- **phase-job**: render-phase job bodies (`RenderPhaseType*_ExecuteJob`, `MainViewRenderPhase_ExecuteJob`, post-FX, SR, lighting, water, particle passes): mostly reached through vtables and the job queue, not by direct calls.

### 6.5 Game-core reads of renderer or context state (`game_reads.tsv`)
Top fields read by GAME-CORE and MIXED functions (accesses, functions): dirty mask 2 `+0x123B0` (897, 41), cached state words `+0x12210..` (650, 29), dirty mask 1 `+0x20` (620, 32), command backing/credit block `+0x12130..` (594, 24: wait loops inside inlined rollover), compare cache `+0x12258..` (530, 36), state shadow/unknown tables `+0x122B0..+0x123C0` (877), recipe row `+0x125D8` (385, 15), class-0 bind table (367 reads, 307 writes), viewport `+0x121E8` (272, 23), legacy descriptor array (255, 15), accounting pointer `+0x12118` (198, 27), derived extents `+0x12574` (106, 24), colour/depth views `+0x124D0..` (58, 12), context id `+0x12110` (76, 20). Almost all of these are *inline renderer state manipulation inside MIXED functions* (they write the same fields they read); the genuinely read-only game-core uses are: attachment extent (`+0x12574/+0x12578`, 4 functions), context id (`+0x12110`), viewport/colour-view reads in UI code, the teardown pointers. For each such reader either the engine-visible field stays valid in a small title-visible mirror, or the reader is itself renderer code and is replaced (design point 4): the extent readers are the first candidates for the mirror.

### 6.6 What the boundary implies for the native renderer [I]
- The entry set is small relative to the function set: 462 callees receive all 5,116 game-side call sites, 36 of them take more than 20 sites each (listed in `subsystems.tsv`). Resource retirement, resource-access declaration and command-segment plumbing account for 3,326 (65%) of them and are not "rendering" operations: they need a native lifetime and access-declaration protocol, not command encoding.
- The 68 MIXED functions are where the work is: they hold the draw/bind/state writes together with the decision logic and dominate the write counts (top 10 hold 87% of MIXED writes).
- Context state that title code reads must either be mirrored (extent, id, viewport, colour count) or its reader replaced; the engine-class ranges in `fields.tsv` list readers per range.

## 7. Open points
- `+0x121E0`: render-configuration record (top-grcore) versus ACB reserve word (families.md F1b) conflict; the ACB sub-object base is also given as `+0x121B0` and `+0x121C0` in different docs. Not resolvable statically from the pseudo-C seen.
- Context count at runtime (4 workers, 4 companions) is a static loop bound; confirm with one boot trace (`RendererContextFreeIdBitmap` value after device init).
- Pass-through forwarders (section 1) and indirect call sites into wrapper methods are not in the edge list; a dataflow pass on `rdi` at call sites to renderer entries would close it.
- `0A3DC2C8`/`0A3DC5E8` naming inversion is from slot bodies (inferred in `ctx-interface-slots.tsv`).
- The fence population (`cutcensus.tsv`) was not re-counted here.
