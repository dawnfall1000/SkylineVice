# top-grcore: engine-facing grcore API (context / state / shader / device)

Files: `top-grcore.tsv` (74 API rows), `top-grcore-ctxiface.tsv` (all 96+96 slots of the two context-interface vtables), `top-grcore-names.tsv`. Scratch decompiles `top-grcore-q1..q5.txt`. Static only; nothing run.

## Shape of the API (observed unless marked)

The engine has no clean "grcore call layer" with arguments per call. The passes talk to a **RendererContext struct** (TLS `fs:[0]-0x28`, 0x49100 B) in three ways:

1. **CPU setters that only write ctx fields and dirty bits** (no console call): target binders, technique/pass binders, semantic-keyed resource binds, state-stack push/pop, camera activation.
2. **Emitters** (draw/dispatch/copy/clear) that first call the two flush chokes (`00129BB0` FlushRetailPendingDrawState, tail-jumps `002EC680` shader-resource bind builder), then emit AGC packets.
3. **Virtual "context interface"** (96-slot vtables) used by scheduled-compute jobs and PSR ray tracing.

Our native side is therefore correctly layered: setters run as CPU code, emitters/chokes are owned natively (`sv-prim/startup_reader_draws.rs`, `skylinevice-arena-host/prim/startup_state_flush.rs`, `startup_reader_chokes.rs`).

### ctx field map (offsets seen in decompiles)
`+0x10` compute stage, `+0x20` dirty mask 1 (bit lane = id&3; `0x1000<<lane` = class-3 route), `+0x40` class-0 bound-pointer table (indexed id>>2), `+0x5540` class-3 table, `+0x6200` / `+0x7080` per-slot length cells (zeroed on every bind), `+0x73C0` raw-range records (64 B), `+0x1210C` flag, `+0x12110` state-stack depth, `+0x12124` work-recorded byte, `+0x1222D` primitive id, `+0x121B0` ACB, `+0x121D0` vertex decl, `+0x121D8` linked pass (native: PassHandle), `+0x121E0` render configuration record, `+0x123B0` dirty mask 2 (`0x400000` = colour targets), `+0x124D0` colour view array (8), `+0x1251C` colour count, `+0x12510` depth view, `+0x125D8` recipe row, `+0x12610` DCB.
Semantic ids (u16 from `LookupClassedFxdbSemanticId 0299ADE0`) are the universal bind key: pointer slot = `id>>2`, dirty lane = `id&3`.

## Public entry points by role (details in the TSV)

| role | entry | native today |
| --- | --- | --- |
| effect lookup | `RequireRetailRegisteredShaderEffect 03948FC0(name, loadFlag)` (197 callers) | owned: sv-effects registry |
| semantic id | `0299ADE0(hash, class)` | CPU / sv-effects |
| shader instance | `0854A590` (only caller `PlaceRetailDrawableBase 00AA7C90`) | owned: effects/startup_shader_instance.rs |
| state interners | colour `0135D4B0` (68 B), depth `02F34470` (24 B), raster `02F35760` (16 B), sampler `0394CFE0/0394D3F0` (36 B) | owned: sv-prim startup_state_registry.rs |
| render configuration | `InternRenderConfiguration 025263C0` -> record = pipeline key | CPU stock; record is the Vulkan pipeline key |
| set technique/pass | `BindRenderConfigurationToContext 0197A7F0(+C68,+C70,ctx,cfg,sel,var)`; immediate twin `ResolveRetailTechniquePassAndRecipe 011DE090(effect,ctx,tech,var)` | native arm: prim/startup_config_bind.rs (PassHandle at ctx+0x121D8) |
| bind colour / depth targets | `SelectRenderPhaseColorTargets 011EBD40`, `SelectRenderPhaseDepthTarget 011EB9D0`, flush `PrepareSelectedRenderTargets 01989580(ctx, mask 0xFF)` | 01989580 entry owned (reader_chokes SELECT); setters CPU |
| clear | `ClearRetailBoundRenderTargets 022EDB90` -> `RecordDefaultClearDraw 022EDE80`; fast-clear `MaterializeColorTargetClear 001945B0` | owned: sv-prim startup_toolkit_ops.rs |
| draw | `RendererDrawAuto 0006E830(ctx,vcount,first)`, `RendererDrawIndexed 0008DF30(ctx,icount,firstIdx,vtxOff)`, `DrawRetailDirectIndexAuto 0001F280`, `EmitRetailInstancedIndexedDraw 00300190`, rect pass `ApplyRetailRectanglePassAndDrawState 00074A50` | 0006E830/0008DF30 owned; 0001F280, 00300190, 00074A50, 0012B530 **not** owned |
| copy | `RendererCopyRegion 0026A900(ctx,dst,src)` (40 callers) | owned (entry thunk COPY) |
| dispatch | `RecordScheduledItemComputeDispatch 00920B80`, ctx-iface +0x168 | +0x168 owned (startup_ctx_interface.rs); 00920B80 direct callers (122) mostly not |
| transient data | `PublishTransientShaderConstantRecord 00090520`, `UploadAndBindTransientBufferViewDcb 00090C10`, `ReserveRetailTransientVertexStream 000FC310`; ctx-iface +0xB8/+0xE8..+0x128 | **no generic owner** |
| state flush | `00129BB0` + `002EC680` | owned: state_flush.rs NativeEmitScope |
| command span | `RolloverRendererCommandContext 011F7180` (451 callers), `SubmitRendererCommandSpan 000B44E0`, `ProcessDeferredRendererOperations 000227E0` | only "never interpret a console span" guard (abi/startup_command_span.rs); deferred ops not lowered |
| frame | `BeginRendererFrameRecording 019889D0`, `FinalizeRetailPrimaryOutputFrame 08521F70`, regular callback `0113C130` | sv-frame |

