# Renderer engine knowledge · Series 1.0.2.1

Private reverse-engineering reference for `game_scarlett_master.exe`. Image base `0x140000000`, BLAKE3 `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`. Addresses are RVAs unless identified as object offsets, shader instruction offsets, or hashes. Names are analysis labels unless the executable or shader archive supplies them.

The evidence here concerns the executable's producers, records, state, shader behavior, consumers, and lifetimes. “Verified” means read in disassembly, data, or shader instructions. “Observed” refers to a captured title execution. “Inferred” means an edge or interpretation still requires proof. Static ordering inside a routine does not establish cross-thread ordering or GPU completion. The appendix preserves field layouts, instruction addresses, and shader identifiers.

## Contents

- [Startup, render heaps, and state](#startup-render-heaps-and-state)
- [Command contexts, tables, and indirect records](#command-contexts-tables-and-indirect-records)
- [Memory, streamed geometry, and object reuse](#memory-streamed-geometry-and-object-reuse)
- [Indexed and mesh graphics](#indexed-and-mesh-graphics)
- [TriangleCollection and decals](#trianglecollection-and-decals)
- [Instance culling, meshlet dispatch, and skinning](#instance-culling-meshlet-dispatch-and-skinning)
- [Ray-tracing scene and geometry](#ray-tracing-scene-and-geometry)
- [Post-processing and exposure](#post-processing-and-exposure)
- [Decoration](#decoration)
- [DistantObjects and horizon lights](#distantobjects-and-horizon-lights)
- [Frame ordering, output, and settings](#frame-ordering-output-and-settings)
- [Detailed engine reference tables](#detailed-engine-reference-tables)

## Startup, render heaps, and state

**Startup chain.** The graphics initializer reached from `+0x5804379` is `+0x19f4df0`. It normalizes its setup record, registers at `+0x19f4f4a`, invokes platform initialization at `+0x19f4f4f → +0x2478440` and tests the returned AL. Failure hits `+0x19f4f58`. The admitted continuation calls the heap publisher `+0x5eb2480` at `+0x19f4f59`. A bit of initialization state is set at `+0x19f4f78 → +0xa943959` before subsequent program and fixed-function initialization. Teardown enters `+0x248b570` through the tail wrapper near `+0x2497b0d`. An earlier VM bootstrap `+0x1e1cf60` clears the record, stores three page-table pages for Series S and four otherwise, then makes two reservations at `+0x1e1d00a` and `+0x1e1d039` and initializes nine pools. The configure record's output fields were not read again in that caller. A separate static reachability survey found no second reachable graphics initializer or command-line backend selector in this image. The presence of a broad quality-settings schema does not establish another renderer.

**Heap A/B/C.** `+0x2478e22 → +0x5c5ff00 → +0x1e86440` reserves a range and constructs five partitions. A is the chunk pool, sized by startup record `+0x158/+0x15c` (defaults `0x40000/0x20`, chunks rounded to 64 KiB); B and C follow, with rounded lengths from `+0x160/+0x168`. The physical page list is `+0x75df180`. `+0x5eb2480` copies B/C bases and lengths to `+0x77aeb08..+0x77aeb20` and computes the whole-buffer view key `([view+0x18] - [+0xa943aa0]) >> 5`, stored at `+0x8d7ab7c`. This is publication of coordinates and a key, with no reference-count acquisition. A-relative byte offsets come from `+0x4da8e10`. The no-view fallback in `+0x4e4af00` puts the whole-buffer key at record `+0x44` and the A-relative offset at `+0x48`. An object's own key uses bit 31.

**B/C CPU consumers.** `+0xcba720 → +0xcc8170` lays out C for lanes 1–3 and B for lanes 4–5. Lane selection `+0x26784b0` advances the slot and resets the fill word. `+0x31e30` reserves from the head or tail with compare-exchange, using per-lane base, used offset and capacity. The size table starts at `+0x77ae260`; `+0x77ae2a0` is alignment bias. B's optional arena uses a 16-byte bitmap allocator (`+0x5acf100`, claim `+0xf9f00`, returned pointer at `+0xfa093`). `+0x4fb0200` either returns immediately through `+0x4fb0330` or queues a 32-byte return record using the frame stamp and one of three deferred buckets. `+0x1f77ec0` rotates and releases the current bucket.

**Inline C and writeback.** After lane 3 the setup lays out pool tables, an inline table of 48-byte records, and an extra span. Pool-table bytes at `+0x77ae448`, inline pointer at `+0x77ae2e8`, inline index at `+0x77ae2f0`, extra pointer and length at `+0x77ae370/+0x77ae378`. `+0xcc8691` publishes the inline base, `+0xcc86e1..+0xcc86ed` fills it, and `+0xcc8709` writes it back. `+0x624cb0` queues the static task record `+0x77ae3a8`; `+0x2678250`, its function, reloads the three selected C spans and optional C span and writes back those cache lines. The task record does not carry a snapshot of the pointers. On the mode-1 shutdown route `+0x21b69f5` dispatches cleanup before platform teardown, but `+0x26782b0` does not clear all globals or prove completion of all queued work. The restart route has a different next state.

**Escaping inline holders.** `+0x4fd1120 → +0x4e35360` keeps the inline pointer in the thread graphics block at `+0x11e8`; `+0x4e35520` sets the index. The confirmed replacement edge is later rebind. `+0xe48d90` publishes a cache record while holding `+0x77ae418`; null sets select the inline table and other sets copy an extra-span record. Existing keys retain the previous record. `+0x3d6690` erases the record from the paired reset path `+0x52497cd`; `+0x26768a0` is the map exit destructor. `+0xb5d50` has three direct lookup callers, which copy a record into object `+0x190` or an index to `+0x338`. Destruction of those copies was not identified. `+0x4e33370` allocates `count × 48` bytes in lane 3. `+0x534d620` allocates and writes via its own loop or a tail call to `+0x534dba0`; both use streaming stores and return without their own store fence. Some callers allocate before the writer entry, so the two entries alone leave a timing gap.

**Whole-buffer and sibling keys.** `+0x325c500` publishes `{flags,key}` at `+0x325cc1a` and `{flags,key,A,B}` at `+0x325cee8`, both through `+0x4e89080` in one invocation. Flags in the two-dword record are `0x20` or `0x18000020`. Its two callers are `+0x1064327/+0x1064343`, the latter conditional. A/B are slots derived from the own SRVs of the two skinning buffers. See the skinning section for the writer, readers, and release correction.

**Startup queues and argument signatures.** Five queue records are initialized. The first is direct and the other four differ in pipe/queue slot. `+0x5a86180` initializes the fence to zero with next value one; `+0x2472560` initializes 256 records of stride `0x50` and writes `0x7f` at record `+0x5040`. The pre-recorded flush work is reissued by `+0x2482660`; the allocators for those records are not reset in the verified path. `+0x248b570` drains in queue index order. The startup signature objects at `+0x75e75d8/5e0/5e8/5f0/5f8` denote Draw (16 bytes), indexed Draw (20), single Dispatch form (12), ordinary Dispatch (12), and Mesh Dispatch (12), respectively. The two Dispatch identities are distinct even though both records have three dwords.

**Programs and fixed-function state.** The eleven clear bundles are interned after heap publication by calls to `+0x1d65750`, followed by the state-table initializer. Distinct scalar, float/uint mixed, and four-output programs appear in the sequence. A blend handle is a CPU interner ID. Startup builds twelve depth requests, five rasterizer requests, and 257 disabled-blend/write-mask requests before the sampler. `+0x1819119` interns the sampler and `+0x1819129` publishes it globally at `+0x8d47528`. The next unconditional state requests are twelve enabled-blend keys, beginning at `+0x181913a`. The interner hashes all 68 bytes under `+0x75b30f8`, increments an indexed 16-bit count on a hit, and creates a CPU description at object `+0x10` on a miss. `+0x56ff980` decrements one acquisition and on zero removes the hash entry, frees the object, and recycles the ID. Four requests publish IDs, but all twelve acquire references. Deferred recipe work still reaches the pool after the interning caller returns. See DistantObjects for the concrete consumer and the appendix for all keys and call/store sites.

## Command contexts, tables, and indirect records

| Engine operation | Verified entry and state |
|---|---|
| Direct compute from graphics context | `+0x56a20`, three group dimensions, flush `+0x248c2a0`, active list at context `+0x127c8`. |
| Direct compute from compute context | `+0x13e340`, flush `+0x248c6b0`, list at context `+0x12348`. X/Y/Z saved in EBX/EDI/ESI. List preparation and a dynamic callback may precede the flush. `+0x248c9bd` clears dirty state; control joins at `+0x13e3ec`. |
| Indexed graphics | `+0x248ce00` consumes index count, instance count, start index and base vertex, with first instance zero. `+0x274750` is another indexed path. |
| Draw selector | `+0xbfa70` has distinct indexed and nonindexed branches; nonindexed uses vertex count, instance count, first vertex and zero first instance. |
| Mesh | `+0x555e640` consumes group count X with Y=Z=1 after flush; callback at `+0x555e6d0` may change the selected state. |
| Graphics state apply | `+0x32520` applies topology, requested variant, pipeline, root, index/vertex buffers, viewport/scissor and attachments. `+0x33311` applies the target array; `+0x32130` applies graphics tables, views and constants. |
| Resource tables | Entries `+0x4d9efc0` and `+0x4eec8d0` adjust the graphics and compute context by `+0x12780` or `+0x12300`; both fill loops read packed layout entries starting at `+24`, with counts at `+11/+13/+15`. The graphics fill resolves the low 11-bit slot, updates cached pointers and dirty state, and uses a type-specific null record on a missing object. |

**Compute state.** Program pointer at context `+0x10`, root `+0x118`, PSO `+0x120` in the program, and slot/count pairs at `+0x10e/+0x110/+0x112`. Context-backed values are at `+0x47120/+0xdac0/+0xdb00`. Dynamic state changes before the flush are material. The engine fills 32-byte records from resource objects and can refresh an object's dirty slot. Fresh table pages are owned by the recording context until retirement. The page pool gives the first slot a free sentinel and checks the stamped token before a released page can be reacquired. The appendix includes the allocator, table producers, and non-table arguments.

**Graphics recipe.** The shared 32-byte recipe input to `+0xb5a5d0` is bundle/layout pointers `+0/+8`, blend/depth/raster IDs `+0x10/+0x12/+0x14`, sample/topology selectors `+0x15/+0x16`, eight RTV bytes at `+0x17`, and DSV byte `+0x1f`. `+0x1f76ed0` copies it to variant `+8`; PSO arrives at variant `+0x38`. A no-DSV lookup hashes a substitute depth ID from `+0x9dd6f40`; the emitted recipe still uses the stored ID. `+0x86f090` builds a `0x2b0`-byte stream from bundle root and stages, fixed-function state and attachment formats. The selector byte and the material binding can change separately. `+0x2476e20` chooses the first present graphics shader for the bundle root, using its stored hash at stage `+0x18`; `+0xfa09f0` parses the marked root part on a miss. This proves root selection, not every effect's active root.

**Indirect object vs address.** Object forms read the resource at argument object `+0x20` and conditionally add the suballocation offset at `+0x14`, according to flags at `+0x10`. Address forms use the common backing at `+0x75df108` and subtract the base at `+0x75df140`. Traced issue sites take one record. Object/VA pairs by kind are `+0x248ca90/+0x248cbe0` (Dispatch), `+0x94360/+0x248cd20` (single Dispatch), `+0x248d000/+0x248d1b0` (Draw), `+0x248d350/+0x248d500` (indexed), and `+0x4e33e10/+0x555e800` (mesh). The source of a GPU-written count or address requires separate evidence from the issue site.

## Memory, streamed geometry, and object reuse

**Dynamic binding producer.** `+0x2490fa0 → +0x248d6a0 → +0x248d6d0` owns allocation, callback, and binding. `+0x248d6d0` takes allocator context, binding, callback object/target pair, and length. It requests 16-byte alignment, calls the callback at `+0x248d70f` with the object or `+0x248d719` without it, then joins at `+0x248d71b` with destination R14 and length RDI. The binding splits into slot `binding >> 2` and table ordinal `binding & 3`; `+0x4da8e70` makes the A-relative binding. The destination by itself proves neither the callback identity nor complete initialization. The separate 96-index factory below uses a different writer.

**Allocation identity.** The graphics allocator tracks 88-byte page nodes, page base at node `+0x10`, references at `+0x20`, wrapping generation at `+0x24`, owner at `+0x40`. Pool init zeros count and generation, `+0x5c2e4/+0x5c2fe` claim a context and increment generation. `+0x6b10` keeps each slot's span; replacement and cleanup drop it. `+0x4da9f80` links the node on zero. `+0x2474a4f` stamps the reuse token and `+0x5c280 → +0x4dad000` checks completion before reuse. Address equality alone cannot identify a live allocation or a submitted reader.

**Placed buffers and geometry lifetime.** The 0x40-byte geometry wrapper class is identified by vtable `+0x61e0360`. `+0x4ec5390/+0x4ec59e0` reach backing initialization at `+0x6dc20` (borrowed streamed data or allocation/copy). Wrapper `+8` is count, low 12 bits at `+0xc` are stride, `+0x18` is backing address, `+0x20` is resource, `+0x38` is index-view address. `+0x4fafdb0` releases and, for owned backing, frees immediately. The deleting destructor `+0x6b9aa0` and three release/recreate callers converge there. No GPU wait or deferred free occurs in that routine. The caller that orders final draw or acceleration-structure use before destruction was not established.

**Raw streamed indexed case.** The traced R16 path ties an exact archive payload range to a placed wrapper and an indexed draw. The watched payload was `0x28c9960` bytes and completion of the full payload join was not observed. CPU access, fixups, same-address remaps, and mixed-batch completion remain separate tests of identity.

**CPU consumers.** Resource factory `+0x1d40f90` gives one readback identity. Creation is insufficient evidence of the fence or the first CPU load. Streaming also builds objects directly in archive-backed mapped memory, e.g. `+0x4da6330` installs vtable `+0x6209118`. The unload path calls deleting destructor slot 0 with flag 1 at `+0x10823c/+0x108535`, then can unmap via `+0x2591398`. Existing vtables at a destination when a later request is enqueued were commonly observed and do not alone prove corrupt ownership.

**Fragment store and failures.** Store 5 places fragment headers and packed PRD0 child tables. The publication, typed vtable install, deletion entry and deletion-loop return were mapped. At `+0x555cb12` a captured store-5 failure tried to read part count via a null child (read at address `0x3c`). In the repeat, child 196's qword at the placed field was nonzero in the uniquely matched archived source; the dump contained a zero field. No later mapping change or instrumented write was found for that placement. The clearing writer remains unknown. Earlier zero-vtable evidence after two same-slice remaps involved a different observed child sequence. The kind-5 selector divide at `+0x4a4ef2) is a separate fault: `+0x330020` selects a descriptor and publishes it at owner `+0x10`, then `+0x4a4ea0` dereferences its table and divides by the u16 count at table `+0x20`. Positive counts fit; the observed divisor was zero and the dump lacked the selected descriptor and table bytes. The direct and registry selection routes remain distinct.

## Indexed and mesh graphics

**Generated indices.** `+0x15ebff0` fills 192 bytes in two iterations, three 32-byte stores per iteration at `+0x15ec134/+0x15ec175/+0x15ec17e`. `+0x15ec4d9` passes 96 elements, the stack pointer and length, and no external backing to `+0x15ec7a0`. `+0x15ec4e5` publishes the wrapper at `+0xa92d860`. `+0x6dc20` allocates and copies before the stack range is reused. `+0x4fc3491` loads the wrapper, `+0x117001` stores the index object at context `+0x12638`, and `+0x117164` reaches the indexed draw. `+0x32830` reads the same object and `+0x328b8` binds it with format 57, count × stride and view address. Release is `+0x4add147`, then global clear at `+0x4add153`. Their chronological first use and last submitted fence were not observed.

**Direct mesh material.** The sole direct caller of `+0x6b210` is `+0x4ebdacc`, with upstream batch walkers at `+0x4028d/+0x4042d`. The material in R15 supplies the effect pointer, a frame byte selects effect `+0xc68`, pass count is the high byte, and bits 15–23 give the first pass. `+0x4ebd950` takes the program from effect `+0xc78`; `+0x4ebd96c` publishes the matching 24-byte pass row from effect `+0xc70` at context `+0x12748`. `+0x4ebdb1a` clears it after the draw. `+0x4ebd9c2 → +0x4da8bc0` supplies the per-pass binding stream. In the verified emitting branch, EBX multiplies the masked owner count before the direct call at `+0x6b3ea`.

**Requested vs bound mesh state.** The program supplies MS/PS and optional AS; the callback at `+0x555e6d0` precedes dirty-state apply. The actual root bind is at `+0x327c5`, with final dispatch tail at `+0x555e789`. The dirty stencil reference is a separate output-merger operation. Color and depth are selected independently by `+0x4fc6a50/+0x4fc69b0`; material stamps are renderer counters, not descriptor lifetimes. The counted material entry loop `+0x4da8c69..+0x4da8cff` supplies constant blocks on the traced branch. Captured pipeline manifests gave stage containers but no exact `+0x6b3ea` invocation, material row, and post-callback root join. No particular archived stage pair can be assigned to that draw from those manifests.

## TriangleCollection and decals

**CPU production.** `+0x54be170`, called at `+0x1db8b6`, allocates params, batches and instances from ring 1 at `+0x54be76d/+0x54be78e/+0x54be7b0`, zero-fills them at `+0x54be7c5/+0x54be7d2/+0x54be7df` and publishes instances/count at `+0x909a3e8/+0x909a3f0`. Records are 12-byte params, 52-byte batches and 92-byte instances. Group publication at `+0x54bebca` precedes batch stores starting `+0x54bed92`. At `+0x54befe2`, RAX=R14+52 denotes an emitted batch and RAX=R14 a skip. The two collector launch sites use 48-byte groups. Ring wrap reuses the bytes, and the bump allocation itself establishes no protection from wrap while copying.

**Manager storage.** `+0x5eb2d70` stores heap proper at manager `+0`, object byte count at `+4`, page count at `+0x18`. `+0x5b54adf` allocates the object extent, `+0x1d6ecc0` seeds `{free units,0}` at the base and at the allocator header, with optional ALIGNPAD before the base. The code computes `0x15e3f0` heap proper, `0x15e400` object extent, `0x15e3f8` allocator header and `0x15e3f` free units for the traced configuration. These values were calculated from the code. Zero initialization of the remaining bytes was not established. Page count starts at 1024 and halves to 2. Page minima object is manager `+0x90`, with count and initial words from `+0x24968b0`.

**Shader semantics.** Ordinary pass 0 reads typed R16/R32 indices; pass 1 decodes meshlets. Classification uses alpha, float3 or packed 24/24/16 positions with scale/bias/axis rearrangement, then bone selection, remap, facing, and box or seven-axis sphere tests. Bone modes are per-vertex stream, header-selected, rigid and none. Pass 1's flag bit 2 can select header bone handling: header bits 29/30 affect shared bone vs packed per-index data. Wide source-index conversion to R16 has not been established for all inputs. In ordinary pass 0 header dword 0 aliases the index data; bits `0x60000000`, batch bone descriptor at bytes `20..23` and rigid sentinel at `40..43` determine when bones and remap are untouched. Vertex raw view provenance starts at the wrapper from R13 / producer input +8. That is distinct from the ordinary index wrapper.

**Clear and end pass.** `+0x2018760` alone builds the release list from ring 1. List pointer `+0x909a3e0`, count `+0x909a3dc`, capacity `+0x909a3d8`. `+0x33671b0` binds count × 4 bytes and dispatches `ceil(count/64),1,1` at `+0x3367549`. The per-update globals are reset at `+0x1db896`; `+0x9785c3..+0x9785cc` runs clear before collection. The final collector call at `+0x3367c63` invokes `+0x24962a0` once for a nonempty group sequence. It is DefragHeap pass 3, `CS_DefragHeap_PostAllocateValidation_85ea2b99`, hash `bb928ea8280a2336`, one thread. It loads the heap header via u6, then stores it at `d7 - d5 - ((value & 0xffffff) << (d3 & 31))`, using b5. Page minima are bound but not read by this shader. The exact readers of u7 remain open.

**Output and readers.** A produced 20-byte record for n triangles contains `{3n,1,payload>>1,0,0}`; empty publication has a zero count and sentinel start. Both decals at `+0x39db135` and trails at `+0x1420275` read through `+0x248d350`. The decal call computes `offset=20×slot` from a u16 and the resolved issue occurs at `+0x248d4e8` after the context flush and optional skip. The two collector sites share the output allocator. Clear, allocation, both groups, end validation and later manager relocation can affect the same heap. Later relocation can rewrite start index. Exact per-slot relocation and cross-frame fences remain open.

**Hybrid decal draw.** The fixed selector at `+0x39dc100` uses technique hash `5df8b652`, `vfx_decal_standard_new / draw_hybrid_gpu` pass 0. Its stages are `VS_Decal_Hybrid_Gpu_0987ba51_Wrapped` and `PS_Decal_Hybrid_Gpu_0987ba51_Wrapped`. The archive identifies six pixel exports, but blend, rasterizer, depth/stencil and stencil ref are inherited. `+0x4fbbf20` resolves table `+0x7665ce0`; pre-draw lookups `+0x39dbe14/+0x39dbe21/+0x39dbe2e` take entries 0,1,3. Factories at `+0x1edc3be/+0x1edc400/+0x1edc440` may reuse existing resources and release at `+0x2605f79/+0x2605f8c/+0x2605f9f`. A six-MRT mapping and the actual initialized contents were not proven. The other selector callers cannot be identified as the fixed technique from the shared indexed call alone.

## Instance culling, meshlet dispatch, and skinning

**InstanceCulling → CullMeshlets.** The job has a 16-byte record stream at `+0x48`, per-batch counts at `+0x50`, and a 32-byte allocation at `+0x58` whose first 12 bytes are dispatch counts. Publication instance at `+0x25d82c5`, lane-4 32-byte allocation route at `+0x4e31db6`; lane turn ends at `+0x267859d`. The first writer resets `{0,1,1}` at `+0x3deaef`; InstanceCulling's BatchCull/BatchNoCull returning atomic adds the wave's emitted count to X of u11 when it appends the `+0x48` records. The `+0x3904a0` consumer runs pass 12, `CS_AllocBatchCSCullOutput`, converting the per-batch counts to offsets in place. Pass 13, `CS_BatchCullBatchCSMeshlets`, runs indirectly from `+0x58`, one X group per input record in the admitted ordinary interpretation. Six variable bindings distribute to u11/u12 and t79/u8/u9/t82 according to the pass. `+0x390112`, CullMeshlets pass 10 `CS_InitBatchCullDispatchArgs`, resets `{0,1,1}` for the next batch; one group, one active thread, only the first three dwords written. The alternate `+0x32c02c0` body, pass-13 mode-byte handling and inherited globals remain unjoined.

**Skinning siblings.** `+0x27c0400` creates A/B at `+0x27c0569/+0x27c0613` and their second views at `+0x27c0593/+0x27c0630`. A is `0x640000` four-byte elements, B `0xc80000`, formats 39, class 3, pools `0x34/0x36`, flags `0x88`. Object globals are `+0x8562638/+0x8562660`. The resource's own view is a whole-buffer raw R32 typeless SRV, verified via `+0x2496d00 → +0x2473abf → +0x4ec5bb0`; the second view is its raw UAV. `+0xd756e0` binds the own views, `+0xc5da40` the second views, and later `+0x325c500` computes the two own-view keys. `+0x27c1500` releases each second view before its object.

**Skinning scope correction.** The three access callbacks `+0x366d0/+0x8cf800/+0x8cfa20` wrap `ped_skinning_cs`. Begin/end scope builders `+0x56e60/+0x6ce2b0) bracket the loop `+0x4e3cdd0` reached from `+0x27c2190/+0x27c2270`. Its dispatch at `+0x4e3d1aa` is the only identified writer of the pair. Declare helpers `+0x52d8e90/+0x52d8f50` dereference pool index at object `+0x12` without a null check. Earlier null checks in bind helpers are therefore insufficient: they skip work or leave slots unset, and the callbacks fault. The initializer registered at `+0x5b47cef` under `0x2f4335a5` is the sole creator route. It has not been ordered against the render-thread startup admission point. The writer shader body, later context scope slots and all GPU consumers were not fully mapped.

## Ray-tracing scene and geometry

**Producer records.** `+0x75480` is the common initialization backend. At `+0x7554f` the request in RSI has a CPU row pointer at `+0`, count in the low 26 bits at `+0x10` and scene selector at `+0x18`; RDI is the selected record address. `+0xacfc12` is the corresponding BLAS-only path for the same 48-byte raw geometry rows. The returned pointer is kept in owner `+0x28`. A TLAS request can pass an older address at `+0x20`. `+0x4ee1870` relocates records and rebases geometry and transform pointers. Initialization arenas rewind at top-level scheduling, and a distinct arena rotates for resized BLAS records. `+0x3260db0` drains owner records to parallel record/destination/refit arrays. Flag mode `0x20` selects refit. The two scheduler implementations `+0x2490110/+0xfe4e50` reach their lists through the contexts installed by `+0x4e6b090`. Acquiring a list or flushing during scheduling can change it, so the entry-list identity is insufficient.

**Entity lifecycle.** `+0x4edf6c0` produces entity BLAS owners, 48-byte rows from `+0x4ee0430`, update at `+0x4edfe8a`; `+0x4ee03d0` selects a rebuild or in-place refit. The two entity-keyed tables at `+0x840d870` each begin with group count, occupied count, and groups pointer. A group is `0x790` bytes: sixteen control bytes and sixteen `0x78` slots. Owner starts at slot `+8`, key/entity is repeated at owner `+8`, destination at `+0x18`, record at `+0x28`. `+0x4ee1950` carries a matching owner to the current table and erases the previous slot, so the owner address changes. Changed geometry triggers a carry miss and a new owner. `+0x54933c0` drains uncarried owners into the double-buffered deferred list at `+0x840a4d0`; `+0xbfaea0` frees the other list after rotation. The geometry wrapper's own freeing caller remains a separate lifetime.

**Unit geometry.** Renderer start `+0xcc5160` makes 128-byte box and quad owners at `+0x840db40/+0x840dbc0`. Constructors `+0x5c0c2b0/+0x325d620` create 8/4 vertices of stride 12 and 36/6 R16 indices. Common row writer `+0x5c0c3b0` creates one triangle row with no transform or vertex offset, positions R32G32B32_FLOAT and indices R16_UINT. The heap record is outside the frame arena; destination allocation is `+0x56abf90`. `+0x3260d50` adds both to the BLAS queue with refit false while the latch `+0x840d8e4` is clear. No code that clears the latch was found. Shutdown `+0x325e830` drains the deferred lists, releases destinations and records, and calls the buffer destructors for both owners. Idle-at-shutdown was inferred, not proven by a local wait.

**Scene and TLAS instances.** `+0x4e93bd0` writes 96-byte rows to scene `+0x28` with count/capacity at `+0x24/+0x20`. Row `+0..+0x3f` has four transform columns, `+0x40` has low-24 instance ID and high-byte mask; `+0x48` has low-24 contribution plus selectors and flags; `+0x50` holds owner destination (owner `+0x20`, else `+0x18`). The initializer applies the selector, transposes to a 3×4 matrix with `+0x55ace30`, then emits a 64-byte instance. `+0x55aceb0` maps flags: force opaque wins over nonopaque, cull-disable wins over front-counterclockwise, and engine bit 4 adds `0xc0` with unresolved meaning. Empty-selector or retired rows can be parked on the box with a zero transform; a real quad row uses a real matrix. Scene ownership, traversal shader binding and whole-scene completion were not demonstrated by the unit case.

**Other geometry producers.** `+0x503b340` takes system GPU-filled rows and queues refits; `+0x291a00` takes destination and rows from streamed assets with rehydration. Neither was proven to be a static, self-owned producer. A private archived R16 payload can identify an index range independent of the wrapper, but no equivalent vertex owner was established. Traversal research identified descriptor-derived, shifted root-address and computed node bases. The descriptor identifies a node, while shader code controls traversal, instance transforms and accept/reject semantics. Do not equate complete per-pass traversal coverage with the presence of a single node operation.

## Post-processing and exposure

**Exposure creation.** `+0x15060c0` loads PostFx effect to `+0x7b977a8`; technique hash `6e413d11` selects relative pass 22, database row 10469. `+0x1b92120` finds the target at `+0x7b95760` from the creator `+0x5cd57b0`. It is one 1×1 RGBA32F target. `+0x5bf4540` seeds fixed-function IDs used by `+0x1b924f0`; pass flag 4 overrides blend and leaves depth and raster inherited. The traced target has depth/stencil disabled, no cull, sample count 1, topology selector 4 (triangle). `+0x5cd5780` declares word `0x800`, POSITION0 R32G32_FLOAT slot 0 offset 0. The input filter `+0x86fa70` uses VS metadata and can omit, preserve or supply missing elements; row 10469 keeps POSITION0 only. Verified stored VS hash `1850ec4f96287a10`. The draw issues three vertices, one instance, first vertex 3 and first instance 0. Visible state, with/without LUT, history and both coefficient readers are separate selection conditions.

**Early luminance/history.** Luminance and previous-history textures have distinct factories and initial writes. History is ping-ponged by selected slot; the next exposure reads the prior output. A 5×1 fallback texture was seen but its explicit initialization was not proven. The sampled optional LUT remains separately selected. Do not substitute empty-work initial values for the populated path: histogram pass 9/19 overwrites primary luminance.

| Stage | Engine chain and data |
|---|---|
| Downsampled scene for t137 | `+0x1df8871` publishes the eighth-resolution target at `+0x7b957e8`. Pass 14 selected at `+0x1467d8b` writes MRT0 and MRT1, shader `d6ac591e9315efe8`. `+0x17bf2f6/+0x1467701` forward MRT0's texture to the histogram. |
| Range t135 | Factory globals `+0x8767518/+0x8767520` hold 5×1 RGBA32F and its UAV. The pass-3 selection and dispatch `+0x146c065/+0x146c1c6` use shader `9eb59d3f50721f0a`, t137/t138/t139, b13 and u12 (key `e0125631`). Later gather and reduce read texel zero's y/z range. |
| Scale t91 | Key `daaf2ac8`, stride 16. `+0x50cca80` selects override or the slot from `+0x8767528`, selector `+0x8767724`. Two one-element factories `+0x1dc96c8/+0x1dc9724`. Pass 10/11 writes the alternate slot. Pass 12 writes one float4 (two b13 values and reciprocals) via `+0x28f977b` or `+0x28f9c05`; `+0x428189` flips the slot. The actual last writer must be matched to the selected SRV. |
| Pass 7 clear | `+0x1469811`, one 16×16 group clears 256 R32_UINT bins. Shader key `278fd3def498008c`. |
| Pass 8 gather | `+0x1469e88`, key `ce12a1269a7a3e2c`, 16×16 threads, groups `(source width,1,1)`, Y advances by 16, crops against floored b13 bounds. Reads t135.yz, scene t137, first t91 scalar and conditionally t142, bins luminance and atomically adds group counts to u17. |
| Pass 9 reduce | `+0x146a53f`, key `3e35726bb4b4a897`, one 256-lane group. Reads populated u17 and t135, consumes b13 bounds and percentile data, writes primary plus u20 adjustment. The branch at `+0x146a35c` chooses 9 or 19 by R13B. b13 upload is 240 bytes. |
| Composite adjustment | u20 one RGBA32F element, allocation/view factory offsets `+0x210/+0x218`. `+0x25f33f9` publishes its SRV through key `4453e49c`; `+0x6fe39c` caches the object. All 12 composite pixel variants declare t118 for that key. The 16-entry selector table at `+0x62ff040` chooses ordinal 0–11. Pass 0 `aeb5bc7f08d1132c` conditionally reads X and XY. An earlier publication of that same key precedes the write and is not the successor. |

**Exposure outputs.** The current exposure RTV feeds a first conditional draw at `+0x28f7035` as an SRV. The two coefficient elements have their own later SRV bindings and range. The history successor changes the RTV/SRV roles. The output chain needs the exact conditional draw and coefficient publications; a binding alone does not establish which later draw actually read them. See the Exposure draw table for exact roots, constants, and binding locations.

## Decoration

**Manager allocation.** Constructor `+0x1dbd870` zeroes both bank slots at manager `+0xe8`; publication is at `+0x8f05d50` before `+0x5bb7140` calls the initializer. On the verified TLS branch in `+0x1dbdd70`, initialized byte at TLS block `+0x1440` and an all-ones token at `+0x1438` branch to `+0x1dbde7d`. This skips configuration setup, but all resources are still created. Two banks each contain five color allocations; setup stores formats 29,28,28,28,28 at `+0xd0` and depth format 20 at `+0xe1`. Then five depth allocations with stencil views and two integer pyramids per depth allocation use formats 17 and 3. Each pyramid has a quarter-size main chain and two separate one-texel tails, for 30 pyramid allocations and 45 textures total. The clear/draw chain below addresses only part of that set.

**Blend and preimage.** `+0x152a72c` binds five selected mip RTVs. Depth is unbound at `+0x152a73c`. The clear at `+0x152a76c → +0x50a5e80` uses group `+0xbc` as mask. The one-lane branch `+0x50a6288` selects the actual RTV and clear metadata; for a fresh first-bank lane 0 the four words are zero. The first fixed preimage in the blend is the second-bank object at manager `+0x110`, distinct from first-bank MRT0 at `+0xe8`. The second-bank factory is the second iteration of `+0x1dbdf62`; its release is `+0x25cacf3`. `decoration_copy` (key `99a36931`, `CS_DecorationCopy_c8599a44_Wrapped`) dispatches at `+0x152ac17` when group bit 0 is set, 8×8 threads, matching pixel coordinates. First-bank input is wrapper `+0x38` via token `+0x64c`; second-bank output uses `+0x48` via `+0x64e`. The color parent is format 29. The copy's alternate SRV is explicitly 28 (linear), and the title UAV inherits 29. Those are different interpretations for nonzero colors, even though transparent zero is identical.

**Blend shader reads and forwarding.** The three-vertex draw at `+0x152b075` reads five fixed preimages and row-selected resources and writes five MRTs. The 0x130-byte row has sampler IDs at `+0x58/+0x5c`; the shader indexes the sampler for both. The fixed lane-zero SRV is built into group `+0x30` at `+0x152ac7a`. The later conditional forwarding at `+0x152bc4f` carries the same mip at argument record `+0x28`. Mode five, default flags routes via `+0x11c0ab6 → +0x28e5280`; `+0x28e4ba0` rotates the input into `+0x10`; `+0x28e56ea` resolves it, and draw path `+0x28e575c → +0x28e45e0 → +0x28e479d` consumes three vertices. The original first output is the single RTV at `+0x28e467b`. BlurFilters effect from `+0x1cb65a0`, binding key `ca9160ac`, technique keys `2d0a9208/3ff9a45b`, latter slot `0x27`. Exact selected pixel shader, root parameters and dynamic constants for the reachable variants remain open. The blend draw is not the last reader of the forwarded mip.

**Startup sampler readership.** Besides the store at `+0x1819129`, five direct reads of `+0x8d47528` were found: `+0x231e17` for the two decoration row fields; `+0x17daf56` and `+0x1c65ba5` in eight-record loops; `+0x1b88bcb` broadcasts four lanes into record `+0x880`; and `+0x55bf6e3` is the default branch of selector `+0x55bf6d0`. The selector has ten direct callers and substitutes alternate IDs for flags `0x10/0x20/0x40/0x80`. Only the decoration row was joined to a specific shader sampler instruction. A CPU record store alone does not settle the later binding or draw.

## DistantObjects and horizon lights

**Pipeline recipe and cache.** `+0x5bc00ed` resolves DistantObjects, stored at `+0x9164f48`. The setup at `+0x1dc5716` finds graphics technique `75eaa6fe`, HORIZON_VEHICLE_LIGHT, and uses effect table entry bits 15–23 to select the bundle. Archive stages are `VS_HorizonVehicleLight_dd3865b7_Wrapped` and `PS_HorizonVehicleLight_dd3865b7_Wrapped`. The two recipe calls `+0x1dc5809/+0x1dc5821` use a null vertex declaration, first RTV byte 10, DSV byte 20, and differ in raster ID. First blend ID comes from `+0x9ab399a`; second raster ID from `+0x6b51e2e`. The cache miss at `+0xb5abdd` retains a variant and can enqueue `+0xb5ac21`; deferred worker `+0x2479f1c` reaches the same builder, which rereads the blend ID's pool at `+0x247981a`. The variant structurally retains only the ID. First result stored at `+0x87ba5f0` has no verified direct draw reader. Second at `+0x87ba600` is requested through `+0x35c5175 → +0x517acd0`, retained at context `+0x12330`, applied to `+0x123b0` by `+0x3266f`. Reset at `+0x35c5303` clears only the requested slot. Cached variant and recorded commands can outlive it.

**Compute writer and coupled outputs.** Separate technique `e5724681` selects HORIZON_VEHICLE_LIGHT_CULLING pass 0, `CS_HorizonVehicleLightCulling_5f6d6b75_Wrapped`, fingerprints `2cfa4a6ad9ef005a` and `0fe637614c52cf60`. `+0x35c7732` allocates 16 bytes, `+0x35c7746` writes `[4,0,0,0]`. `+0x35c4ff2` dispatches `ceil(inputCount/64),1,1`; 64 lanes per group and an in-shader count check. t299 has count × 32 bytes, t300 one 84-byte record, u22 the Draw record at `+0x87ba5b8`, and u23 four-byte compacted records at `+0x87ba5c0` with capacity `+0x87ba544`. b501 contains the count and selected backing offset. Inherited t20 reads offset `+0x114/+0x118`; inherited b0 reads data within the first 64 bytes and at `0x40/0x54/0xd0`. The elected lane atomically adds accepted count to u22+4 (shader offset `0x644`); each accepted lane uses its prefix and returned base to write u23 (offset `0x680`). Per-input loops may emit repeatedly. Sizing and identity of u22 alone cannot bound the paired output. Draw `+0x35c527c → +0x248d33a` takes one 16-byte record; it skips if applied PSO is absent. Exact live attachment subresources, inherited b0/t20 generations, compacted capacity proof and first variant's last use are open.

## Frame ordering, output, and settings

**Renderer queue and frame records.** `+0x1f6330` enqueues nine-qword slots into the 96-slot ring `+0x75df298`. The consumer `+0x2481e90` walks 80-byte records in order. Type 0 batches ordered work, type 2 publishes output, type 3 begins a frame and updates its origin token. Type 1 as callback is inferred. The frame-token ring at `+0x75de4b0` has 16 records of stride `0x90`, token at `+8`. A slot's fence and value are at `+0x30/+0x40`; the consumer copies them to local stack `+0x98/+0xa0` at `+0x248200b/+0x2482013` and signals after the slot at `+0x2482608`. The context's last-submitted global is not a substitute: its update can lag this enqueue or advance beyond it. Reading the consumer's slot value yielded 1,406 agreements in the observed run, while the stale global agreed only 542 of 1,335.

**Present record and planes.** `+0x24846d0` transitions the current scene and, when selected, UI plane and flushes through `+0x50bb280`. `+0xcd72b0 → +0xcd7320` publishes reusable record `+0x75e0dd8` under semaphore `+0x75e0e78`. Record `+0` type, `+8` two possible 24-byte entries (resource, color space, width, height), `+0x38` count, `+0x3c/+0x40` pacing words, `+0x44` frame semaphore flag, `+0x48` frame index. Scene array `+0xa9439a8`, UI array `+0xa9439b8`, count `+0xa94390c`, slot `+0xa9437b0`, two-plane flag `+0xa9438f4`. `+0x4fd22c0 → +0x120140` checks display-mode bit 2. The set branch puts scene color space 12 and orders UI before scene in the record; clear branch orders scene before UI with scene color space 0. Compositing z-order was not established by that record. Back-buffer mode change `+0x248d810` and teardown `+0x248b570` publish zero planes. `+0x2474740` retains a two-deep token ring and waits on the token two presents back before rotating the slot. The first scene and UI factory arms have distinct object provenance and consumer chains.

**Render configuration, camera, and timing.** The title's settings layout, defaults and enums were read from embedded metadata and initialization writes. See the appendix for the 15 structures, 158 members, 132 knobs, and the application paths. The render-size/output-size decisions, LOD bias, upscaler-selection branch and camera jitter chain are title-side decisions. The verified jitter chain reaches the viewport projection state. The final GPU constant-buffer identity remains open. The frame driver `+0x4fd1ad0 → +0x4fd1b20` advances after simulation; queue consumption occurs separately. The title's limiter, frame interval and QPC-derived step are distinct.

## Detailed engine reference tables

The following details retain the original addresses and evidence qualifications. Offsets within executable objects and shader programs are labeled where applicable.

### Graphics metadata and quality knobs

#### Verified metadata layout

- **Member table** (packed): `u8 kind`, `u16 count`, `u16 recordOffset[count]`, `char* names[count+1]`,
  then the records.
- **Name**: `u8 length`, then bytes XOR `(0x9e*(i+1)) & 0xff`.
- **Member record**: +0x00 pointer to an attribute-callback slot, +0x18 name hash, +0x1c type, +0x1d
  subtype, +0x1e flags, +0x24 initial value (f64), and for enumerations a pointer at +0x2c.
- **Structure record**: member-table pointer, name hash, size, flags, then `u32 memberOffset[count]`.
- **Type codes**: 0 bool, 4 u16, 5 int, 6 uint, 7 float, 0xb string, 0xc structure, 0xe enumeration.
- **Attributes**: per member `{has, get, count}` callbacks. Ids are start-up integers, not hashes. Their
  meaning was read from their users: int, uint and float minimum, maximum and step, label, description,
  category, screen.

Collection layout: `graphics` +0x010, `advancedGraphics` +0x090, `video` +0x1d8, `videoCardDescription`
+0x218, `ai` +0x228, `audio` +0x248, `population` +0x270, `physics` +0x288.

| Structure | Name hash | Size | Members |
|---|---|---|---|
| `rage::fwGraphicsSettings` | 0x299f3ebe | 0x80 | 28 |
| `rage::fwAdvancedGraphicsSettings` | 0x66dc3753 | 0x148 | 80 |
| `rage::fwVideoSettingsBase` | 0xb8861789 | 0x40 | 9 |
| `rage::fwVideoSettings` | 0xea88dc46 | 0x40 | 0 own |
| `rage::fwOutputResolution` | 0x274c585e | 8 | 2 |
| `rage::fwRefreshRate` | 0x8e5e1907 | 8 | 2 |
| `rage::fwAiSettings` | 0x45fe06e3 | 0x20 | 4 |
| `rage::fwAudioQualitySettings` | 0x2ed2889c | 0x28 | 5 |
| `rage::fwPopulationSettings` | 0x43f0fd02 | 0x18 | 2 |
| `rage::fwPhysicsSettings` | 0xd85bc3ee | 0x18 | 1 |
| `rage::fwSystemSettingsCollection` | 0xbbade83d | 0x2a8 | 8 |
| `rage::fwSettingsData` | 0x60082ba9 | 0x10 | 2 |
| `rage::fwPlayerStatusSettings` | 0x66bd68d2 | 0x18 | 5 |
| `rage::fwActivitiesSettings` | 0xd21b1559 | 0x18 | 3 |
| `rage::fwPromptSettings` | 0xa1a150db | 0x20 | 7 |


Enumerations:

- **Quality level** (+0x6d70d18): Low 0, Medium 1, High 2, Ultra 3, Custom 4, Special 5.
- **Scaling mode** (+0x6c36128): Mode1o1 0, 1o2, 2o3, 3o4, 4o5, 5o6, 7o8, 9o10, 11o12, 14o15, 29o30 (10),
  5o4, 3o2, 7o4, 2o1, 5o2 (15). Ratio tables are at +0x655bc78 and +0x655bcb4.

#### Settings members

Storage: the active instance is `M + 0xc98 + off`, with `M = *(*(image+0xaad3ce0)+8)`; staged is
`M+0x1390+off`, pending is `M+0x1a88+off`.

Columns: member | off | type | default | range | reset | applied by or readers.

- Type: b bool, u uint, i int, f float, L quality level, E scaling mode.
- Default: `ctor>preset` gives constructor and platform-preset values when they differ.
- Range: the engine's own `min..max/step`.
- `R`: the engine defers a change through a device reset.
- Last column: the setter and engine global, or `rd` plus reader functions. "none" means only the
  whole-collection copy at +0x3356b80 touches it.
- `g.` is `graphics.`, `adv.` is `advancedGraphics.`. Setter and global names carry the `gfx__` prefix in
  the database.

```
-- Display and HDR
g.hdr|020|b|1 (preset: from display)|-|R|none
g.hdrIntensity|024|u|50|0..100/5||none
g.hdrPeakBrightnessUIDefaultNits|028|u|600|-||none
g.hdrPeakBrightnessGameDefaultNits|02c|u|1000|-||none
g.hdrPeakBrightnessManuallyChanged|030|b|0|-||none
g.hdrPeakBrightness|034|u|1000|300..10000/100||none
g.hdrBlackLevels|038|u|50|0..100/5||none
g.hdrFilmicMode|03c|b|1|-||none
g.gamma|040|u|15|0..30/1||rd +1e777e0
video.uiOverlay|1e8|b|0|-||rd +1e0fb30,+26192a0,+7b4e10
video.uiResolution.width/height|1ec/1f0|u|0|-||rd +26192a0
video.adapterIndex|1f4|u|current|-||+0x5ea7450 (first apply only)
video.outputIndex|1f8|u|current|-|R|+0x5a7c3d0
video.refreshRate.numerator/denominator|1fc/200|u|60/1|-|R|rd +1e0fb30
video.resolutionFullscreen.width/height|204/208|u|1920x1080, then the display mode|-|R|vic_set_screen_size -> +0xa9438cc/+0xa9438d0
video.tripleBuffered|20c|b|0|-|R|g_SwapBufferFlags (+0xa94390c) = v|2
video.frameRateLimit|210|u|0 (30 seen at run time; source not found)|0..144||vic_frame_time_us (+0x98f84ac), vic_min_timer_step (+0x6849844)
video.vSync|214|u|0>2|0..2|R|rd +2241fd0
-- Resolution, anti-aliasing, frame pacing, system
g.desiredFPS|04c|u|30|30..500/10||none
g.fsrQuality|054|u|0|0..4|R|ApplyAntiAliasingSettings -> g_UpscalerOff (+0xab4680c)
g.graphicsQualityPreset|05c|f|0|0..1/0.05||none
g.taa|07c|L|1|0..2|R|ApplyAntiAliasingSettings -> +0x5ebe640(taa>0), g_TaaIsMedium (+0xab4681e)
adv.asyncComputeEnabled|0a0|b|1>0|-||none
adv.fsrSharpen|0c0|f|0.2|0..2/0.05||none
adv.scalingMode|144|E|0|0..15|R|SetScalingMode -> g_ScalingMode (+0x85642b4); ComputeRenderAndUiSizes
adv.sharpenEnabled|160|b|1|-||ApplyAntiAliasingSettings -> g_SharpenEnabled (+0xab467ff)
adv.sharpenIntensity|164|f|1|0..4/0.05||none
adv.transferQueuesEnabled|174|b|1>0|-||none
adv.mapMSAA|1c8|b|0|-||none
adv.vrsEnabled|1c9|b|0|-||rd +5778730
adv.manualMipBias|1d0|f|0|-10..10/0.1||rd +13f3f60
-- Ray tracing
adv.bvhQuality|0a8|L|0|0..3||SetBvhQuality -> +0x6ade5bc; RtBvh_InitFromSettings -> RtBvh_Init
adv.rtDirectionalShadows|138|L|0|0..3||ApplyShadowSettings, CreateShadowTargets, LightingConfig_FromSettings
adv.rtLocalShadows|13c|L|0|0..3||UpdateRtShadowFlags -> +0x8d59c28/29; LightingConfig_FromSettings
adv.rtLODLightShadows|140|b|0|-||none
adv.rtDynamicShadows|141|b|1|-||UpdateRtShadowFlags -> +0x84ce860
-- Shadows
g.directionalShadowQuality|050|L|0|0..3|R|ApplyShadowSettings -> CascadeShadowResolution -> 1/res at +0x84ddbc0
g.localShadowQuality|068|L|0|0..3|R|SetLocalShadowLodBoost (+0x6b520b8); LightingConfig_FromSettings; rd +229c60,+cc1a70
adv.directionalScreenSpaceShadowQuality|0bc|f|0|0..1/0.1||ApplyShadowSettings -> +0x5ad0b50; rd +15eaf50
adv.shadowAlphaShadowQuality|14c|L|0|0..2||rd +cc38a0
adv.shadowAlphaTintedShadows|150|b|0|-||ApplyShadowSettings -> +0x84dce25
adv.shadowGrassShadows|154|L|1>0|0..2||SetGrassShadows -> +0x8d7ab80 = min(v,1)
adv.shadowLongShadows|158|b|0|-||none
adv.shadowParticleShadows|159|b|0>1|-||ApplyShadowSettings -> +0x84dce34
adv.shadowSoftShadows|15c|L|0|0..3|R|rd +5ad0b10
adv.terrainShadowQuality|170|L|1>0|0..3|R|none
adv.worldHeightShadowQuality|1c4|f|0|0..1/0.1||ApplyShadowSettings -> +0x84de798/+0x84de79c
-- Lighting
g.ambientLightingQuality|044|L|1>0|0..3|R|g_AmbientLightingQuality (+0x8fcfa2c)
g.globalIlluminationQuality|058|L|0|0..3|R|rd +1ee7bc0,+57097c0
g.lightingQuality|064|L|0|0..3||rd +ff0120
g.subsurfaceScatterQuality|078|L|1|0..2|R|rd +5705360
adv.alphaTransmission|0a4|L|2|0..3||SetAlphaTransmission -> +0x68b6cf8
adv.lensFlaresScreenResDivExponent|118|i|2|0..8||rd +5bca770
adv.ssroSampleCount|168|i|2|2..16||none
adv.timecycleQuality|1cc|L|1|0..3||LightingConfig_FromSettings; rd +15e77f0,+52a9590
-- Reflections and water
g.mirrorQuality|06c|L|0|0..3|R|rd +1949e0,+7b4cb0,+25ef720,+5c754a0
g.reflectionQuality|074|L|0|0..3|R|SetReflectionQuality -> +0x8551640, cube +0x8551628, mips +0x855162c
g.waterQuality|08c|L|0>4|0..2||derived summary (+0x5b37ad0)
adv.waterLightingQuality|19c|L|0|0..3|R|rd +5b83070
adv.waterReflectionResX|1a0|i|1024|0..4096||rd +5b83070
adv.waterReflectionResY|1a4|i|512>1024|0..4096||rd +5b83070
adv.waterReflectionSSR|1a8|b|1>0|-||none
adv.waterReflectionQuality|1ac|L|1|0..2|R|none
adv.waterRefractionQuality|1b0|L|1|0..2|R|none
adv.waterSimulationQuality|1b4|L|2>0|0..3|R|rd +5b83070
adv.waterSurfaceWaveSimQuality|1b8|L|2|1..2||rd +5b83070
adv.waterTessellationQuality|1bc|L|2>0|0..2||rd +5b83070
-- Volumetrics
g.volumetricsQuality|088|L|0>4|0..3||derived summary (+0x5b37a40)
adv.scatteringVolumeQuality|148|L|1>0|0..3|R|none
adv.volumetricsLightingQuality|190|L|1>0|0..3|R|SetVolumetricsLightingQuality -> +0x849ad3c; rd +1eed8f0
adv.volumetricsRaymarchQuality|194|L|1>0|0..3|R|SetVolumetricsRaymarchQuality -> +0x849ad38
adv.volumetricsRaymarchResolutionUnclamped|198|b|0|-|R|rd +1eed8f0
-- Textures and streaming
g.anisotropicFiltering|048|u|0|0..4|R|none
g.textureQuality|084|L|0|0..3||none
adv.texLodScale_Global|0d8|f|1|0.1..1||g_TexLodScales (+0x7453e20..+0x7453e50)
adv.texLodScale_Mat_High / Mat_Med / Mat_Low|0dc/0e0/0e4|f|0.25 / 0.5 / 1|1..100||same vector
adv.texLodScale_Buildings / Objects / HD / OrphanHD|0e8..0f4|f|1|1..100||same vector
adv.texLodScale_LOD / SLOD1 / SLOD2 / SLOD3 / SLOD4|0f8..108|f|2 / 4 / 8 / 16 / 32|1..100||same vector
adv.maxTexUpgradesPerFrame|110|i|5|5..10||g_MaxTexUpgradesPerFrame (+0x6849848)
adv.textureStreamingQuality|114|L|3|0..3||SetTextureStreamingQuality (+0x21f9650, about 25 flags)
adv.pedMaxTextureQuality|12c|L|3|0..3||none
adv.pedPropMaxTextureQuality|130|L|3|0..3||rd +5ccbf20
adv.vehicleMaxTextureQuality|188|L|1>0|0..3||rd +1a66010
adv.weaponMaxTextureQuality|1c0|L|1>0|0..3||rd +1d90340
-- Hair and fur
g.hairQuality|060|L|0|0..3|R|SetHairQuality -> +0x69c3f1c/20/28, +0x7c178e8
adv.furDisplayQuality|0c4|L|1|1..2||rd +14b5e80
adv.hairGpuMemoryBudget|0cc|L|0|0..3||rd +5701e00
adv.hairSimulationQuality|0d0|L|0|0..3||SetHairQuality -> +0x69c3f24
-- Effects
g.particleQuality|070|L|0|0..3||SetParticleQuality -> +0xa924824
adv.damageModelsEnabled|0ac|b|1|-||+0x99f6fc0
adv.decalQuality|0b0|L|2|0..3||+0xa49ec7c
adv.motionBlur|11c|b|1|-|R|UpdateMotionBlurSettings -> +0x92c766c
adv.motionBlurLimit|120|f|16|8..32||UpdateMotionBlurSettings -> +0x92c7670
adv.motionBlurScale|124|f|1|0..4||UpdateMotionBlurSettings -> +0x92c7674
adv.particleLightingQuality|128|L|0|0..3|R|SetParticleQuality -> +0xa924828
-- Geometry, level of detail, vegetation
g.tessellation|080|L|0|0..3||SetTessellationAndDeepSurface -> +0x68ba2c8
adv.decorationResolutionShift|0b4|i|1|-|R|rd +1dbdd70
adv.deepsurfaceQuality|0b8|L|2>0|0..3|R|SetTessellationAndDeepSurface -> +0x68ba2cc; rd +15ea180,+57db5e0
adv.grassLod|0c8|f|1|0.5..1.4/0.1||none
adv.lodScale|0d4|f|1>0.75|0.75..1/0.05||g_LodScale (+0xa15e200); SetLodScale -> +0x6b520b0 = 50+950*clamp01
adv.smallCullThreshold|10c|f|1|1..100||+0x684984c
adv.POMQuality|134|L|1>0|0..3||none
adv.terrainQuality|16c|L|0|0..3|R|SetTerrainQuality -> +0x84db78c
adv.treeQuality|178|L|0|0..3||SetTreeQuality, SetTreeQuality_b (tables by level)
adv.treeTessellationEnabled|17c|b|0|-||+0x876fea0
adv.imposterQuality|180|L|1|(no attribute)||SetImposterQuality (tables by level)
adv.vehicleLodBias|184|f|0|0..1/0.1||+0x8fe0850
adv.vehicleHDCount|18c|i|0>2|0..10||rd +1a66010
-- World simulation (not graphics)
ai.behavior / components / motion / timeslicing|238..244|L|2|0..3||rd +19c6070 (timeslicing)
population.pedDensity / vehicleDensity|280/284|L|2|0..3||none
physics.quality|298|L|2|0..3||rd +2a41a0,+2d78ab0
```

One open inconsistency: `texLodScale_Mat_High` (0.25) and `Mat_Med` (0.5) default below their stated
minimum of 1. Treat that range as unverified.

Per-level tables decoded:

- Cascade resolution by `directionalShadowQuality` (+0x63deff8): 1536, 1280, 2048, 4096. It can be halved,
  with a floor of 1024 when sun shadows are ray traced.
- `treeQuality`: +0x62034a8 = 0.075, 0.075, 0.225, 0.3; +0x62034b8 = 1, 1, 1.5, 2; +0x62e7c90 = 0.1, 0.4,
  1, 1.
- `imposterQuality`: 0, 0, -1, -1 and 1, 1, 1, 0.
- `hairQuality`: -1, 0, 1, 1.25. `hairSimulationQuality`: 1, 2, 2, 2.
- `reflectionQuality`: level 0 gives cube 128 with 7 mips; above 0 gives 256 with 8.

Menu metadata:

- Category 0x7a62ca2d is the Graphics tab, which `vic_settings_register_sections` never registers.
- Category 0x8cb118f1 is Display.
- Category 0x8ad58210 marks members with no row.

Label keys confirmed by hash (the name id is joaat of the key, the help id is the key plus `_desc`):
`vid_hdr`, `vid_vsync`, `vid_framerate_limit`, `gfx_fsr`, `gfx_desired_fps`, `gfx_directional_shadowq`,
`gfx_local_shadowq`, `gfx_global_illumination_quality`, `gfx_hair_quality`, `gfx_lightingq`,
`gfx_mirrorq`, `gfx_shader_taa`, `gfx_sssq`, `gfx_tessellation`, `gfx_volumetricsq`, `gfx_waterq`,
`gfx_furdisplayquality`, `gfx_grass_lod`, `gfx_amblightingq`, `rtdirectionalshadows`, `rtlocalshadows`,
`rtlodlightshadows`, `rtdynamicshadows`.

The attribute table maps `0xaadb87cf` to `volumetricsLightingQuality` and `0x8a446cc3` to `volumetricsRaymarchQuality`.

### Settings apply and reset paths

The manager keeps three settings data objects of 0x6f8 bytes, with the collection at +0x450 of each:
active `M+0x848`, staged `M+0xf40`, pending `M+0x1638`. Flags: `M+0x2488` staged, `M+0x2489` save,
`M+0x248b` pending. Listeners are at `M+0x2450`.

| Slot | Function | Role |
|---|---|---|
| 3 | `gfx__SettingsManager_Update` +0xcab420 | per frame: applies staged, saves |
| 8 | `gfx__SettingsManager_RequestSettings` +0x2244bf0 | the menu's entry: reset path or staged path |
| 9 | `gfx__SettingsManager_GetSettingsData` +0x5073a10 | `M+0x848` |
| 10 / 11 / 12 | defaults +0x1d6fe80, min +0x2242800, max +0x2242850 | |
| 20 | `gfx__SettingsManager_NeedsDeviceReset` +0x22429a0 | |
| 21 | `gfx__SettingsManager_ApplyPendingAfterReset` +0x22429d0 | |
| 22 | `gfx__SettingsManager_OnDisplayModeChanged` +0x1eb9350 | |

`gfx__SettingsManager_ApplySettingsData` (+0x1d70c40) keeps the old data, deep-copies the new data into
active, calls each listener with (old, new), then calls `vic_apply_graphics_settings`.

The reset list is the `R` column above (35 compares in `gfx__Settings_NeedsDeviceReset`, +0x22448c0).

- **Render size**: `gfx__ComputeRenderAndUiSizes` (+0x7b4e10) multiplies the output size by the
  `scalingMode` ratio, then the active upscaler can replace it. No dynamic resolution was found.
- **Upscaler**: `gfx__Upscaler_GetById` (+0x7e93b0) returns object +0x7b99040 for 6 and +0x7b98e08 for 7;
  ids 0..5 return null. `gfx__Upscaler_Reselect` (+0x290b2a0) switches after a reset.
- **Frame rate**: `frameRateLimit` drives the frame time; `desiredFPS` has no reader.
- **Ray tracing**: `rtDirectionalShadows` and `rtLocalShadows` set the "any ray-traced shadows" bytes in
  `gfx__LightingConfig_FromSettings` (+0x3281ce0) and the flags in `gfx__UpdateRtShadowFlags`
  (+0x5b28110). `bvhQuality` reaches `gfx__RtBvh_Init` (+0xbfb0b0), which sizes pools from five per-model
  constants. What enables ray-traced reflections or global illumination was not traced.

### Sizing, sampler bias, camera and the frame loop

**Where the render size is decided** (verified): `+0x1de4030` (signature
`41 57 41 56 41 54 56 57 55 53 48 83 EC 40 48 89 CE 8B 0D ?? ?? ?? ?? 65 48 8B 14 25 58 00 00 00`):

1. output size from the display settings (+0x114, +0x118 of the object) to the globals +0x8fdc560 and
   +0x91ac9fc;
2. the scaling mode (+0x85642b4) through `gfx__ScalingModeToRatio` (+0x3e3fbf0) to a ratio; render size =
   output × ratio, stored at +0x99fecf8 and +0x99fecfc (store at +0x1de40d5:
   `89 05 ?? ?? ?? ?? 89 C8 48 8D 0D ?? ?? ?? ??`);
3. `vic_upscaler_render_size` (+0x7e92f0) then lets the upscaler overwrite the render size (+0x99fecf8/fc)
   and write the largest render size (+0x8fdc558/c), through slots +0x48, +0x50, +0x58;
4. the UI size goes to +0x92d7924/8.

It runs from +0x26192a0 and +0x5beb350, when the display settings change (inferred), and the device-reset
path (+0x25f35a0) reads the render size to rebuild its targets. About 60 functions read +0x99fecf8, so the
render size must change through this function and a reset, not by writing the global.

**How a size change is triggered** (verified call sites, inferred slot meanings):

- `+0x26192a0` (the live settings into a parameter block, then `+0x1de4030`) and `+0x25f35a0` (the
  device-reset path) are not called directly by a frame: `+0x21b7a40` registers them, with about 45 other
  callbacks (`+0x2247760`, `+0x21b9a20`, `+0x26081a0`, ...), through slot `+104` of the object at
  `+0x75de450` (filled at run time; 66 readers of the render size `+0x99fecf8`, 18 of the largest render
  size `+0x8fdc558`).
- `+0x5beb350` calls `+0x1de4030` on the global parameter block once, from the start-up path
  (`+0x43a4900`).
- The settings apply `+0x2244bf0` (called from `+0x22427f0`) calls slot `+152` of that object when a
  changed setting needs it (bit 0 of what `+0x22429a0` returns); otherwise it only stores the settings.
  So slot `+152` is the game's own "settings changed, rebuild" request, and slot `+160` is asked
  elsewhere whether one is under way.

**Sampler LOD bias** (verified):

| RVA | What | Signature |
|---|---|---|
| +0x13f44a0 | per create and per dispatch, on the struct at upscaler +0x134: mode 0 gives 0; mode 1 gives the formula below; mode 2 copies the value at +0x13c; then applies | `56 48 83 EC 20 8B 01 85 C0 75 ?? C5 F8 57 C0` |
| +0x28f19d0 | the formula: `log2(render width / output width) + (-1.0)` (the constant at +0x5fc6f48) | `48 83 EC 28 C5 FA 2A C1 C5 F2 2A CA` |
| +0x13f4500 | stores the bias to the global +0x75b3120 and, when it changed, calls +0x2475f80 | `C5 FA 10 0D ?? ?? ?? ?? 38 15 ?? ?? ?? ??` |
| +0x2475f80 | rebuilds the 128 sampler slots (+0x75b1ee8, 36 bytes each) with the bias | `56 57 53 48 83 EC 50 48 8D 1D ?? ?? ?? ??` |

The struct is {mode u32, applied f32, manual f32, byte}. On the FidelityFX object it sits at
+0x7b98e08 + 0x134. Who sets the mode was not traced (inferred: a setting). The formula is FSR's
recommendation, from widths only.

Verified chain of the jitter:

1. +0x6e3090 (called from the render preparation +0xa81940) calls the current upscaler's slot +0x40.
2. FidelityFX's +0x40 writes the pixel jitter to object +0x118/+0x120 (per frame-buffer index), then hands
   `(2·jx, −2·jy)` (the constant −2.0 at +0x614f804) to +0x6e3250.
3. +0x6e3250 stores it at object +0xc + 8·index, keeps the previous one at +0x1c, and half the change at
   +0x24 + 8·index.
4. The camera update +0x874e80 reads it at +0x87532e through +0x8759b0 (the upscaler's value when the upscaler
   is temporal, +0x5400180; otherwise +0x2903370).
5. It hands the value to +0x4fa0510, which on a viewport with byte +0x714 set stores
   `jitter / round(size + 0.5)` (size at viewport +0x720) at viewport +0x708. That is the NDC projection
   offset `(2·jx/W, −2·jy/H)`.

Signatures: +0x8759b0 `56 48 83 EC 20 48 89 CE E8 ?? ?? ?? ?? 89 C1 E8 ?? ?? ?? ??`; +0x87532e
`E8 ?? ?? ?? ?? C4 C1 7A 10 0E C4 C1 7A 10 56 04 48 89 D9`; +0x4fa0510
`80 B9 14 07 00 00 01 75 ?? C5 FB 10 81 20 07 00 00`; +0x6e3250
`56 57 53 48 83 EC 20 8B 05 ?? ?? ?? ?? 65 4C 8B 04 25 58 00 00 00 49 8B 04 C0 80 B8 08 00 00 00 00 0F 84 ?? ?? ?? ??`.

The statically verified chain reaches viewport projection state. The GPU camera constant-buffer identity, slot, and matrix offsets remain open. The render function at `+0x17bd7f0` reaches the upscaler and LOD update through `+0x290b0a0` at `+0x17be982`.

| RVA | What | Signature | Mark |
|---|---|---|---|
| +0x22571e0 | the game's run function: registers the frame callback +0x4fd1ad0 and runs the loop | `56 48 83 EC 70 C6 05 ?? ?? ?? ?? 00` | verified |
| +0x4fd1ad0 | one frame: +0x4fd1af0(1), +0x11f740, +0x4fd1b20, then +0x4fd1af0(0) (stores `cl` to byte +0x98c13c4: an in-frame flag) | `48 83 EC 28 B1 01 E8 ?? ?? ?? ?? E8 ?? ?? ?? ??` | verified |
| +0x11f740 | update: +0x2257700, the systems' update, then a state check | `48 83 EC 28 E8 ?? ?? ?? ?? E8 ?? ?? ?? ?? 84 C0 74 ?? 8B 05 ?? ?? ?? ??` | verified |
| +0x2257700 | the systems' update; at +0x2257815 `vic_update_timers_realtime` (the simulation step) | `56 48 83 EC 30 C5 F8 29 74 24 20 80 3D ?? ?? ?? ?? 00 8A 05 ?? ?? ?? ??` | verified |
| +0x4fd1b20 | the frame's second half | `41 57 41 56 41 54 56 57 55 53 48 83 EC 40 8B 2D ?? ?? ?? ??` | verified |
| +0x4fd1b5f | the call of the QPC limiter `vic_frame_limiter_qpc` (+0x120530); a nonzero result ends the frame early | `E8 ?? ?? ?? ?? 84 C0 75 ?? E8 ?? ?? ?? ?? 84 C0 74 ?? E8 ?? ?? ?? ?? 84 C0 0F 84 ?? ?? ?? ??` | verified |
| +0x4fd1ef7 | the call of the render function +0x17bd7f0 | `E8 ?? ?? ?? ?? E9 ?? ?? ?? ?? 80 3D ?? ?? ?? ?? 01 0F 85 ?? ?? ?? ?? E8 ?? ?? ?? ??` | verified |
| +0x120530 | the limiter: waits on `QueryPerformanceCounter` while +0x7453ec9 is set | `56 57 53 48 83 EC 40 C5 F8 29 74 24 30 8B 0D ?? ?? ?? ?? 65 48 8B 14 25 58 00 00 00` | verified |

### Clear program startup calls and bundle layout

The source is the embedded clear effect at +0x688e110, 0x38c4 bytes. The loader at +0x5904dc0 obtains its effect owner, selects one VS at +0x5904f20 and eleven PS records at +0x5904ee0. Both helpers extract bits 15 through 23 from the technique word and use the result to select a 24-byte pass. VS selection uses the first pass byte and the stage array at effect +0xc38. PS selection uses the next byte and the array at +0xc40. Startup uses the VS from technique zero for every bundle.

The first factory call is at +0x19f4f8a. Every row has the same VS source slot +0x7bc6590. GS, DS, HS and the last two arguments are zero. Each result is a title program-bundle reference or null.

| Call RVA | Technique index | Clear technique | PS slot RVA | Result slot RVA |
|---|---:|---|---|---|
| 19f4f8a | 5 | Clear | 7bc6588 | 75d59c0 |
| 19f4fb5 | 6 | ClearMulti4 | 7bc67a0 | 75d59c8 |
| 19f4fe0 | 7 | ClearMulti2_F16_Uint16 | 75d59d0 | 75d59d8 |
| 19f500b | 8 | ClearF32 | 75d59e0 | 75d59e8 |
| 19f5036 | 9 | ClearF64 | 75d59f0 | 75d59f8 |
| 19f5061 | 10 | ClearF128 | 75d5a00 | 75d5a08 |
| 19f508c | 0 | ClearInt32 | 75d5a10 | 75d5a18 |
| 19f50b7 | 1 | ClearUint32 | 75d5a20 | 75d5a28 |
| 19f50e2 | 2 | ClearUint64 | 75d5a30 | 75d5a38 |
| 19f510d | 3 | Clear16Unorm | 75d5a40 | 75d5a48 |
| 19f5138 | 4 | Clear16Snorm | 75d5a50 | 75d5a58 |

The factory at +0x1d65750 folds the hash at +0x18 of each present stage into a 64-bit key, starting at 4 for these eleven calls. The packed fields at +0x50 contribute three mask groups by bitwise OR. It locks +0x75d5968 and probes a table of 16-byte entries using the MurmurHash3 64-bit finalizer and linear probing. A hit on the key recovers the object from the pool base at +0xab83ec0 and the entry's 32-bit offset. It increments the object's dword at +0x70 and returns the same object.

A miss allocates 0x88 bytes at +0x1f765a0. The vtable goes at zero, five stage pointers at +8 through +0x28, and the binding layout at +0x30. The factory stores the sixth argument at +0x60, key at +0x68, initial reference count 1 at +0x70, OR of stage flags from +0x28 at +0x74, trailing-null-trimmed stage count at +0x78 and mode 4 at +0x79. The layout helper +0x2476d40 starts the four absent external bindings with zero pointers and absent indices, then writes the three packed groups and their offsets.

The bundle identity is interned before any draw. Later format-dependent clear producers select the references at `+0x122646` and `+0xb5b797`.

### Twelve enabled-blend keys

Each 68-byte key is four zero header bytes, the eight bytes in the middle column below, then seven copies of [0,2,1,1,2,1,1,15]. Values are decimal. The first lane encodes enable, source color, destination color, color operation, source alpha, destination alpha, alpha operation and write mask. The table follows the caller's writes in execution order, including writes via RBX, which aliases RSI+5. A dash denotes a discarded return. Store addresses are instruction and global RVAs.

| Call RVA | First lane | Store RVA / global RVA |
|---|---|---|
| 181913a | 1 2 2 1 2 2 1 15 | 1819146 / 9ab399a |
| 1819158 | 1 5 6 1 5 6 1 15 | 1819160 / 9dd6f42 |
| 1819173 | 1 2 2 2 2 2 2 15 | — |
| 1819188 | 1 2 2 4 2 2 4 15 | — |
| 181919d | 1 2 2 5 2 2 5 15 | 18191a9 / 8758aec |
| 18191b7 | 1 2 6 1 2 6 1 15 | 18191c3 / 9ab399c |
| 18191d1 | 1 5 2 1 5 2 1 15 | — |
| 18191e6 | 1 5 2 3 5 2 3 15 | — |
| 18191f9 | 1 2 1 1 2 2 1 15 | — |
| 181920f | 1 5 6 1 8 2 1 15 | — |
| 1819220 | 1 2 6 1 8 2 1 15 | — |
| 1819233 | 1 5 2 1 1 2 1 15 | — |


### Compute table producers and retirement

The encoded binding is a u16. Slot is `binding >> 2` and table ordinal is `binding & 3`. Dirty bits are `1 << ordinal` for SRV, `0x10 << ordinal` for UAV, and `0x1000 << ordinal` for CBV (inferred at the setter). Program change can force cached re-emission with bit `0x20000`.

| Input | Cached record in compute context | Engine writers |
|---|---|---|
| SRV | `+0x31d20 + 32*slot`, descriptor at record +0x18 | `+0x4ff02c0/+0x4e32500`. Byte upload `+0x4eecb40` retains backing at `+0xe800 + 8*slot`. |
| UAV | `+0x40320 + 32*slot` | `+0x511f150/+0x511f160`. |
| CBV | `+0x7440 + 0x40*slot`, descriptor at record +0x38 | `+0x4eeccb0` refreshes the object binding. |
| Prebuilt or cached table | Prebuilt `+0x31ce0 + 8*ordinal`, cache at `+0x31d00` | `+0x4fa9380` adds the GPU offset from `+0x75e73b0`. Fresh table allocation reaches `+0x248ca60 → +0x4e32460`. |

Shared pool globals are base `+0x75df1b8`, node array `+0x75df1c0` and page bytes `+0x75df1cc`. Node lookup `+0x4d9f420` uses `nodes + 0x58 * u32((address - base) / pageBytes)`. The 31 observed table addresses were consistent with 128 KiB pages. The capture did not independently read the page size.

| Node offset | Meaning and writer |
|---|---|
| +0x10 | Page address, initialized at `+0x247ac20`. |
| +0x18 | Retirement token, initialized to −1 and set to −2 at `+0x31c3a`. Reuse skips −2 and checks other values with `+0x4dad000`. |
| +0x20 | Hold count. Set to 1 at `+0x31c42`, incremented in `+0x4d9f420`, decremented in `+0x4da9f80`. |
| +0x24 | Count of acquisitions from the free list, incremented at `+0x5c2fe`. |
| +0x40 | Holding context, written at `+0x5c2e4`, cleared by final release. |
| +0x48 | Linked retirement records `{next, fence entry, u32 epoch}`, written at `+0x50b89ec/+0x2474aff`. |

The context chooses a page at `+0x31b90`. The table allocator's slow path places page owner, end and remaining bytes at context `+0x12388/+0x12390/+0x12398`. Tables allocate downward. Page take `+0x50b8970` waits its retirement records, then stores the current fence entry in a 24-byte page trailer. Context `+0x12308` points to that 48-byte entry, whose epoch is at +8. `+0x2474a90` adds one retirement entry per recording. The last release queues the node at context `+0x12200`. Reset path `+0x4da9e70` reaches `+0x4da9ec0` to release retained backing, `+0x4da9fc0` for other held pages and `+0x4daa110` for the current page unless it must be kept. The same address can recur on a later acquisition.

### Non-table compute arguments

| Argument kind | Dirty bit | Program parameter/count | Context values |
|---|---:|---|---|
| SRV root descriptor | 36 | +0x110/+0x111 | Eight addresses beginning at +0xdac0. |
| UAV root descriptor | 37 | +0x112/+0x113 | Eight addresses beginning at +0xdb00. |
| 32-bit constants | 38 | +0x10e/+0x10f | Dwords beginning at +0x47120. |

Root position is the program parameter byte plus the element index. Program switch mask `0x700002f0ff` and the root change at `+0x248c75e` mark all three dirty. Reset `+0x4e8aa10` clears the first four SRV entries and sets dirty mask `0xffffffffff`. `+0x4e96590` (wrapper `+0x4e96580`) compares and copies changed constant dwords and marks bit 38 at `+0x4e965eb`. The executable scan found no proven compute writer for either descriptor array apart from the SRV reset. `+0x248ff90` stores into matching offsets on an object with a different state-byte layout. The job `+0x58` for the `+0x390112` path arrives through a 32-byte table UAV. Its earlier consumer passes set constants, but the reset path `+0x38ff60` sets none. The reset shader's dependence on inherited constants was not established.

### InstanceCulling consumer arguments and effect bindings

`0x38FDA0` calls `0x3904A0` at `0x38FE84`, only when job `+0x58` is published (`0x38FDE9`). The
arguments, from the job (rsi) and three lane tables indexed by job `+4`, match the callee's
prologue across its 0xC0-byte frame:

| Arg | Value | Use |
|---|---|---|
| a2, a3 | job `+0x48`, 16 * job `+0x40` | `t82`: the InstanceCulling records |
| a4 | `[0x876FDF0 + 8*lane]` | `u9`: the lane's sink object |
| a5 | `[0x646D870 + 4*lane]` | pass 12's limit |
| a6, a7 | job `+0x38`, job `+0x30` | `u8`: the output, raw |
| a8, a9 | job `+0xC`, job `+0x10` - job `+0xC` | pass 12's batches: first, count |
| a10, a11 | job `+0x50`, job `+0x60` | `u12` and `t79`: per-batch counts, then offsets |
| a12 | job `+0x58` | the indirect arguments |
| a13 | `[0x876FD50 + 8*lane]` | `u11`: the lane's allocation cursor |

The cursor table ends where the sink table begins, so there are 20 lanes. The other tables'
lengths are not proven.

The six variables are resolved by name hash at effect load (`0x5B03CB0`, lookup `0x8E8930`). Each
store keeps the result of the lookup set up just before it, and the flag is 1 exactly for an
unordered access. Each register is the pass's only one of its kind and view shape, from the
passes' disassembly:

| Variable | Hash | Flag | Pass | Register | Bound by | View |
|---|---|---|---|---|---|---|
| `0x840632E` | `0x87DA428F` | 1 | 12 | `u11`, stride 4 | object store, context `+0x39C0` | a13 |
| `0x8406330` | `0xC138D95C` | 1 | 12 | `u12`, typed | `0x511F150`, format 42 (R32_UINT) | a10, a11 |
| `0x8406332` | `0x6C7F3ADE` | 0 | 13 | `t79`, typed | `0x4FF02C0`, format 42 | a10, a11 |
| `0x84062C0` | `0x65732CCE` | 1 | 13 | `u8`, raw | `0x511F150`, format 39 (R32_TYPELESS) | a6, a7 |
| `0x8406328` | `0x2DF8A231` | 1 | 13 | `u9`, stride 4 | object store, context `+0x39C0` | a4 |
| `0x8406334` | `0xDA852A4D` | 0 | 13 | `t82`, stride 16 | `0x4FF02C0`, structured 16 | a2, a3 |

`0x84062C0` is also pass 10's `u8`, the record reset (`0x38FF60`). Pass 13's `t16` (stride 288),
`t78` (an image), `b0`, its sampler and the resource heap are not set here.

- **Pass 12** (`CS_AllocBatchCSCullOutput`, technique `+0x120`): constants [0, a8, a9, a5],
  (a9 + 63) / 64 groups of 64. Thread `i < a9` loads `u12[a8 + i]`. When that count is positive,
  it adds `count + 15` to `u11[0]` and stores `(old >> 4) | 0x8000_0000` back in place, or -1
  when `old` passes the limit.
- **Pass 13** (`CS_BatchCullBatchCSMeshlets`, technique `+0x138`): constants
  [0, `0x10 | (mode ^ 1) << 26`, 0]. The mode byte is per-thread render state
  (`[[TLS] + 0x12B8] + 0x714`), not job state. It is dispatched indirectly from a12, so X groups
  run. Group `g` reads `t82[g]`. Its batch index `(dword1 >> 22) | (dword2 >> 24) << 10` selects
  `t79`. Batch -1 adds 1 to `u8` and ends. Otherwise the group culls through the resource heap,
  appends to `u8` by a returning atomic add, and stores into `u9` at the returned index.
- A body identical to `0x3904A0` sits at `0x32C02C0`. The sites do not cover it.

The per-batch counts follow the same order as X. `0x3DEA00` clears `+0x50` through `0x3DEB80`
(pass 11, `CS_ClearCulledMeshletOffsets`, `u12`) and resets `+0x58` (pass 10). Each
InstanceCulling wave adds its meshlet count to `u13[batch]` (job `+0x50`, a non-returning atomic
add) and writes the batch index into the records it appends. So pass 12 is the first reader of
the per-batch counts, and pass 13 the first reader of X and of the records.

### TriangleCollection classification and output records

The batch record is 13 dwords, indexed by dword: [0] count, [1] source slot, [2] vertex buffer slot,
[3] position stream, [4] alpha stream, [5] bone stream, [6] remap base (-1: none), [7] remap bias,
[8] bone base, [9] flags, [10] rigid bone (-1: none), [11] draw slot, [12] required bone (-1: any).
A stream descriptor is `offset << 8 | stride` (stride in the low 4 bits). Each triangle goes
through these steps.

1. **Indices.** Pass 0 reads elements 3t, 3t+1 and 3t+2 of the typed index buffer. Pass 1 uses the
   meshlet decode.
2. **Alpha test** (flags bit 1). The top byte of the alpha stream's dword at index 0 must be 0.
3. **Positions.** Without flags bit 0: float3 at `index * stride + offset`. With bit 0: two dwords
   with fields 24/24/16. Each field is scaled and biased by fused multiply-adds with the vertex
   buffer header at +0x60 (biases, axis swap at +0x6C) and +0x70 (scales). Swap 1 exchanges x and y;
   any other nonzero value exchanges x and z.
4. **Bones**, the first of these that applies:
   - **A per-vertex stream** (record [5] nonzero). The dword per vertex is masked to 8 bits
     (stride 4), 16 bits (stride 8) or kept whole. The raw values must include the required bone.
     They are optionally remapped through the 16-bit mask and prefix words. Each vertex is then
     transformed by matrix `(value & 0xFFF) + base`.

     Pass 1 with flags bit 2 (shader instruction offset 0x0AB8 onward) takes the raw values as meshlet dword 0 says:
     - bit 30 clear: the stream as above;
     - bits 30 and 29: the field (bits 17..28) for every vertex;
     - bit 30 alone: the byte or halfword (16-bit when the field is nonzero) at
       `(index << (field & 31)) + offset`, read from the dword at that address with bits 0..1
       cleared.
   - **A header dword 0** with bits 29 and 30 set (the index buffer's first dword in pass 0, the
     meshlet buffer's in pass 1). Its bits 17..28, optionally remapped, are the batch-wide bone. It
     must equal the required bone.
   - **The rigid bone** in record [10].
   - Otherwise no transform.

   Matrices are 3x4 rows at stride 48. Each component is `w + fma(z, pz, fma(y, py, x * px))`,
   with x * px a legacy multiply.
5. **Facing.** n = e2 x e1 with fused multiply-adds, normalised by a reciprocal square root and
   dotted with instance row 2. It is absolute under params bit 1, then saturated, and must exceed
   params dword 2.
6. **Volume.** Params bit 0 selects the test:
   - **Box** (bit 0 clear): the squared distance from the centroid to the instance box (rows 0..2
     with half extents, centre at +48) must not exceed the largest squared vertex distance from the
     centroid.
   - **Sphere** (bit 0 set): the seven-axis separating test of a triangle and the sphere at +64
     (radius at +76).

- **Batch record** t72, 52 bytes, group Z selects it:
  - +0: the triangle count.
  - +4: the bindless slot of the source.
    - Pass 0 reads it as a typed index buffer: elements 3t, 3t+1 and 3t+2.
    - Pass 1 reads it raw, with the meshlet decode in `TcSourceTriangle`.
  - +44: the draw slot.
- **Record** t73: dword 1 is the status stride.
- **Heap parameters** b5: see the release-clear table below.
- **Group state at the classification barrier**: the kept count; the signed max of the kept
  indices (-1 when none); the survivor bitmap, bit t at LDS byte `16 + ((t >> 3) & 0x1FFFFFFC)`
  with accesses past 32 KiB dropped.
- **Thread 0**:
  1. Clamp: `n = min(kept, 0x3FEE0)`.
  2. Size: 6n bytes, rounded up to the unit twice, gives `units`. The reservation is
     `units + headerUnits`.
  3. Reserve with compare-exchange on the allocator header dword. Refuse when the free count is
     below the reservation.
  4. On success, write the end header `{tag, 0xF0070000}`, then the start header
     `{tag, drawSlot * 20 + 8}`. `tag = 0x80000000 | (generation + 1) | units`.
  5. Lower u7 for page `(payload + size + headerBytes - heapBase) / pageBytes` when it is below
     the page count. A payload of `0xFFFFFFFF` counts as a refusal.
- **All threads**: for every kept t up to the max, one reservation per 64-lane wave and
  iteration in the LDS cursor. Then store the three source indices at elements
  `3 * (base + rank) + payload / 2` of u13, an R16_UINT view of the heap.
- **Thread 0**: write the DrawIndexed record u14 at `drawSlot * 20` as
  `{3n, 1, payload >> 1, 0, 0}`. After a refusal or with n = 0, that is `{0, 1, 0x7FFFFFFF, 0, 0}`.
  Then set the status dword u15 at `stride * drawSlot` to
  `(3n & 0x0FFFFFFF) | (old & 0x70000000) | 0x80000000`.

### TriangleCollection release clear and heap parameters

| Fact | Where | Mark |
|---|---|---|
| The count is the dword `[0x909A3DC]`, kept in `r14d` to the dispatch | `0x33671BC`, `0x3367505`, `0x33674DB` | verified |
| The list is the qword `[0x909A3E0]`, bound as `4 * count` bytes of stride 4 | `0x3367304` to `0x336732D` | verified |
| The dispatch is `(edi, 1, 1)` with `edi = (r14 + 63) >> 6` | `0x336752E` to `0x3367549` | verified |
| The list is made by `0x2018760` only (the one writer of the three globals) | xrefs of `0x909A3D8/DC/E0` | verified |
| It comes from frame ring 1: `0x4E333D0(4 * n, 4, 1, 1)` | `0x2018781` to `0x2018799` | verified (ring 1 by the earlier `r9d = 1` reading) |
| `[0x909A3D8]` is the slot count it took, `[0x909A3DC]` counts up to it | `0x20187B6`, `0x20187F8` to `0x2018815` | verified |
| The globals `0x909A3C8..0x909A3F4` are zeroed per update before both producers' inputs | `0x1DB896` to `0x1DB8BB` | verified |
| The frame function runs the clear, then the collector with the clear's answer | `0x9785C3` to `0x9785CC` | verified |
| The manager's buffer at `+0x48` is bound at the slot named at `+0x32` | `0x2495D2F` to `0x2495D4D` in `0x2495C30` | verified |
| That buffer is shader binding b5 | its dwords 2, 3, 4, 5, 6, 7, 9, 10 match the meanings the shader reads there | inferred: the slot's register is still not read |
| The 48 bytes are built once, at creation, from manager fields | `0x5CAC678` to `0x5CAC73A`, called at `0x15E9385` | verified |
| Manager at creation: unit `0x10`, header `8`, reserve `4`, `+0x14 = 0x80`, `+0 = 0x15E000` before `0x5EB2D70` | `0x15E9340` to `0x15E9376` | verified |
| After `0x5EB2D70`: `+0 = 0x15E3F0`, `+4 = 0x15E400`, `+0x18 = 1024` | its decompilation, computed by hand | inferred from the code, not seen in a run |
| The heap object is `+0x04` bytes with 2-byte elements | `0x5B54ADF`, `0x5B54B22` | verified |
| Nothing reaching the manager through `[0x909A418]` writes `+0x00..+0x18` after creation | xrefs of the global and the manager's functions `0x2495AE0..0x2496BC0` | verified for those functions |

With those fields the parameters are
`[0x15E3F0, 0x10, 0xF, 4, 1, 8, 0, 0x15E3F8, 0x80, 0x400, 0x579, 0]`.


### Scene and UI object provenance

| Engine edge | Finding |
|---|---|
| `+0x247937e`, `+0x2479392..+0x247940e` | Copies the slot count to `+0xa9437b4` and initializes four arrays of 0x80 bytes each. |
| `+0x5eb2590 → +0x5c8f990` | The UI arm runs first and has its own pool budget, 64 MiB or 82 MiB on the smaller-memory model. UI publication is at `+0x5eb26c8` (R15). |
| `+0x247ae58`, `+0x247aec3`, `+0x247af14` | Plain scene publication in R15, optional-view scene publication in R12, final scene join. Separate-view bit 7 at `+0xa94394c` is distinct from the two-plane and HDR decisions. |
| `+0x75e6fe0/4/8` | First scene descriptor width, height and format. The scene entry has texture at +8 and RTV at +0x20. The texture's backing is +0x20 and its +0x28 SRV pointer targets the embedded view at +0x50. |
| `+0x51d6fe0` | Called at `+0x22407eb` and `+0x2618113`. Stores the entry at context +0x12640. The clear at `+0x50a62a5` uses that entry. |
| `+0x25e60c0..+0x25e61c4` | Resolves the bindless index at `+0x25e60cf..+0x25e60e6`, stores the dword at stack +0x2c and passes its pointer and length 4 through `+0x52dd400 → +0x4f4210`. The destination buffer is at `+0x7658338`. Its exact final reader and fence are open. |
| `+0x248481c` | Returns a queue byte and 56-bit render token at stack +0x40. A later branch reuses the slot. The plane-record builder writes at `+0xcd74d3/+0xcd74d7`. |
| `+0x248d810`, `+0x248b570` | Mode reset releases at `+0x248d847/+0x248d881/+0x248d8a7` before rebuilding at `+0x248d94f`. Teardown reaches release via `+0x248b68a`, with resource drops at `+0x2483886/+0x2483896`. The entry release at `+0x47c8a0` can defer the texture in a pending list. |

### Exposure draw record witnesses

| Evidence | Finding |
|---|---|
| `+0x17be2a1..+0x17be2c5`, `+0x17bf405..+0x17bf438` | Outer frame indexes the pair at `+0x7b95760`. R9 is current, argument five is previous, argument six is current index. |
| `+0x25f3302..+0x25f33f9` | Coefficient UAV key `e9ad7a01`, primary luminance `+0x8767570` or fallback `+0x8767518`, keys `16880484` for luminance and `d5b8a0fd` for previous exposure. |
| `+0x25f3403..+0x25f344a`, `+0x1b9ef4d/+0x1b9efb6/+0x1b9f058` | Selects ordinal 22, 23 or 24. Exact draw capture matched 22. |
| `+0xa9e8d8/+0xa9e920/+0x378e5` | Copies b5 (96 bytes) and b6 (1392 bytes). Captured bytes were compared against the exact two bound constant buffers. |
| `+0xa9ed27 → +0x517acc0 → +0xbfa70` | Eight-byte POSITION0 stream, triangle strip, draw `(3,1,3,0)`. Gate `+0xbfed4` precedes common join `+0xbfede`. |
| `+0x1e214ea..+0x1e21553/+0x1e215a1` | Fullscreen vertices 3–5 are (0,0), (0,2), (2,0). Backing has all six vertices. |
| Bound graphics roots and archive stage IDs `1850ec4f96287a10`, `4ae5b0f75e230c91` | Root 1 dwords 0, 8, 16 are correction, luminance and previous exposure. Dword 24 is coefficient UAV, dwords 32 and 40 are b5/b6. |
| Pixel instruction offsets `0x370` and `0x378` | Coefficient stores are float4 elements 0 and 1 relative to one UAV. The pixel export writes current exposure (1×1 RGBA32_FLOAT). |
| `+0x25f34b3/+0x25f356b/+0x17bf4b9/+0x17c0662/+0x17c069e` | Transitions current and coefficient backing, then forwards current exposure and the view from `[image+0x9aa54d0]+0x28`. |

For a draw capture at the common join, the return addresses relative to its RSP are `+0x78=0xa9ed2c`, `+0xb8=0xa9e976`, `+0x128=0x1b9f05d`, `+0x1e8=0x25f344f`, and `+0x288=0x17bf43d`. Copies of the ordinal are at +0x210 and +0x158. The original caller's RSP is +0x290. A new invocation can reuse both the stack and command-list addresses.

### Screen-probe temporal resolve

The SGD5 effect indirect_diffuse_lighting assigns the following six CS objects to its IndirectDiffuseLighting technique. All indices except the encoded stage byte are zero-based. 

| Relative pass | Effect pass | Encoded CS byte | Database CS | Variant |
|---:|---:|---:|---:|---:|---|
| 53 | 69 | 70 | 486 | a911b49c |
| 54 | 70 | 71 | 487 | a911b49c, ReflectiveCaustics |
| 55 | 71 | 72 | 488 | 757be8ff |
| 56 | 72 | 73 | 489 | 757be8ff, ReflectiveCaustics |
| 57 | 73 | 74 | 490 | a1c765aa, CB |
| 58 | 74 | 75 | 491 | a1c765aa, CB and ReflectiveCaustics |

The engine iterates this stage before reading effects. At `0x2499877` the database loader calls its sixth stage reader, `0x249a300`. That reader allocates a pointer array of the declared CS count and visits every entry in order. It supplies the positioned stream, null memory base, record length, kind >= 67 and stored-hash flag 1 to `0x247cfb0`. All six have kind 50 and metadata mode 0 (bits 56 and 57 at metadata +8). On a fresh object the loader copies the metadata to object +0x48 and calls `0xf9f650`. Its ordinary branch acquires or creates the root at +0x118 and schedules `0x247fd00` or directly invokes `0x247fd30(object)`. The scheduled job holds the object at job +0x20. No simulation setting or dispatch dimension gates this loader loop. Runtime selection among the six at dispatch is a separate question.

### Stream backing and readback constructors

| Engine edge | Reconstructed data flow |
|---|---|
| `+0x36b6e0 → +0x1d40f90` | Readback-oriented object initializer assembles flags OR `0x88`, then calls `+0x1adc2c0` and callback `+0x236ee70 → +0x6ebaa0`. Active TLS resolves handles from object +0, +8, +16 into +0x58, +0x60, +0x68. The first CPU dereference has not been paired for each producer. |
| `+0x19f4df0 → +0x5c4ceb0 → +0x1e6c110` | Virtual extent is four times physical budget. Allocation granularity 64 KiB, short counts rejected, optional alias. Shifted page IDs and free-list indices are packed in 21-bit fields, three per qword. |
| `+0x2592c50 → +0x2593560 → +0x2a8ca50` | Stream request carries asset u32, destination, byte-record pointer and fourth pointer-sized value. Slots are claimed atomically. Scratch originates at `+0x57d7674`. `+0x2a8c880` sends the occupied 128 KiB slot and length to `+0x28c9730`, then carries slot identity through the completion gate and consumer ring. |
| `+0x5c5ff00 → +0x1e86440`, `+0x248b570 → +0x2473090` | Five extents are reserved and mapped. Teardown unmaps four named ranges, frees their pages and drops a buffer. Fifth-range lifetime remains open. |
| `+0x4ec54f0 → +0x6dc20` | Backing byte count derives from source dword +8 and low 12 bits at +0xc. Buffer stores CPU address at +0x18, resource at +0x20, derived GPU address at +0x38. |
| `+0x325090/+0x34beb0/+0x131a270 → +0x193de10` | Branches on descriptor flags at decimal +14, +16, +68, supports supplied backing, writes resource at +0x20. Both this and `+0x6dc20` check stream-range membership and derive the GPU alias by adding the corresponding offset to the GPU base. |
| `+0x56f7f50 → +0x56f7fc0` | Ensure-resource path does nothing if object +0x20 already holds one. Description built by `+0xc4b010` from object fields. |
| `+0x514f910/+0x5151c10 → +0x5151c90` | Texture offset depends on the layout object at +0x38. The full texture classification and constructor-to-consumer chains remain open. |
