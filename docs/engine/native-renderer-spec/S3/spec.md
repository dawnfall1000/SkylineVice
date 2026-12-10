# S3 — native bind and constant entry points (subsystems `binds` + `constants`)

Read-only specification. Nothing under the repo was edited, built, tested or booted. Outputs: `D:/SkylineVice/target/wk-spec-S3/` (`spec.md`, `entries.tsv`; generators `gen_entries.py`, `gen_table.py`, `_common.py`).
Tags: **[R]** read from code (boundary map TSVs, `target/pseudoc`, `_decomp-text`, `D:/SkylineVice-wt/integ` branch `integ/r267`), **[I]** inferred. ELF VA; PE RVA = VA + 0x10000. Design premise: `docs/design/renderer-context.md` (title renderer bodies do not run; no console command state; the native renderer implements the entries; game-core reads of renderer state go through a minimal mirror or the reader is replaced).

## 0. Counts and what the map does and does not cover

| Item | Count | Source |
|---|---|---|
| binds renderer functions / MIXED | 207 / 2 (`035AAAC0`, `064FE840`) | boundary.tsv [R] |
| constants renderer functions / MIXED | 44 / 2 (`013518C0`, `02BDA8A0`) | boundary.tsv [R] |
| direct entries (game-side caller) | 55 binds + 11 constants = **66**; 447 game-side sites (199 + 248) | subsystems.tsv, boundary_edges.tsv [R] |
| distinct game-side caller functions | 66 (12 MIXED callers carry 325 of 447 sites) | edges [R] |
| vtable-only entries (no direct caller; reached through wrapper vtables `0A3DC2C8`/`0A3DC5E8`, render-phase tables, fn-pointer tables) | 92 | `vtable_reloc_locations` [R] |
| internal helpers (callers only inside replaced renderer code) | 98 | [R] |
| extra entries **not rows of the map** (ctx passed as an argument, so the TLS-based scan never classed them) | 4: `00933580`, `009252B0`, `00936560`, `01342DE0` | §1 F6 [R] |
| rows in `entries.tsv` | 259 | |

Callers by weight: `MainViewRenderPhase_ExecuteJob 0369E590` 150 sites (01202760 x58, 01208090 x52, 001537B0 x10, 00090520 x6, 0091CF40 x6, 011F3D80 x4), `RenderFrameWithTemporalReconstruction 03837D00` 85 (012DE4A0 x34, 00090520 x27, 01202760 x8, 012DE6D0 x4, 062A6940 x3, 012DDEE0 x3), `UpdateTerrainVirtualTextureState 0354A0F0` 22, `RunHairKeyBankTransferCallback 06F684C0` 21, then ~60 tiny GAME-side pass-bind stubs (`sub_2349720` 14, `sub_64910D0` 11, `sub_64914A0` 7, `sub_64595F0` 6, ...) [R].

## 1. Findings that shape the model

**F1. Every bind is the same four-step idiom** [R: 0092A310, 00929C60, 0092E220, 012DE4A0, 01A22D20, 011F3D80, 02080EC0 pseudo-C]. With `id` a u16 engine semantic id (`slot = id>>2`, `lane = id&3`; `id==0` = "absent", skipped) and `V` the bound object (`wrapper[+0x28]` = the view record, or null when the wrapper is null):

```
if (V != ctx.tbl[class][slot]) {            // change filter
    ctx.tbl[class][slot] = V;               // class 0: ctx+0x40 (1840 slots)   dirty 1<<lane          (bits 0..3)
                                            // class 1/2: ctx+0x39C0 (880 slots) dirty 16<<lane         (bits 4..7)   [R 02080EC0:541-544]
                                            // class 3: ctx+0x5540 (408 slots)   dirty 0x1000<<lane     (bits 12..15) [R 00090520, 011F3D80]
    ctx.dirty |= bit;                       // ctx+0x20 (u64)
    Replace*SlotRefAndRelease(ctx,slot,0);  // 0092E0D0 (texture), 009308D0 (constant): drop the legacy-pool segment refcount held in ctx+0xE780 / +0xDAC0
    ctx.len[slot] = 0;                      // pending-CPU-constants length cell: class 0/1 at ctx+0x6200+2*slot, class 3 at ctx+0x7080+2*slot
}
```
A null bind of a class-3 slot is `if (tbl[slot]) { tbl[slot]=0; dirty|=0x1000<<lane; Replace*Constant(ctx,slot,0); len[slot]=0 }` [R 011F3D80].

**F2. The idiom is executed twice**: once on the thread context `[fs:0]-0x28` and once on the mode-zero companion (compute/ACB twin) `[fs:0]-0x3F0` when it exists, via `ReleaseAndSetSlotRecordGroupAcbBound` [R: 0092A310, 00929C60, 0092E220, 0092E5C0, 0092CA40, 0092E340, 0093F120, 0093C190, 026044D0, 0091F1A0, 08210420, 01202760, 013518C0 contain `[fs:0]-1008`]. The companion exists only if `RendererPostDeviceFlag == 1` (map report §3) [R]. The native model therefore needs two **domains** (Graphics, Compute) per renderer-context identity, bound together by the same call. `013518C0` additionally sets dirty bit 40 (`0x10000000000`, "worker") on both contexts [R].

**F3. Semantic ids are title globals** (`word_C036AA4`, `word_BDCA9FA`, `word_C08BBA0`, ...), filled at init by `LookupClassedFxdbSemanticId 0299ADE0(hash, class)` (hash into the FXDB primary then fallback class tables `0E3A6AF8`/`0E3A6B38`; miss = 0) [R 0299ADE0, 0092B6C0]. `0299ADE0` is CPU data lookup, not a console operation: it stays stock. The u16 it returns is the **native bind key**. Dictionary-keyed binds (`012DE4A0`) do the lookup at bind time in the title's own hash table `qword_BF0E6E0` (bucket count `dword_BF0E6E8`, mode `dword_BF0E700==2`, entry = `{u32 hash; u16 id@+4; next@+8}`) [R].

**F4. The constants idiom** [R 00090520 tail, callers 002EBB00, 08C7B4F0, 013397C0]:
```
tok = Publish(ctx, slot_id, src, bytes);      // bytes multiple of 16; memcpy src -> DCB tail (rollover inline)
Replace*ConstantSlotRef(ctx, slot_id>>2, tok);// stores tok in ctx+0xDAC0[slot>>2] after releasing the previous one
ctx.len_b[slot_id>>2] = 0;                    // ctx+0x7080
```
`Publish` itself writes: `ctx.c3[slot] = &rec`, `rec = ctx+0x73C0+0x40*slot` with `rec+0x08 = bytes>>4` (vector count), `rec+0x0C = (u16)(rec.flags & 0xF000 | 0x10)`, `rec+0x18 = published address`, `ctx.dirty |= 0x1000<<lane`; with `bytes==0` it clears the slot (as the null bind) and returns 0. **The return value is only fed to `Replace*ConstantSlotRef`** (3/3 callers sampled) — native returns an opaque non-zero token (slice generation) or 0.

**F5. Return values that matter**: `000FC310 ReserveRetailTransientVertexStream` returns a **CPU write pointer** into the transient vertex page and the caller stores it (`RetailRectangleVertexWriteCursor[i] = ret`, then writes vertices through it) and gets the first-vertex index through `a4` [R 05309A50, 035AAAC0 callers]. Native must return a mapped upload-slice pointer (§4 CN-B).