## The context-interface vtables (new map)
`0A3DC2C8` and `0A3DC5E8`: 96 slots each, 8 shared (`+0x0,+0x8,+0x28,+0x38,+0x50,+0x68,+0x98,+0x280`). Full table: `top-grcore-ctxiface.tsv`. Groups:
- `+0x10..+0x60` command-space and segment management (tail alloc, segment refcount, wait on worker semaphore, rollover).
- `+0x68..+0x98` compute stage and SH user-data scalar writes (1..4 dwords), storage-view bind.
- `+0xA0..+0x160` ~16 **semantic-keyed bind variants** (pointer, raw address range, structured/typed V#, transient upload + bind).
- `+0x168/+0x170` direct / indirect dispatch.
- `+0x178..+0x2D0` ~45 **resource-access declarations** (tracked read/write of backing, view range, target view with subresource selection). They end in `RecordResourceAccessBookkeeping 0023F890`, the hazard information that feeds `ProcessDeferredRendererOperations` (barriers/cache actions/clears/retile/copies).
- `+0x218..+0x278` target binding record and target-view descriptor encoders.
- `+0x220..+0x238, +0x2E0` frame-epoch label release/wait/write; `+0x2E8..+0x2F8` PSR build/compact/finalize (graphics and compute variants).
Native owner today: only `+0x68`, `+0x90`, `+0x168` (compute) in `startup_ctx_interface.rs`. Everything else in the table runs stock CPU code and then reaches console writes.

## Surprising / to check
- Existing vtable names look **inverted**: `0A3DC2C8 RetailGfxContextWrapperVtable` has Acb*/AcbDispatchIndirect/AcbCondExec routines (ACB queue), `0A3DC5E8 RetailComputeContextWrapperVtable` has Dcb* routines. Based on the imports of the slot bodies (inferred); aliases proposed in names tsv, not renamed.
- The access-declaration slots (`+0x178..`) are the engine's own barrier source; a native sync tracker should hook `0023F890` rather than the console cache actions.
- `011DE090` and `0197A7F0` contain identical pass-install code (two copies of one choke; native arm covers `0197A7F0`; `011DE090` has references in decal and pipeline modules but is not obviously owned as an entry).
- RendererDrawAuto is called `(ctx, 3, 0)` for rect/clear triangles; primitive id 0x13 expands quads through global `0E3CF370`.
- Cut census: `03948FC0` and `0299ADE0` have 73 and 97 callsite arms (design doc rule 6: loads of globals should go; these are call arms).

## Not owned yet (native-owner worklist from this pass)
1. Generic **transient data publish** (constant records, buffer views, vertex streams): `00090520`, `00090C10`, `000FC310`, ctx-iface `+0xB8,+0xE8..+0x128`.
2. **Indirect dispatch** `+0x170` (ACB `08550420`, DCB `08551F30`) and `00923CB0`.
3. **Draw family beyond the two owned**: `0001F280`, `00300190`, `00074A50`, `0012B530`, pass-runner draws `0009B250/002E2040/00301320`, `EmitRetail*StateFlush_*` (115B0, 14620, 6B7D0, 71980, 1279C0, 500F0, AF2A0, F22A0, 14D220, 1236D0).
4. **Resource-access declarations to native barriers** (`0023F890`, slots `+0x178..+0x2D0`).
5. **Deferred typed operations** (`000227E0`/`000236BC` opcode table) for clears, retile, copies.
6. Raw-address bind records (`+0xC8`) need an address->native buffer registry.

## Open questions
- Exact semantics of the dirty-bit masks at ctx+0x20 / +0x123B0 beyond the bits quoted (only a few seen).
- The deferred typed-opcode table (`000236BC`): opcodes not enumerated.
- Argument meaning of `DrawAuto a3` (first vertex vs flags) taken from native-owner doc, call sites show 0.
- Pass-level ordering per phase (RenderPhaseType* BuildDrawList/ExecuteJob, phase vtable slots 12 UpdateViewport, 14 BuildDrawList, 18 RenderSceneContent, 23 EvaluateCameraHook) was left to the render-module walkers; vtable list is in `target/rmap/phases/vtables.tsv`.
- Slot bodies of 0x2A0/0x2A8 differ hugely between ACB (4571/5235 lines) and DCB (418/16): the ACB versions inline a large deferred-work scheduler; not read.