**F6. Coverage gap in the map** [R]: functions that receive `ctx` as an argument and never load `[fs:0]-0x28` are classed `GAME-CORE(outside-set)`; `00933580 BindCpuStructuredBuffer`, `009252B0`, `00936560`, `01342DE0` appear in `boundary_edges.tsv` only as callers. They write the bind tables (`ctx+0x40+8*slot := ctx+0x1E840+32*slot`, V# in the inline record) and are bind entries for this spec. Callers (pseudo-C headers): 00933580 40 (`MainViewRenderPhase_ExecuteJob` 9, `BindTerrainVirtualTexturePageBlocks` 6, `sub_92BC00` 3, `sub_939C00` 3, `EmitRetailComputeDispatchStateFlush_14D220` 2, `sub_936D50` 2, `sub_134DE60` 2, `sub_1367FE0` 2, ...), 009252B0 17, 00936560 12 (`RunHairKeyBankTransferCallback` 4, `sub_92C0E0`, `sub_931B10`, `BindRetailCpuStructuredBuffer`, ...). **Consequence for the census check:** every function that passes ctx through (not only TLS loaders) must be re-checked; recommended `tools/census` rule: any function that stores to `arg + {0x20,0x40..0x6200,0x73C0,0xDAC0,0xE780}`.

**F7. Game-core reads of bind state: none verified** [R+I]. `game_reads.tsv` lists 303 GAME-CORE accesses to `+0x20`, `+0x40..`, `+0x39C0`, `+0x1E848..` rows, but 259 of the 1,606 rows are `strong-offset heuristic, base not proven`. Spot checks: `069A1170` accesses at `+0x20B90..` read `v633+134032` where `v633` is another object (not the TLS ctx) [R 069A1170.c:2240,2297]; `00A776F0` reads `ctx+0x12580` (derived extents) via `[fs:0]-0x28` [R], which belongs to the state/targets mirror (S1), not to binds. So **no title-visible mirror is required for the bind/constant tables** [I], subject to open question Q1.

**F8. Existing owners already carry the pieces of the model** [R]: `startup_reader_draws.rs` (`Table {A,B,C,D,F}`, `SlotKey{stage,table,slot,dword}`, `SlotView{Null,Native,Cpu}`, `classify_slot`, `owner_slot_view`, `pass_slots`), `startup_reader_chokes.rs` (`resolve_binding`, `resolve_slot_binding`, image tracker), `startup_ctx_inline_buffer.rs` (class-A inline raw/structured records), `bind_graphics_storage(ctx, semantic, token)` (a native bind that currently *writes title memory*), `startup_sf_publish::null_texture` (a per-thread persistent journal of every `01A22D20` bind, "last wins, kept across submits" — already a native bind table for the UI domain), `sf_hal_draw` constants kept per HAL and slot, `startup_native_pass_slots.rs`/`startup_sv_binder.rs` (slot → reflected descriptor join), `startup_bindblock.rs` (immutable per-generation bind block), `sv-frame::startup_regular_context_constants.rs` (regular-frame constant records).

## 2. The native bind model

### 2.1 State (per renderer-context identity, i.e. per thread/job context; owner: `sv-frame::renderer_context::RendererContextSlot`)

```rust
pub struct BindTables { gfx: Domain, compute: Option<Domain> /* companion, F2 */, frame_dirty_worker: bool /* dirty bit 40 */ }
pub struct Domain {
    c0:  SlotTable<1840>,   // ctx+0x40   sampled/storage records, pass tables A (16B V#) and B (32B T#)
    c12: SlotTable<880>,    // ctx+0x39C0 pass tables C and D
    c3:  SlotTable<408>,    // ctx+0x5540 pass table F (addresses/constants) + record cell 0x73C0 (rec, 64B)
    dirty: u64,             // same bit layout as ctx+0x20 (1<<lane, 16<<lane, 0x1000<<lane) — an optimisation, never semantics
}
pub struct SlotTable<const N: usize> { v: [Bound; N], pending_len: [u16; N] /* the 0x6200 / 0x7080 cells */ }
pub enum Bound {
    Null,
    Record(NonZeroUsize),                          // title view record pointer (identity): resolved lazily by reader_chokes::resolve_binding
    Inline { ptr: usize, bytes: u32, stride: u32, fmt: u8 },   // 00933580/009252B0/00936560 inline-record class; bytes snapshotted at resolve
    PendingCpu { ptr: usize, len: u16 },           // nonzero pending-len cell: CPU source copied at resolve (SlotView::Cpu)
    Transient { slice: UploadSlice, vec4: u32, gen: u64 },  // constants published by CN-A/CN-G (copied at publish)
    NativeToken(usize),                            // bind_graphics_storage / sf null-texture plane events
}
```
Keys are the engine's own semantic id; **no console word is ever stored**. `Record(p)` stores only pointer identity, exactly what `classify_record` consumes today (`texfamily` token, `rawview acquire`, `misc live_descriptor`, registered resolvers match by address) — the lifetime rules of those owners are unchanged.

### 2.2 Operations (the whole native surface of binds)

| op | meaning | called by |
|---|---|---|
| `bind(domains, class, id, Bound)` | F1 idiom: change filter → store → dirty bit → clear `pending_len` → (retire previous `Transient`) | BN-A/A2/B/D/E |
| `bind_null(domains, class, id)` | F1 null form; dirty only when previously non-null | BN-B, CN-A(bytes==0) |
| `bind_inline_cpu(domain, id, ptr, bytes, stride, fmt)` | `00933580`: replaces slot with an Inline record, clears `pending_len` | BN-C |
| `publish_transient(domains, id, bytes)` | CN-A: copy at call time into a frame upload slice; set `Transient`, record `vec4 = bytes>>4`, flags | CN-A/CN-G |
| `view(domain, SlotKey) -> SlotView` | replaces `classify_slot`: maps (table, slot) → class/slot, applies pending-len rule, then resolves `Bound` | draw/dispatch owners |
| `snapshot(domain) -> BindBlock` | immutable per-draw/dispatch copy (what `startup_bindblock` already takes) | draw/dispatch |

Domain selection: a bind entered on the graphics path writes `gfx` and, if `compute.is_some()`, `compute` (F2). A bind entered through the ACB wrapper vtable (`0A3DC2C8`; see the naming inversion in chunk04/chunk13: slot bodies of `0A3DC2C8` emit ACB packets) writes `compute` only [I from slot role; closing fact Q3].

### 2.3 Resolution (draw/dispatch time — replaces the title-memory readers)

1. `reader_draws::pass_slots(pass)` is unchanged except that it reads the native pass (`startup_native_pass_slots`) instead of `[pass+0x30+8*stage]` for native passes (already the case); the stock-pass walk disappears with stock passes.
2. For each `SlotKey` → `BindTables::view(domain, key)`:
   - table A/B → `c0[slot]`; C/D → `c12[slot]`; F → `c3[slot]` (what `CTX_SLOTS_AB / CTX_SLOTS_CD / CTX_SLOTS_F` select today).
   - `pending_len != 0` → `SlotView::Cpu{ptr,len}`; `ptr == 0` with len ≠ 0 stays an error ("pending constants without a source", kept verbatim).
   - `Record(p)` → `chokes::resolve_binding(image, p)`; `Inline` → `ctx_inline_buffer::bind` (snapshot of the bytes at *draw* time, identical to stock GPU read-at-execution as far as the engine keeps the array stable until frame end [I]); `Transient` → the slice (buffer, offset, range); `NativeToken` → `owner_slot_view` resolvers (unchanged, keyed by token).
   - `Null` → `SlotView::Null`; class-3 `Null` keeps the stock "binds the global default address" rule (`0008EB28`) → default storage buffer.
3. Result goes to `sv_binder` (slot → reflected descriptor / push-constant / vertex stream) exactly as today.

### 2.4 Vulkan realisation

- **Descriptors.** One descriptor set per draw/dispatch built from the immutable snapshot (existing `DescriptorWrite` list, `startup_bindblock`), written with `vkUpdateDescriptorSets` into a per-recording pool, or with `VK_KHR_push_descriptor` when the lowered layout allows it. Dirty bits only let the recorder skip a rewrite when `dirty == 0` and pass/pipeline are unchanged. Sampled images: `SAMPLED_IMAGE` + immutable/engine sampler (sampler slots come from `PackSamplerDescriptorForSlot` registry); structured/raw buffers: `STORAGE_BUFFER` with `range` from the bound slice; constants: `STORAGE_BUFFER` (existing UI contract: VS reads rows by device address, reflected as storage buffer `USER[2][0]+0`).
- **Constants.** Per-frame upload slices from the frame-owned persistently mapped ring (`reader_draws::upload` is the existing owner: `BufferSlice{buffer,offset,range,lease}` retired with the recording fence). Slice offset alignment = `max(minStorageBufferOffsetAlignment, 16)` (limits chapter; the title's rows are 16-byte multiples); a host-coherent type avoids flush; with a non-coherent type flush ranges aligned to `nonCoherentAtomSize` (memory chapter). Slice lifetime = recording; **no release path** (`Replace*ConstantSlotRef`, the segment refcount, `RendererLegacyStorageBaseInput` pool are dead).
- **Synchronisation.** Host writes into the ring are visible at queue submit (implicit host-write guarantee); no barrier per publish. A slice written by the CPU and read by compute/graphics in the same recording needs no barrier beyond the `HOST` → submit dependency. GPU-written constants (compute-produced rows) are not in scope of these entries.
- **Threading.** `BindTables` belongs to one renderer-context identity; the title calls the entries from the thread that owns that context (main job thread, 4 regular worker contexts, worker children) — single-threaded, **no locks** inside the table. Only the upload ring is shared (atomic bump allocator per frame lane). The ordered-UI context (Scaleform HAL) keeps its own `BindTables` (the `null_texture` journal becomes its `c0` table). What may run concurrently: other contexts' draws/uploads; never the same table's bind and resolve [I from per-thread context design].

## 3. What becomes the native binding table (reader-choke logic → table)

| Today (reads title memory or writes it) | Becomes |
|---|---|
| `reader_draws::classify_slot(image, ctx, key)` reads `ctx+0x40/0x39C0/0x5540` words and `ctx+0x6200/0x7080` cells | `BindTables::view(domain, key)` (§2.3); the function body keeps only the pending-len rule and the owner dispatch |
| `reader_draws::bind_graphics_storage(ctx, semantic, token)` writes the token into title memory and sets the dirty bit | `bind(gfx, c0, semantic, NativeToken(token))` — no `ctx` argument |
| `reader_chokes::resolve_slot_binding(image, ctx, slot, record)` (ctx used to recognise the inline record `ctx+0x1E840+32*slot`) | `Bound::Inline` carries the CPU pointer directly; `ctx_inline_buffer::bind` takes `(ptr, bytes, stride, fmt)` — no `ctx+0x1E840` address test |
| `reader_chokes::resolve_binding(image, record)` / `probe` | stays, as the identity resolver of `Bound::Record` (the resolver registry, early resolver, texfamily token liveness are unchanged) |
| `SLOT_RESOLVERS` / `register_slot_resolver` (`owner_slot_view`) | stays; consulted for `NativeToken` and for unknown records |
| `UNREAD_SLOTS` / `proven_unread_slots`, `close_unread` | unchanged (pass-level property) |
| `host_services::take_txd_sample(image, ctx, pass, key, word)` | takes `(pass, key, Bound)` instead of `ctx`/raw word |
| `startup_sf_publish::null_texture` (journal of `01A22D20` binds + `take`/`arm`/`discard`) | the UI domain's `c0` table plus `bind_log` (for the "bind window since previous submit" logging); `discard()` on live-context submit = table clear of the UI domain |
| `startup_state_flush`, `startup_config_bind`: read `ctx+0x121D8/0x125D8/0x1222D` | out of S3 (state); they only call `view()` |
| title pending-len semantics (`0008E4E4` / `0008EB66`) | `SlotTable.pending_len` |

## 4. Contracts

Each contract lists: engine semantics; native contract; mirror; dead title functions; GPU-free tests; open questions. Entries and their contract id are in `entries.tsv` (column `native_contract_id`).

### BN-A — semantic bind of one view record (`0092A310`, `00929C60`, `0092E220`, `0092E5C0`, `0092E340`, `0092CA40`, `0092F7E0`, `009327F0`, `010D8140`, `011F3950`, `011FE0F0`, `0252AE50`, `06458AE0`, `012DE5A0`)

- **Engine semantics.** `0092A310(id:u16, wrapper, a3, a4)` (31 game-side sites, 29 callers: `sub_2349720` x12, `sub_64910D0` x6, `sub_64595F0` x5, `sub_64914A0` x4, ...) binds `V = wrapper ? wrapper[+0x28] : 0` at class 0 slot `id>>2`, lane `id&3`, on both domains (F1, F2). `00929C60(id, record)` is the same with the record given directly (`V = a2`). `0092E220(wrapper)` and `0092F7E0` are the same bind with the id taken from a title global (`word_C036AA4`, `word_BF68FE0`) and V from the argument or from a default object; `0092E5C0`, `0092E340`, `0092CA40`, `009327F0` have the same shape (inline F1 idiom x2–4, companion write) with sources not read in detail [I]; V is from the argument or from a default object (`RetailDefaultBlackOpaque2dSlot` vs `...Uint2dSlot`, selected by `byte_BF5F4DC` / `byte_BF5F4DE & 1` in `0092F7E0`) [R]. `010D8140`, `011FE0F0`, `012DE5A0` add `RecordResourceAccessBookkeeping(ctx, 0, backing, 0xFFFFFFFFFFFF, 129/131)` and `ctx[+74020]=1` before the bind when the backing id (`backing+0x12`) is within `RendererResourceRegistryCapacity` [R 010D8140, 012DE4A0]. Observable afterwards by the game core: nothing it reads (F7); by the renderer: the table slot.
- **Native contract.** `bind(gfx|both, c0, id, if wrapper!=0 {Record(wrapper.read(+0x28))} else Null)`. The CPU read of `wrapper[+0x28]` is engine data and stays. If the access-bookkeeping branch is present call `resource_access::declare(backing, Sampled, whole)` (hand-off to the resource-access spec; mode values 129 = sampled-plane read, 131 = dictionary read are recorded here, meaning inferred [I]). Reuse: `reader_chokes::resolve_binding` unchanged.
- **Mirror.** None [I]. (`ctx+0x12424` byte, set before every bookkeeping call, belongs to the resource-access spec.)
- **Dead title functions.** `0092A310`, `00929C60`, `0092E0D0`/`ReplaceLegacyTextureSlotRefAndRelease`, `ReleaseAndSetSlotRecordGroupAcbBound`, the weak-cell hooks `sub_0(...)` (`ThirdFinishWeakCell`, `RetailFrameConstantsWeakCell`: null thunks; **[I]** they are profiling/instrumentation cells, check Q7).
- **Tests (GPU-free).** (1) `bind` with the same `V` twice sets the dirty bit once (change filter); (2) `id = 0` is a no-op; (3) null wrapper binds `Null` and dirties only if previously non-null; (4) both domains written when the companion exists, only gfx otherwise; (5) `lane = id & 3` → dirty bits `1<<lane`; (6) pending-len cell cleared by `bind`; (7) `view()` resolves `Record` through a fake `resolve_binding` and returns `Null` for unbound slots.

### BN-A2 — dictionary-keyed bind (`012DE4A0`, `012DE5A0`, `012DE6D0`, `012DDEE0`)

- **Engine semantics.** `012DE4A0(ctx, hash:u32, backing)` (34 sites, one caller `RenderFrameWithTemporalReconstruction 03837D00`; `012DDEE0` x5 and `012DE6D0` x1 call it too): if `dword_BF0E700 == 2` and `backing != 0`, look up `hash` in the title dictionary (`qword_BF0E6E0[hash % dword_BF0E6E8]` chain); on hit with `id = u16 [entry+4] != 0`: if `backing[+0x12]-1 < RendererResourceRegistryCapacity` → `ctx[+74020]=1; RecordResourceAccessBookkeeping(ctx,0,backing,0xFFFFFFFFFFFF,131)`; then bind `backing[+0x28]` at class 0 `id>>2` (F1) — **graphics domain only** (no `-1008` write in this function) [R]. Hashes seen at sites: `0x8457cde9`, `0xe2184fed`, `0xf1c91ae3` (`012DE5A0`) — the post-processing / temporal inputs [R arg setups].
- **Native contract.** `bind(gfx, c0, id, Record(backing+0x28))` after a dictionary lookup. Lookup source: first choice `sv-effects` FXDB semantic registry if it exposes `(hash → id)` for the same classed dictionary; otherwise read the title table `BF0E6E0` through the symbol table (engine data, CPU, stays valid because the dictionary is built by game core). One `HashMap<u32,u16>` cache filled on first miss, invalidated by `dword_BF0E700` change.
- **Mirror/dead/tests.** As BN-A. Tests add: unknown hash is a no-op returning the unchanged `backing`; `id==0` entry is a no-op; mode ≠ 2 is a no-op.
- **Open.** Q2 (does `sv-effects` expose hash→id?).

### BN-B — pass-binder composites (50 functions; see §5 for the per-entry facts)

These are the per-pass "bind my inputs" bodies: `00931B10` (630 lines), `009296F0`, `02080EC0` (751), `023FD850` (1179), `01888DB0`, `02077E80`, `0092C0E0`, `0093C190` (2499), `02349940`, `06491C80`, `00938B10` (995), `0616FA20`, `06414250 BindRetailRtScenePassInputs`, `026044D0`, `0323F010`, `07D12840`, `08210420 RowPassBindBlockBuilder`, ... Most are reached through tiny GAME-side stubs (`sub_92A280`, `sub_64910D0`, ...) selected by pass tables.

- **Engine semantics.** Each is a straight-line sequence of BN-A/BN-C/CN-A operations whose *sources* are title data (globals such as `g_retailSceneFirstWritableFloatBacking+8`, `TemporalReconstructionInputReference08`, `RetailPackedSceneColorPassEnabled`, `byte_BE869C0 & 0x20`, frame serial `% 3` rotating selections `[v5+8*(serial % 3)]+0x28` in `0092B6C0`) and whose *effects* are the F1/F4 writes. Inline copies of the F1 idiom are common (`00938B10`: 24 `ReplaceLegacyTextureSlotRefAndRelease` calls inline; `023FD850`: 16) so replacing only the leaf binds leaves ctx stores in the composites. Some also write inline V#s into the class-1/2 inline records (`02080EC0:642-648`: `ctx+0x39C0+8*s := ctx+0x2CE40+32*s`, V# `{ptr, size, count, 0x30005004}`), a CPU raw-buffer bind (BN-C class C).
- **Native contract.** Two levels:
  1. **Primitives** (preferred; AGENTS "replace at primitives"): BN-A/A2/C/CN-A are native; every composite whose body consists only of calls to them and title-CPU logic needs *no* native replacement **if its inline F1 idioms are patched**. Patching = one site table `(call-site, class, id-source, value-source)` per composite, generated from pseudo-C by the regex used for §5 (`+ 64) =`, `+ 14784) =`, `+ 21824) =`, `Replace*`). The inline idiom is 6–9 instructions with a fixed shape; each is replaced by a `call native_bind_<class>(id, V)` stub with identical register meaning. **Do not pattern-skip the surrounding title logic.**
  2. **Whole-function native** only for composites that are renderer-pure (no game decision inside): candidates `0093C190` (2,499 lines, only `LOBYTE` noise and 2 leaf calls), `00938B10` (995 lines, 24 inline binds, no leaf calls), `023FD850`, `02080EC0`. Closing static fact: per composite, whether any non-bind title call exists (Q4).
- **Mirror.** None [I].
- **Dead title functions.** The inline `Replace*` calls and the hardware-register tail emission they feed.
- **Tests.** Per composite, a *recipe test*: the site table (id source, class, value source) as data, asserted against golden `(class, id, V)` sequences for a synthetic title state; cross-check that the number of inline binds equals the §5 column (`inl c0/c12/c3`).

### BN-C — CPU structured/raw buffer bind (`00933580`, `009252B0`, `00936560`, `01342DE0`, `00926570`, `0091F1A0`)

- **Engine semantics.** `00933580(ctx, u16 semantic, ptr, bytes, stride)`: for `semantic != 0` calls `00936560(ctx, semantic, ptr, bytes, stride, 0)` — pure CPU: `ctx+0x40+8*slot := ctx+0x1E840+32*slot` and a 16-byte V# in the record's descriptor (`fmt==39`: raw `d3=0x30005004`; `stride!=0`: `d3=0x5204`, `d2=bytes/stride`; typed switch otherwise) — then `0092E0D0(ctx, slot, 0)` and `ctx+0x6200+2*slot := 0` [R startup_ctx_inline_buffer.rs doc; 00933580.c]. `009252B0` is the twin over `01342DE0`/`ctx+0x1E3E0` and `00930790`. `00926570` / `0091F1A0` select an engine source (`g_RenderPhaseType43ToolkitTargetView`, `TemporalReconstructionInputReference08`, terrain page rows `word_C36C2A8`, `word_C36C29A`, `word_C36C29C`) and call these [R]. 41+17+12 direct callers (billboards, weather particles `0014D220`, terrain, hair, SMH scratch `00933580(ctx, slot, [E676620], 176*[E676628], 176)`).
- **Native contract.** `bind_inline_cpu(domain(s), semantic, ptr, bytes, stride, fmt)`; at resolve time `ctx_inline_buffer`'s snapshot path uploads `[ptr, ptr+bytes)` into the frame ring and binds it as `STORAGE_BUFFER`, element format per `vk_formats` for typed (`fmt` ≠ 39, stride 0). `bytes==0` or `ptr==0` binds Null (to confirm: stock still writes a zero-count V# [I]). Typed V# validator `01364420` failure leaves the previous words — native: keep the previous `Bound` on an invalid `(fmt, stride)` combination and log once (original failure path).
- **Mirror.** None; the inline-record address (`ctx+0x1E840+32*slot`) is no longer observable. Readers of the record: only the bind/flush code (renderer) [I].
- **Dead.** `00933580`, `009252B0`, `00936560`, `01342DE0`, `0135FE50` (typed packer), `00930790`, `01364420`.
- **Tests.** The existing `startup_ctx_inline_buffer` unit cases keep their expectations (`W3_STRUCTURED`, `W3_RAW`, `W3_STRIDE_ZERO` words move to the *expected snapshot header* instead of a V# in memory): raw/structured/typed byte counts; `bytes/stride` element count truncation; semantic 0 no-op; second bind of the same slot supersedes the first.

### BN-D — Scaleform texture planes (`01A22D20`, vtable slot `0A3E5CC0`)

- **Engine semantics.** `01A22D20(wrapper a1, plane base index a2, a3)` (`a3` unread [I]) (8 sites / 6 callers: `BindRetailScaleformTextureFill 01A1F850` x2, `sub_8CF5B90` x2, `sub_8CF5410`, `sub_8CF5790`, `sub_8D05900`, `sub_8D09740`; also `01A204F2`/`01A21919` inside the prepared-batch draw): if `wrapper[+0x40]==3` calls `MaterializeRetailScaleformTextureBacking`; resolves the texture backing (`wrapper[+0x28]`, its `+0x10`), stamps the frame owner (`backing+0x28`), optionally `RecordResourceAccessBookkeeping(..., 129)`, then binds the plane records to class-0 slots read from the wrapper's slot list (`u16 [wrapper+2*(i)+0x98]`, up to 4 planes) with the sampler index `((low8+3*high8)%256)%6` from the fill's `+0x18` control word [R header comment + body]. The *plane bind* is the F1 idiom on the **graphics context only** (HAL copy of the thread ctx).
- **Native contract.** Already half-native: `sf_publish::null_texture` records every bind (plane events `plane_event(image, kind, wrapper, record, word, index)`) and `sf_hal_draw` resolves table-B slots from it at the submit. Spec: make that journal `Domain.c0` of the ordered-UI context (§3), keep `plane_event` as `bind(ui, c0, id, Record(record))`, keep the sampler index in the bind payload (`Bound::Record` + `sampler: u8` side cell) because the draw owner joins it with the immutable sampler set (six sampler slots). `MaterializeRetailScaleformTextureBacking` is a texture-lifecycle entry (other spec). `01A22D20` itself no longer runs.
- **Mirror.** `wrapper+0x28` (frame-owner stamp) is a title object field written by the title function today; it must be written by the native entry (it is read by Scaleform CPU code for texture-in-use tracking [I]) → **mirror: `backing+0x28 := current frame-owner id`** (Q5).
- **Dead.** `01A22D20`, the `sub_50D8B0`/`PedSamplerStockReplayCall` arms, `FrameEndDeferredMutationUnlock` pairing (inlined wait).
- **Tests.** Journal "last wins" per slot; sampler index formula `((low+3*high)%256)%6` over all 65 536 control words; a slot not republished since previous submit stays bound; `discard()` clears only the UI domain.

### BN-E — wrapper-vtable bind slots (34 entries; `0A3DC2C8` ACB table and `0A3DC5E8` DCB table, slots +0x98..+0x150)

- **Engine semantics.** Same operations as BN-A/BN-C/CN-A but called as `wrapper->slot(...)` with `a1 = wrapper` (`ctx = wrapper+8`) through the context-interface object (`GetOrCreateRetailContextInterfaceWrapper 03E95CD0`, built by `02D73FC0`, vptr `0A3DC2C8`/`0A3DC5E8`). Slot roles [R `ctx-interface-slots.tsv`; bodies inferred]: +0x98 `BindStorageView` (shared), +0xA0 bind class-3 pointer under semantic id (dirty `0x1000<<lane`), +0xA8 class-0/3 pointer variant, +0xB0 variant with wait/rollover, +0xC0 allocate transient tail + bind, +0xC8/+0xD0/+0x140 inline raw address range record (64 B at `ctx+0x73C0`), +0xD8 class-0 pointer (dirty `1<<lane`), +0xE0..+0x128 typed-buffer-view binds and upload+bind, +0xF8/+0x110 typed view variants, +0x100/+0x108 build structured/typed V# and bind, +0x130/+0x138 view variants, +0x148 class-0 pointer from record `[[rec+8]+0x28]`, +0x150 variant.
- **Native contract.** The wrapper becomes a native object: `RetailContextInterfaceWrapper { vptr: native vtable, ctx_identity }` whose slot methods are native entry points calling `BindTables::bind*` on the domain the table kind selects (DCB table → gfx, ACB table → compute; naming inversion open, Q3). Existing owner: `startup_ctx_interface.rs` (`Lane::Graphics`) + `startup_native_pass_slots` already own parts of this vtable (`0195D440`, `0195D300` are "NATIVE OWNED" per the slot table). **Per AGENTS' primitive rule one native function per *semantic* (class-0 pointer, class-3 pointer, inline raw range, typed view, structured view) and each vtable slot is a one-line adapter.**
- **Mirror.** None. The wrapper object `{vptr, ctx}` is title-visible (16 bytes allocated by `RetailAllocateFromCurrentThreadAll...`): its `vptr` must point to the native vtable image and `+8` carries the context identity [I; see S-state spec for the context object itself].
- **Tests.** One test per semantic adapter: slot offset → (class, dirty bit, domain) table, asserted against the slot-role column; wrapper slot index ↔ VA table from the RELA parse.

### BN-X — target binding records (`08541B50`, `08550A00`, `08550A80`, `08550B10`, `085524F0`, `08552850`, `085528D0`, `08552960`; slots +0x218/+0x240..+0x250)

Classed `binds` by the map, but their role is "build target binding records" (attachment sets), i.e. the state/targets subsystem. **Hand-off to S1 (state-targets)**; listed so the census total reconciles. No contract here.

### CN-A — transient shader constant record publish (`00090520`, `000B4DF0` DCB slot 23 +0xB8, `000E70B0` ACB slot 23, `003EDA30` ACB variant)

- **Engine semantics.** `00090520(ctx, slot_id:u16, src, bytes)` (146 callers; 51 game-side sites in 9 functions: `03837D00` x27, `ProcessRetailDecorationSceneLists 02BB3BA0` x6, `MainViewRenderPhase_ExecuteJob` x6, `SelectRetailImRectangleFallback 035AAAC0` x4, `UpdateTerrainVirtualTextureState` x3, `UpdateProjDecalTrails_Candidate` x2, ...; sizes seen: 16, 0xF0, 224, 240, 12 ...): F4. Copies `bytes` (≥16, multiple of 16) of `src` into the command tail (rollover inline: `CondExecPatchSetEnd/SetNop/DcbJump/JumpPatchSetTarget/DcbCondExec`, semaphore wait, segment refcount), publishes the context-local record (F4). `000B4DF0` = interface form `(wrapper, slot, src, bytes)`, `ctx = wrapper+8`, DCB span `ctx+0x12610`; `000E70B0` = ACB form (`AcbCondExec/AcbJump`, ACB span `ctx+0x121B0`), `003EDA30` = ACB direct form with the same signature. `07D12840`, `0197AF70` (`PublishTransientConstantBySemanticHash`), `009210C0`, `062A6940`, `06414250`, `0091CF40` call it.
- **Native contract.** `publish_transient(domain(s), id, bytes)`:
  1. `bytes == 0` → `bind_null(c3)` (F4 else-branch), return 0.
  2. Copy `[src, src+bytes)` **now** (the sources are stack temporaries: `rsp+0x14c0`, `rbp-0x130`, ...) into a frame ring slice (alignment above); set `c3[slot] = Transient{slice, vec4 = bytes>>4}`; keep the 64-byte record cell as native fields `{vec4, flags: u16 = old & 0xF000 | 0x10, addr: slice}` in the *record registry* (`c3` record array of 408 entries) because `UpdateCameraConstantBinding 0196D630` and the raw-range slot (BN-E `+0xC8`) share the same `ctx+0x73C0+0x40*slot` cells [R fields.tsv: 408 camera-constant/raw-range records]; set dirty `0x1000<<lane`; return token = `slice generation | 1`.
  3. The callers' following `Replace*ConstantSlotRef(ctx, slot>>2, token)` and `len_b[slot>>2] = 0` are patched (these are *game-side call sites* in MIXED functions: 3/3 sampled) to a single native `retain_slot_token(slot>>2, token)` which is a no-op beyond updating the registry.
  4. Domain: `000B4DF0` writes `gfx`; `000E70B0`/`003EDA30` write `compute`; `00090520` writes the context it was given (direct entry, **gfx**); the ordered-UI HAL passes its own context.
- **Existing owner.** `sf_hal_draw` keeps "the exact same bytes per HAL and slot" and uploads them — it becomes `publish_transient` on the UI domain; `sv-frame::startup_regular_context_constants` ("the renderer consumes the two records in separate binding tables": the `0xA0` record for `postfx`/`postfx_lut`/LUT bake compute) becomes two `publish_transient` calls with ids from the mounted FXDB `im` declarations.
- **Mirror.** None beyond the token (F4). The 64-byte record fields (`+0x08`, `+0x0C`, `+0x18`) are read by renderer code only [I; Q1].
- **Dead.** `00090520`, `000B4DF0`, `000E70B0`, `003EDA30`, `ReplaceLegacyConstantSlotRefAndRelease 009308D0`, `FrameEndDeferredMutationUnlock`/`IsRendererStampComplete`/`PedSamplerStockReplayCall` waits, `CommandSegmentSize` pool and `RetiredConsoleSubmissionAccounting` credit loop.
- **Tests.** (1) copy-at-publish: mutate source after publish, slice unchanged; (2) `bytes` 16..4096 round-trips, alignment of every slice ≥ limit; (3) `bytes==0` clears and dirties only if bound; (4) two publishes to the same slot in one frame: the last wins, both slices stay alive until frame end; (5) token ≠ 0 iff non-empty; (6) dirty bit = `0x1000<<(id&3)`; (7) ring wrap across frames never reuses a slice before its recording fence (fake timeline).
- **Open.** Q6 (maximum `bytes` the title ever publishes; ring page size).

### CN-G — transient typed buffer view publish/bind (`00090C10` `UploadAndBindTransientBufferViewDcb`, `0135EBB0`/`0135F430` slot +0x118, `0854FC40/0854FCD0/0854FF50/01374E80` ACB slots +0xE8/+0xF0/+0x120/+0x128, DCB twins `08551760/085517F0/08551A10/08551AA0`)

- **Engine semantics.** `00090C10(ctx, slot_id, src, bytes, stride, fmt, [a7])`: rollover + memcpy into the tail, build a buffer descriptor (`sub_135FE50`, format switch over engine codes `0x27` raw, 2,3,4,6..8,0xA..0x10,0x25,0x26,0x2A) and bind via `sub_92E0D0` at class 0 (A-table) [R header + comment]; `stride==0` derives the element size from `fmt`. 36 callers; game-side: `UpdateTerrainVirtualTextureState` x5, `ProcessRetailDecorationSceneLists`, `BuildRetailRegularContextConstantPayload 02BDA8A0`, `MainViewRenderPhase_ExecuteJob`, `03837D00`, plus `07D12840` x2, `062A6940`, `0643D350` (`16 B` stride x `dword_BE846A0` records).
- **Native contract.** Copy into a ring slice at call time; `bind(domain, c0, id, Transient{slice, vec4: n/a})` + a `view: {stride, format: vk_formats::from_engine(fmt)}` side field, resolved as a `STORAGE_TEXEL_BUFFER` view when `fmt` is a typed code (cached `VkBufferView` per `(slice buffer, format, offset, range)` from `rawview` — the existing typed-range mapping in `startup_prim_rawview::shape`) and `STORAGE_BUFFER` for raw (`fmt==0x27`). Formats the shape table cannot express: refuse with the entry's own error (stock continuation would hit the console descriptor packer).
- **Mirror/dead/tests.** None / `00090C10`, `0135FE50`, `sub_92E0D0` / format-code table test over the 12 engine codes, stride derivation, copy-at-call.

### CN-B — transient vertex stream (`000FC310 ReserveRetailTransientVertexStream`)

- **Engine semantics.** `000FC310(ctx, vertex_count, stride_bytes, out_first_vertex*)` (56 callers; game-side: `03837D00` x3, `035AAAC0` x2, `RenderRetailStartupCallback 05309A50` x2, `RenderRetailRegularCallback 0113C130`, `0354A0F0`, `MainViewRenderPhase_ExecuteJob`; typical `(3, 0x18)` and `(8, 0x18)`): reserves `count*stride` bytes in the context's transient vertex page (`ctx+0x125C0` page pointer, capacity `+75056`, cursor `+75116`, stride `+75112`), writes the first-vertex index, **returns the CPU write pointer**; rollover inline when the page is full; sets the bound-stream cache dirty byte `ctx+74675`, vertex-stream cache `+74416/+74696` [R inputs column + callers].
- **Native contract.** `reserve_vertices(ctx_id, count, stride) -> (ptr: *mut u8, first_vertex: u32)` from a mapped upload slice owned per recording (page = 128 KiB, matching the `RetailVertexBufferOwner` count/stride backing 0x20000 B at `ctx+0x12528` [R fields.tsv]); stride change starts a new `vertex_stream` record `{slice, stride, first}`; first-vertex index is relative to that stream (the draw owner passes it as `firstVertex`/binding offset). Existing owner: `RetailVertexBufferOwner` row in fields.tsv "native vertex-stream owner" + `startup_prim_misc` roots; `DrawRetailRectangleAndReleaseTransientVertices` is the consumer [R callees of `02F5F0C0`].
- **Mirror.** Return pointer (title writes through it) and `*out_first_vertex`; both become native values. No ctx field.
- **Dead.** `000FC310` (incl. the inlined rollover + semaphore wait), the quad index expansion helper only when primitive 0x13 is not served by native draw.
- **Tests.** Pointer stability until recording end; writing `count*stride` bytes through the pointer is visible to the draw's vertex binding; consecutive reserves are adjacent and aligned to `stride`; page rollover keeps earlier pointers valid; `count==0`.
- **Open.** Q8 (is the returned pointer ever read back by title code?).

### CN-C — SH user-data / compute scalar arguments (`001537B0 WriteComputeScalarArguments`, `00855100 SetAcbShUserDataRangeShadowed`, vtable slots +0x70..+0x90 and `0195D300/0195D440/0854F7D0/0854F8E0/008550A0/008550F0/00153760/085513A0/085514E0`, `063EF070 SetTlsContextShUserDataWord`)

- **Engine semantics.** `001537B0(ctx, u32* values, count, base_slot)` (62 callers; game-side: `MainViewRenderPhase_ExecuteJob` x10, `0354A0F0` x6, `06F684C0` x6, `024A0420` x2, `002E88C0`, `002FE400`): writes `count` dwords into the compute stage's user-data registers: `program P = [ctx+0x10]`, byte slot base `P+246`, stage table `P+264 -> {+6 u8, +7 u8 count, +8 u32 SH reg base}`, via `sceAgcCbSetShRegisterRangeDirect`; keeps a shadow (`ctx+0x1E248`, slot-valid ymm `ctx+0x1E728`, min word `+0x1E748`). `00855100` is the ACB form (wrapper+8). [R inputs column; slot-valid readers: 3 reads, all in MIXED functions].
- **Native contract.** Scalars are *inputs of the bound compute pipeline*: native `set_scalars(domain, base_slot, &[u32])` writes into the pass's **push-constant block** at the byte offsets that `sv_shader` reflection assigns to user dwords `(P.slot_base + base_slot + i)`; the mapping already exists as `ResourcePath` user dword → push offset (`startup_bindblock`: "byte-exact COMPUTE push interval [0,push_size)"; `PassUserData` in `sv_binder`). The shadow table is a per-domain `[u32; 16/…]` mirror (what `1E6A8` and `1E728` held) kept so a later pipeline switch re-pushes the same values, matching the stock "sticky user data across dispatches" semantic [I]. Pointer-valued user dwords (SRT pointers) are *not* scalars: they come from binds; the compute owner must refuse an unmapped dword the pass actually reads (original failure path).
- **Mirror.** None.
- **Dead.** `001537B0`, `00855100`, wrapper slots +0x70..+0x90, `CbSetShRegisterRangeDirect` import sites, slot-valid/min-word shadow.
- **Tests.** Offsets map: user dword → push offset for a synthetic pass; writes beyond `count` of the stage table are refused; shadow survives pass switch; dword pair/triple/quad variants equal N singles.

### CN-D — frame constants (`01202760 FlushRenderPhaseFrameConstants`, `01208090 BindRetailRotatingFrameConstantRows_1208090`, `012094F0 ..Small`, `01207AB0 UploadRetailRotatingFrameConstantRows`, `01140C00 BindRegularFrameRotatingConstants`, `01209740 SelectRetailFrameRotatingRootBindings`, and render-phase vtable hooks `RenderPhase_BindFrameConstantsBegin/End` `0249F930/0249ED70/0249F880/024A38F0/024A3950/06479800/064798B0`)

- **Engine semantics.**
  - `01202760(ctx)` (137 callers; 78 game-side sites: `MainViewRenderPhase_ExecuteJob` x58, `03837D00` x8, `06F684C0` x6, `0354A0F0` x3, `ActivateViewportForRender_195B800`, `02BB3BA0`): **dirty marker**: `ctx[+0x1E898]=0; ctx[+0x1E878]=0; ctx.dirty |= 0x1011` (lane-0 of class 0, 1/2 and 3) and dirty bit 40 on `[fs:0]-0x28` and `[fs:0]-0x3F0`; 944 lines are weak-cell noise plus the ymm broadcast of dirty phase masks into the title global `RetailFrameDirtyPhaseMasks` [R first 90 lines; remainder uses the same pattern]. Native: `frame_constants.mark_dirty(domains)` = set `dirty |= 0x1011` and `frame_dirty_worker = true`; the two cell zeroings are native `pending` fields (Q9: what reads `+0x1E878/+0x1E898`).
  - `01208090(ctx, phase, ...)` (110 callers; 62 sites: `MainViewRenderPhase_ExecuteJob` x52, `06F684C0` x5, `0354A0F0` x3, `195B800` x2): "rotating frame constant rows": `if (byte_BF04DB0[phase] & 1) return; root = qword_BF049B0[2*phase][dword_BF04DA8 (frame parity)]`; calls the phase's CPU producer `qword_9ED2AE0[phase]()` with `ctx+74124 = 0` around it (a flag byte), bit-tests `xmmword_BF04D98[phase]`, then for each of up to three post-default root slots (`RetailFirst/Second/ThirdPostDefaultRootSlot`) and semantic ids (`word_BF04D90`, `RetailSecondRootLaterBindSemanticId`, `RetailEarlyImSemanticSecond/ThirdId`, `word_C042D1C`) re-binds the root child selected by `SelectRotatingRootChildByLiveSerial` (`serial % 3` via `RetailApplicationFrameSerial` or `g_retailApplicationRootSerialPointer`) as class-0/3 slots and, when the row changed, **copies a 2,044-byte row (`memcpy(dst, src, 2044)`, row index into `g_ambientCameraConstantPool 0C032C40`, stride `0x7FC`)** into the tail and publishes it as a class-3 record; DCB `CondExec/Jump` patch variants inline [R lines 667–1114, 863, `01207AB0` comment].
  - `012094F0 Small` and `01207AB0 Upload` are the alternate/regular consumers of the same rows (`01140C00` calls `01209740` x3, `012094F0` x3, `01207AB0` x2); `01209740` selects roots 4, 9, 10 in order by serial parity and "clears matched phases" (title global bytes) [R comment].
- **Native contract.** A **frame-constant row registry** owned by `sv-frame`: `Rows { by_root: [RootRows; N] }`, each `(root, serial%3) → UploadSlice` filled **once per frame** from `g_ambientCameraConstantPool[idx]` (engine data: the CPU producers already fill the pool; native only copies 0x7FC bytes at the same moment the title would have memcpy'd them). `01208090` native = (1) the CPU part of the title function (phase guards, producer call, root selection) is *title code* and must keep running → this function is **MIXED in effect**: replace only the console sites (the inline F1 binds and the memcpy+publish), i.e. the entry is **site-patched**, not skipped [I; decision rule: its CPU logic is 50+ lines of game decisions]. (2) For each re-bind: `bind(domain(s), c0|c3, id, Record(child+0x28))`; (3) for each row copy: `publish_transient(...)` with the 0x7FC row; slice reused for the 3 lane rotation (`serial % 3`) as three persistent slices per root with `frame % 3` selection so a row unchanged between frames is *not* re-uploaded (the title's change test is the `*(v14+8*v18+64) != V` filter — same change filter in `bind`).
- **Mirror.** `ctx+74124` byte (cleared across the producer call): native `frame_producer_active: bool` per context if any title reader exists (Q10); title globals `RetailFrameDirtyPhaseMasks`, `byte_BF04DB0`, `xmmword_BF04D98` are title data written/read by title code (not mirrors).
- **Dead.** `012094F0`'s `08526AE0`/`08527130` calls, `EmitDcbCondExecJumpPatch[Variant]` (bodies), `RolloverRendererCommandContext` at these sites, `01209740`'s inline `Replace*`.
- **Tests.** Row copy size 0x7FC; `serial % 3` selection rotates through three slices; unchanged row → no new slice; phase guard `byte_BF04DB0[phase]&1` → no-op; roots 4,9,10 ordering by parity; `01202760` dirty bits exactly `0x1011` + worker flag on both domains.
- **Open.** Q9, Q10, Q11 (producer table `9ED2AE0[phase]`: which phases exist on the menu/loading path).

### CN-E — UI/post constant publishers (`009210C0 PackAndPublishUiStageConstantsAndRegisterDrawState`, `062A6940 BindDepthOfFieldConstants`, `0197AF70 BuildMenuPostfxConstantsAndBindings`, `02BDA8A0 BuildRetailRegularContextConstantPayloads` (MIXED), `062BABE0 BindTurbulentDisplaceConstants`)

- **Engine semantics.** CPU packers that finish with CN-A/CN-G calls: `009210C0` (callers `sub_8D05900`, `sub_8D09740`: Scaleform stage A/B constants then register the draw state, ending in a register-range frontier — the `WaterScalarRangeWriter`-style call is a CN-C), `062A6940` (3 sites in `03837D00`: `PublishTransientShaderConstantRecord` + `UploadAndBindTransientBufferViewDcb`), `0197AF70` (menu postfx: two transient constant calls via `PublishTransientConstantBySemanticHash` and `BindRenderConfigurationToContext`), `02BDA8A0` (normal/alternate context-constant payload publish through `00090520` with branches `02BDAC30`/`02BDAC79`) [R comments].
- **Native contract.** Each is a MIXED/composite: their CPU packing stays (title code), only the leaf `00090520`/`00090C10`/`BindRenderConfigurationToContext` calls are native; the composites need *no entry replacement* except where they have inline F1 stores (`0197AF70`: 2 `Replace*Constant` inline → patch). Existing owners: `sf_hal_draw` (UI), `sv-frame::regular_context_constants` (regular frame).
- **Tests.** Golden `(id, bytes)` publish sequence per composite against recorded CPU payload sizes (`0x68`, `0xF0`, `0xA0`, 224, 240).

### CN-F — frame-job selected state (`013518C0 PublishFrameJobSelectedState`, MIXED, 10 callers: `RenderBillboardBatchesFrameJob` x2, `RunVisibilityComputePhaseA_Job`, `draw_row181_sphere_record0`, `TranslateBillboardDrawRecord`, `sub_18E93A0`, `sub_28AC9A0`, `sub_3073BE0`, `sub_63509E0`)

- **Engine semantics.** [R] Writes `ctx.dirty |= 1<<40` on `[fs:0]-0x28` and `[fs:0]-0x3F0` (two stores, guarded by the weak-cell hooks); everything else in its 273 lines is title CPU state: a byte `[fs:0]-0x3F8 (1016)` test, `RetailFrameDirtyPhaseMasks[...] |= 2` for three lanes, and a `vmovaps` splat of `dword_9C7B9AC` — **title global data**.
- **Native contract.** MIXED = game core owns the function: it runs; its two ctx stores are patched to `frame_dirty_worker = true` on the native tables (§2.1). No entry replacement.
- **Mirror.** None. **Dead.** The two stores. **Tests.** Both domains flagged; companion absent → only gfx.

## 5. Per-entry facts (72 rows: the 66 direct entries, the MIXED entries and the ctx-by-argument extras that have pseudo-C; regex-level facts from pseudo-C, all [R])

Columns: `inl c0/c12/c3 binds` = inline stores `ctx+0x40/0x39C0/0x5540 table = value` in the body; `Replace* t/c` = inline calls of the texture/constant release; `leaf binds` = calls of BN-A/A2 leaves; `publishes` = CN-A/CN-G calls; `companion` = touches `[fs:0]-0x3F0`; `AGC imports` = `plt_sceAgc*` call sites. Roles of the unnamed composites are **[I]** (unrecovered); recorded callers/ids are in `entries.tsv`.

| VA | name | contract | sites | lines | inl c0/c12/c3 binds | Replace* t/c | leaf binds | publishes | companion(-0x3F0) | access bk | AGC imports | confidence |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 00929C60 | sub_929C60 | BN-A | 5 | 99 | 2/0/0 | 1/0 | 0 | 0 | yes | 0 | 0 | high |
| 0092A310 | BindRetailTextureSampledSemanticFromAuxi | BN-A | 31 | 119 | 2/0/0 | 1/0 | 0 | 0 | yes | 0 | 0 | high |
| 0092CA40 | sub_92CA40 | BN-A | 1 | 143 | 4/0/0 | 2/0 | 0 | 0 | yes | 0 | 0 | medium |
| 0092E220 | sub_92E220 | BN-A | 2 | 71 | 2/0/0 | 1/0 | 0 | 0 | yes | 0 | 0 | high |
| 0092E340 | sub_92E340 | BN-A | 1 | 136 | 4/0/0 | 2/0 | 0 | 0 | yes | 0 | 0 | medium |
| 0092E5C0 | sub_92E5C0 | BN-A | 2 | 119 | 4/0/0 | 2/0 | 0 | 0 | yes | 0 | 0 | medium |
| 0092F7E0 | sub_92F7E0 | BN-A | 1 | 114 | 3/0/0 | 3/0 | 0 | 0 |  | 0 | 0 | high |
| 009327F0 | sub_9327F0 | BN-A | 1 | 105 | 4/0/0 | 4/0 | 0 | 0 |  | 0 | 0 | medium |
| 010D8140 | sub_10D8140 | BN-A | 1 | 42 | 1/0/0 | 1/0 | 0 | 0 |  | 1 | 0 | high |
| 011F3950 | sub_11F3950 | BN-A | 2 | 70 | 1/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 011FE0F0 | BeginRetailVisibilityPhaseTwo | BN-A | 5 | 72 | 1/0/0 | 1/0 | 0 | 0 |  | 1 | 0 | medium |
| 012DE5A0 | sub_12DE5A0 | BN-A | 1 | 71 | 1/0/0 | 1/0 | 0 | 0 |  | 1 | 0 | medium |
| 0252AE50 | update_optional_im_predecessor_context_b | BN-A | 1 | 45 | 1/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 06458AE0 | sub_6458AE0 | BN-A | 3 | 55 | 1/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 012DDEE0 | sub_12DDEE0 | BN-A2 | 3 | 274 | 1/0/0 | 1/0 | 5 | 0 |  | 1 | 0 | medium |
| 012DE4A0 | BindClassedDictionaryTextureBacking | BN-A2 | 34 | 98 | 1/0/0 | 1/0 | 0 | 0 |  | 1 | 0 | high |
| 012DE6D0 | sub_12DE6D0 | BN-A2 | 5 | 89 | 1/0/0 | 1/0 | 1 | 0 |  | 0 | 0 | medium |
| 003ECF30 | sub_3ECF30 | BN-B | 1 | 262 | 0/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | medium |
| 0091CCA0 | sub_91CCA0 | BN-B | 4 | 122 | 1/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 0091CF40 | sub_91CF40 | BN-B | 6 | 316 | 10/0/0 | 11/1 | 0 | 2 |  | 1 | 0 | medium |
| 009289C0 | sub_9289C0 | BN-B | 2 | 181 | 7/0/1 | 7/1 | 0 | 0 |  | 0 | 0 | medium |
| 009296F0 | sub_9296F0 | BN-B | 2 | 238 | 1/0/0 | 1/0 | 10 | 0 |  | 0 | 0 | medium |
| 0092B890 | sub_92B890 | BN-B | 2 | 182 | 0/0/1 | 0/1 | 3 | 0 |  | 0 | 0 | medium |
| 0092C0E0 | sub_92C0E0 | BN-B | 2 | 301 | 5/1/1 | 5/1 | 1 | 0 |  | 0 | 0 | medium |
| 00931B10 | sub_931B10 | BN-B | 6 | 630 | 6/2/2 | 6/2 | 3 | 0 |  | 0 | 0 | medium |
| 009339C0 | sub_9339C0 | BN-B | 2 | 381 | 7/0/1 | 7/1 | 0 | 0 |  | 0 | 0 | medium |
| 00938B10 | sub_938B10 | BN-B | 1 | 995 | 24/0/0 | 24/0 | 0 | 0 |  | 0 | 0 | medium |
| 0093C190 | sub_93C190 | BN-B | 2 | 2499 | 4/0/0 | 2/0 | 2 | 0 | yes | 0 | 0 | medium |
| 0093F120 | sub_93F120 | BN-B | 1 | 410 | 2/2/0 | 2/0 | 0 | 0 | yes | 0 | 0 | medium |
| 011F3D80 | sub_11F3D80 | BN-B | 4 | 80 | 1/0/2 | 1/2 | 0 | 0 |  | 0 | 0 | high |
| 0164B6B0 | sub_164B6B0 | BN-B | 2 | 96 | 1/0/1 | 1/1 | 0 | 0 |  | 0 | 0 | medium |
| 01888DB0 | sub_1888DB0 | BN-B | 3 | 233 | 2/0/1 | 2/1 | 4 | 0 |  | 0 | 0 | medium |
| 01CD5860 | sub_1CD5860 | BN-B | 1 | 123 | 1/1/0 | 0/0 | 0 | 0 |  | 0 | 0 | medium |
| 02077E80 | sub_2077E80 | BN-B | 3 | 430 | 4/3/0 | 3/0 | 13 | 0 |  | 0 | 0 | medium |
| 02080EC0 | sub_2080EC0 | BN-B | 4 | 751 | 8/5/1 | 6/1 | 3 | 0 |  | 1 | 0 | medium |
| 02349940 | sub_2349940 | BN-B | 2 | 629 | 4/1/0 | 3/0 | 9 | 0 |  | 0 | 0 | medium |
| 023FD850 | sub_23FD850 | BN-B | 4 | 1179 | 17/2/0 | 16/0 | 21 | 0 |  | 0 | 0 | medium |
| 026044D0 | sub_26044D0 | BN-B | 1 | 438 | 4/0/4 | 2/2 | 0 | 0 | yes | 2 | 0 | medium |
| 02F5F0C0 | CompositeRetailSelectedColorIntoOutput | BN-B | 2 | 486 | 1/0/0 | 1/0 | 0 | 0 |  | 2 | 0 | medium |
| 0323F010 | sub_323F010 | BN-B | 2 | 975 | 2/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | medium |
| 038B01D0 | sub_38B01D0 | BN-B | 5 | 279 | 0/0/0 | 0/0 | 0 | 0 | yes | 0 | 0 | medium |
| 0616FA20 | sub_616FA20 | BN-B | 1 | 754 | 12/0/1 | 12/1 | 0 | 0 |  | 0 | 0 | medium |
| 06414250 | BindRetailRtScenePassInputs | BN-B | 1 | 273 | 6/8/0 | 6/1 | 0 | 1 |  | 0 | 0 | medium |
| 06491940 | sub_6491940 | BN-B | 2 | 147 | 2/1/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 06491C80 | sub_6491C80 | BN-B | 2 | 370 | 1/1/0 | 0/0 | 8 | 0 |  | 0 | 0 | medium |
| 06556C10 | sub_6556C10 | BN-B | 1 | 348 | 1/0/0 | 0/0 | 0 | 0 | yes | 0 | 0 | medium |
| 07D12840 | sub_7D12840 | BN-B | 3 | 638 | 0/0/1 | 2/1 | 0 | 2 |  | 0 | 0 | medium |
| 08210420 | RowPassBindBlockBuilder_08210420 | BN-B | 1 | 1395 | 1/1/1 | 0/0 | 0 | 0 | yes | 0 | 0 | medium |
| 085425C0 | sub_85425C0 | BN-B | 9 | 107 | 0/2/1 | 0/1 | 0 | 0 |  | 2 | 0 | medium |
| 0197AF70 | BuildMenuPostfxConstantsAndBindings | BN-B/CN-E | 1 | 256 | 0/0/0 | 0/2 | 0 | 2 |  | 0 | 0 | medium |
| 0091F1A0 | sub_91F1A0 | BN-C | 1 | 222 | 0/0/1 | 0/1 | 0 | 0 | yes | 0 | 0 | medium |
| 009252B0 | sub_9252B0 (twin of 933580 over 01342DE0 | BN-C | ? | 34 | 0/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | high |
| 00926570 | sub_926570 | BN-C | 4 | 111 | 2/0/0 | 2/0 | 0 | 0 |  | 0 | 0 | high |
| 00933580 | BindRetailCpuStructuredBuffer_933580(sub | BN-C | ? | 63 | 0/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | high |
| 00936560 | sub_936560 (EncodeContextInlineRawBuffer | BN-C | ? | 415 | 1/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | high |
| 01342DE0 | sub_1342DE0 (twin inline record writer) | BN-C | ? | 92 | 1/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | medium |
| 00090520 | PublishTransientShaderConstantRecord | CN-A | 51 | 381 | 1/0/2 | 0/1 | 0 | 0 |  | 0 | 6 | high |
| 000FC310 | ReserveRetailTransientVertexStream | CN-B | 11 | 456 | 2/0/0 | 0/0 | 0 | 0 |  | 0 | 6 | high |
| 001537B0 | WriteComputeScalarArguments | CN-C | 28 | 183 | 2/0/0 | 0/0 | 0 | 0 |  | 0 | 1 | high |
| 00855100 | SetAcbShUserDataRangeShadowed | CN-C | 2 | 148 | 2/0/0 | 0/0 | 0 | 0 |  | 0 | 1 | high |
| 01140C00 | BindRegularFrameRotatingConstants | CN-D | 1 | 125 | 1/0/0 | 1/0 | 0 | 0 |  | 0 | 0 | medium |
| 01202760 | FlushRenderPhaseFrameConstants | CN-D | 78 | 944 | 0/0/0 | 0/0 | 0 | 0 | yes | 0 | 0 | high |
| 01207AB0 | UploadRetailRotatingFrameConstantRows | CN-D | 1 | 422 | 1/0/0 | 1/0 | 0 | 0 |  | 1 | 0 | medium |
| 01208090 | BindRetailRotatingFrameConstantRows_1208 | CN-D | 62 | 1222 | 7/0/2 | 3/0 | 0 | 0 |  | 0 | 0 | high |
| 01209740 | SelectRetailFrameRotatingRootBindings | CN-D | 1 | 419 | 3/0/0 | 3/0 | 0 | 0 |  | 0 | 0 | medium |
| 009210C0 | PackAndPublishUiStageConstantsAndRegiste | CN-E | 2 | 155 | 0/0/0 | 0/2 | 0 | 2 |  | 0 | 0 | medium |
| 062A6940 | BindDepthOfFieldConstants | CN-E | 3 | 251 | 0/0/0 | 1/1 | 0 | 2 |  | 0 | 0 | medium |
| 00090C10 | UploadAndBindTransientBufferViewDcb | CN-G | 9 | 610 | 3/0/0 | 1/0 | 0 | 0 |  | 0 | 6 | high |
| 059AB4B0 | sub_59AB4B0 | NOT-BIND | 1 | 1698 | 3/0/0 | 0/0 | 0 | 0 |  | 0 | 0 | medium |
| 035AAAC0 | SelectRetailImRectangleFallback | BN-MIXED | 0 | 5070 | 11/0/0 | 9/4 | 0 | 4 |  | 8 | 0 | low |
| 064FE840 | SelectWaterMicroGeomOrWaterPoolSlod3BySh | BN-MIXED | 0 | - | no pseudo-C | | | | | | | low |
| 013518C0 | PublishFrameJobSelectedState | CN-F | 0 | 273 | 0/0/0 | 0/0 | 0 | 0 | yes | 0 | 0 | high |


Reading the table: the **bind recipe size** of a composite = its three inline-bind columns. Totals over the 71 entries with pseudo-C: inline class-0 stores 209, class-1/2 stores 30, class-3 stores 24, inline `Replace*` texture/constant calls 169/29, publish calls 15 — this is the size of the site-patch work for BN-B/CN-D/CN-E (the F1 idiom is the only inline ctx write shape found in the sampled bodies [I]). Entries with `companion = yes` and `inl > 0` are the ones that bind on both domains.

## 6. Title functions that become dead (by contract)

- **Bind half**: `0092E0D0 ReplaceLegacyTextureSlotRefAndRelease`, `009308D0 ReplaceLegacyConstantSlotRefAndRelease`, `ReleaseAndSetSlotRecordGroupAcbBound`, `0092A310`, `00929C60`, `012DE4A0`, `01A22D20`, `00933580`, `009252B0`, `00936560`, `01342DE0`, `0135FE50`, `01364420` (V# validator), `00930790`, wrapper slots `00226090 00226C20 00226C60 00BD1AB0 00BD1CA0 00BD1E40 00BD2650 00BD2970 00BD2B30 00127670 00127800 0092CD20 0092E930 013156B0 013158D0 022512E0 0853D770 0853D930 0854FA10 0854FA70 0854FBF0 0854FD40 0854FDC0 08551530 08551590 08551710 08551860 08551940 085519C0 01360000 0135FD60 01361200 01361270 0391E7F0`.
- **Constants half**: `00090520`, `000B4DF0`, `000E70B0`, `003EDA30`, `00090C10`, `0135EBB0`, `0135F430`, `01374E80`, ACB/DCB typed-view slots, `001537B0`, `00855100`, SH user-data slots, `000FC310`, `012094F0`, `01207AB0` bodies (when their CPU producer is split out), the inlined rollover copies inside all of these (census families: 106 rollover, 65 constant-publish bodies).
- **Not dead (title CPU code that keeps running)**: `0299ADE0 LookupClassedFxdbSemanticId`, all callers marked MIXED, the title dictionaries (`BF0E6E0`), the CPU producers (`9ED2AE0[phase]`, `g_ambientCameraConstantPool` fill), `013518C0`, `02BDA8A0` and `0197AF70` bodies.

## 7. GPU-free test plan (consolidated)

1. `bind_tables_idiom`: change filter, dirty bits (1/16/0x1000 << lane), null bind, pending-len clear, dual domain, `id==0`.
2. `view_resolution`: class/table mapping A,B→c0; C,D→c12; F→c3; pending-len → `Cpu`; pending-without-source error; null F → default address.
3. `inline_cpu_snapshot`: raw / structured / typed / stride-0 / invalid (keep previous) with the byte counts of the existing `ctx_inline_buffer` cases.
4. `constants_publish`: copy-at-publish, alignment, token semantics, `bytes==0`, last-wins, ring wrap vs fake fence timeline.
5. `vertex_stream`: pointer stability, adjacency, rollover, stride change.
6. `sh_user_data`: dword→push offset, bounds refusal, sticky shadow.
7. `frame_constant_rows`: 0x7FC copy, `serial%3` rotation, unchanged-row skip, root order 4/9/10, `0x1011` dirty.
8. `wrapper_vtable`: slot offset → (semantic adapter, class, dirty bit, domain) for all 34 BN-E + 11 CN-G + 15 CN-C slots against the RELA-parsed table.
9. `dictionary_bind`: hash hit/miss/mode≠2, id 0.
10. `sf_journal`: last-wins, survives submit, discard clears UI domain only, sampler index formula.
11. `site_table_golden`: per composite, `(class,id,source)` golden sequence and count = §5 columns.
12. `census_self_check` (tooling test): no function outside the replaced set stores to `arg+{0x20,0x40..0x6200,0x73C0,0xDAC0,0xE780}` (closes F6).

## 8. Open questions (each with the exact static fact that closes it)

| # | Question | Closing static fact |
|---|---|---|
| Q1 | Does any game-core function read `ctx+0x40/0x39C0/0x5540/0x73C0` through the TLS context (not through another object)? | For the 4 GAME-CORE readers with `TLS-tracked base` (`00A776F0`, `069A1170` rows at `+0x40/+0x50/+0x98/+0x6B0/+0xE30`; `00D2C6D0`, `04564E50`, `08C9F0F0` `heuristic`): decompile the reads and show the base register's origin (`[fs:0]-0x28` load vs other object). `069A1170:2297` already shows `+0x20B90` is a different object. |
| Q2 | Does `sv-effects` already index `FxdbSemantic{Primary,Fallback}ClassTables` by hash? | Grep `sv-effects` for the class-table loader; otherwise dump `BF0E6E0` layout (`{u32 hash,u16 id@+4,next@+8}`, confirmed in 012DE4A0). |
| Q3 | Which wrapper vtable is graphics and which compute (naming inversion, chunk04 vs `startup_ctx_interface.rs Lane::Graphics`)? | Slot +0xB8 bodies: `000B4DF0` (table `0A3DC5E8`) writes the DCB span `ctx+0x12610` → `0A3DC5E8` = graphics/DCB, `0A3DC2C8` = ACB/compute [R chunk04/ctx-interface-slots]; confirm by which table `02D73FC0` stores into the object whose `[fs:0]-0x28` is the main context. |
| Q4 | Which BN-B composites are renderer-pure vs mixed with game decisions? | Per composite: list non-bind, non-`sub_0` callees from `gen_table.py` data (done for the 66: `feat.json` in scratch); a composite with only bind/publish/`LOBYTE` noise is renderer-pure (`0093C190`, `00938B10` candidates). |
| Q5 | Is `backing+0x28` (frame-owner stamp in `01A22D20`) read by title code? | xrefs of the stamped field in Scaleform CPU code (`MaterializeRetailScaleformTextureBacking`, texture-release path `0330C590`). |
| Q6 | Max byte size and rate of `00090520` publishes per frame (ring sizing)? | Static max of `a4` over the 146 call sites (sizes seen up to 0xF0..0x7FC) + `01208090`'s 0x7FC rows x 3 lanes x roots; sum over `MainViewRenderPhase_ExecuteJob` sites. |
| Q7 | What are the weak cells `ThirdFinishWeakCell`, `RetailFrameConstantsWeakCell`, `RetailPostCameraFirst/SecondWeakCell` (`sub_0(...)` calls)? | Their stock values (null thunk vs profiler hook); if they are non-null thunks that do observable work (e.g. frame-constants begin/end), CN-D needs them. Dump the cells' data bytes in the ELF. |
| Q8 | Is the pointer returned by `000FC310` read after the vertices are written (title readback)? | Caller bodies `05309A50`, `035AAAC0`, `0113C130`, `0354A0F0`, `03837D00` after the write loop. |
| Q9 | What reads `ctx+0x1E878/0x1E898` (zeroed by `01202760`) and the dispatch flag word `+0x1E6A0`? | xrefs to `+0x1E898`, `+0x1E878` in renderer-only code; if only renderer code, they are native state. |
| Q10 | Does any title reader consume `ctx+74124` (0x1210C, "flag byte set by ctx-iface slot +0x50")? | xrefs to `[ctx+0x1210C]`. |
| Q11 | Which phases of `qword_9ED2AE0` run on the menu/loading path? | Table at `9ED2AE0` (RELA targets) + `byte_BF04DB0` init. |
| Q12 | Is `064FE840` (MIXED bind) in the world path? | Callers (2) and its bind sites; the pseudo-C file was not produced by the bulk export — export it first. |
| Q13 | `059AB4B0` (tagged binds): an init function (44 allocator calls, `sceKernelCreateSema`/`EventFlag`) — misclassified? | Read its first 80 lines; if it only constructs sync objects, drop it from this spec (kept as `NOT-BIND`). |

## 9. Implementation order (menu → loading → in-game)

Boot evidence used: loading screen reached; world-load calls `RunRetailRegularPostAdmissionOwner 000B55E0` (uses **neither** `00090520` nor `000B4DF0` [R doc c25 line 71]), entity resolve `00351970`, Scaleform UI, scene attachments, vehicle two-layer compute (`000B4DF0`/`000E70B0`/`003EDA30` via `08210420 RowPassBindBlockBuilder` → `000E70B0` [R callee list]).

| Rank | Work | Reason (menu → loading → in-game) |
|---|---|---|
| 1 | `BindTables` core + `view()` + rewire of `classify_slot`, `bind_graphics_storage`, `ctx_inline_buffer` (§3); `SlotTable`, dual domain, tests 1–3 | every later item calls it; removes the title-memory dependency of the existing owners |
| 2 | **UI path**: BN-D `01A22D20` journal → UI domain; CN-A `00090520` for the HAL uniforms (`sf_hal_draw`); `009210C0`; `0252AE50` | menu is Scaleform; already half native, converts without a new draw path |
| 3 | CN-B `000FC310` (startup callback `05309A50`, regular callback `0113C130`, rectangle fallbacks) | first non-UI renderer call on the startup path |
| 4 | CN-D frame constants: `01202760`, `01140C00`+`01209740`+`012094F0`+`01207AB0` (`RunInitialFrameSetup 0318C870`, `RenderRetailRegularCallback`) then `01208090` | regular callback and initial setup reach them before the world; `01208090` is the 52-site hot spot of `MainViewRenderPhase_ExecuteJob` |
| 5 | BN-A/BN-A2 leaves (`0092A310`, `00929C60`, `012DE4A0/5A0/6D0/DEE0`) + post inputs of `03837D00` (`062A6940`, `0197AF70`, `02F5F0C0`) | loading/menu post chain (`RenderFrameWithTemporalReconstruction`: 34 dictionary binds + 27 publishes) |
| 6 | BN-C (`00933580`, `009252B0`, `00936560`, `00926570`, `0091F1A0`) with terrain (`BindTerrainVirtualTexturePageBlocks`), hair (`06F684C0`), billboards/weather | world load: terrain, hair key bank, particles |
| 7 | CN-A/CN-G for the remaining world publishers (`02BB3BA0`, `0354A0F0`, `081571D0`, `07D12840`, `00090C10`), `013518C0` site patch | scene attachments / decals / decoration |
| 8 | CN-C scalar args (`001537B0` x62 callers, `00855100`, SH user-data slots) | compute dispatch family; required by every `EmitRetailComputeDispatchStateFlush` caller (vehicle two-layer compute, visibility compute, hair) |
| 9 | BN-B composites by caller activity: `0369E590`'s `0091CF40`, `011F3D80`, `0091CCA0`, `06414250`, `08210420`; then pass stubs (`sub_2349720`, `sub_64910D0`, `sub_64914A0`, `sub_64595F0`) | in-game scene passes; each composite is a site table (§4 BN-B) |
| 10 | BN-E / CN-G vtable slots (34 + 11 + 15): native wrapper vtable; do together with the compute path (items 8, 9) because vehicle compute uses the ACB table | virtual users of `0A3DC2C8`/`0A3DC5E8` |
| 11 | BN-X hand-off to S1; census self-check (test 12) | closes the map gap F6 |

## 10. Files

- `D:/SkylineVice/target/wk-spec-S3/spec.md` (this file)
- `D:/SkylineVice/target/wk-spec-S3/entries.tsv` — 259 rows: entry VA, name, family, role, game-side sites, callers, contract id, reuse owner, mirror fields, confidence, top callers, vtable slot role
- `D:/SkylineVice/target/wk-spec-S3/table_direct.md` — the §5 table; generators `gen_entries.py`, `gen_table.py`, `_common.py`
