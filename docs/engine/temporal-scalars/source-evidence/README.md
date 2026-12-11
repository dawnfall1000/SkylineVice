# Temporal scalar-buffer source joins

## Authority and result

Diagnostic-only supplement to `temporal_access_evidence` (0764a16e), not a renderer implementation or runtime acceptance. Original retail ELF SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`; addresses below are ELF VAs. `collect.py` hashes the actual ELF and completely decodes the eight named function spans. Pooled canonical IDA queries are retained in `pool-xrefs.txt` / `pool-producers.txt`; no canonical database writes.

**The missing pair is real and mandatory in every emitted main variant.**

* `USER[2]+0` is class0/TableA semantic **314B8C17**, not the temporal A208 record. Its original source is the selected 0x120-byte frame/camera projection row at `0C036140 + 0x120*i`. Both resolve kernels actually read `[0,0x34)` (13 words).
* `USER[2][0x290]+0` is class3/P semantic **07487391**. Its original source is the selected camera's 0x1E0-byte projection/ambient record. Both kernels read `[0x160,0x1E0)` (two complete 4x4 matrices; 32 words).
* Main A208 remains the separate pointer `USER[2][0x298]+0`, semantic **E4EBDC92**.

`emitted-required-buffers.tsv` is extracted from the **actual** 44-module emission receipt at 4de2ce67, not from side-table declarations: 206 buffer bindings, 16 unique (stage,path) pairs. All20 main2640 variants and all20 main2646 variants require both missing buffers, even when entity/optional history is disabled. `buffer-joins.tsv` maps every unique path including common USER0+40/+70/+60. Actual buffer-read instruction counts are in the emitted table (not byte lengths). Variant-dependent binding numbers must come from the selected program's remap, never be hardcoded.

The later91750afe/7069f634 corrections change sampled view proof policy and transform identity to v3, not these CPU source identities. These are historical **v1 actual emission** receipts, not newly executed v3 lowering/validation. The consumer must still use its actual final selected `required_bindings()` and match every buffer by full ResourcePath, including user_sgpr. No claim that all v3 modules were emitted here.

## TableA314B8C17: original producer and source selection

1. `065474B7..065474CA` resolves class0 hash314B8C17 and publishes ID at `0C036A9E`; full-FXDB startup repeats the lookup/store at0654E18F..0654E1AC. `sv-frame/startup_standard_rdp.rs:103` replays the *ID*, not buffer contents. Mounted IDs such as0479 are historical registration results, never fixed API constants.
2. `0318D395` reads that u16 ID. Dirty bit11 admits the binder. For nonzero semantic and a real original context, `0318D3B2..D3CC` computes `base + 0x120*r12d`, `0318D3CF` releases the prior slot reference, `D3DC` publishes the source pointer, `D3E1` publishes length0x120, `D3EC..D3F1` sets class0 dirty. The chosen index is the earlier captured selector sum (do not substitute the later fresh read used to clear the dirty bit). Primary/secondary binders065492A0/0654ABE0 contain the same logical source join, with independent native recording destinations.
3. Source index `i = zero_extend_u8(guestTLS[-0x144]) + zero_extend_u8(guestTLS[-0x3F8])`; original source rows are static CPU storage, **not** shader addresses or GPU-produced data. The selector sum chooses a row; it does not choose temporal history parity, scheduler+58/+5C, exposure j, or the camera object's P pool index. Preserve these separate identities.
4. Initializer0652AB20 clears the consumed first0x60 bytes of every row. Row0 stores at0652BB49/51/59 cover `[0,0x60)`. Later 32-byte zero stores overlap other ranges; **do not infer the entire0x120 is continuously zero-initialized** (e.g. +60..64 is outside those first three writes). There is no need to read these tails for the temporal scalar adapter.
5. The live numerical writer is `ActivateCameraForRendererWorker00136AE0`. With nonnull C, requested activation (SIL!=0), and callback cell[0E3D03E0] nonzero (00136B97), it computes and stores row `[0,0x34)` at00136D27 (16B),00136E67 (32B),00136E6E (4B). Initialization is therefore complete for the **actual shader footprint**, independently of unused row tails. Subsequent camera-projection callback0654C590 writes +54/+58/+5C, extent helper00937800 writes +44..54, and033F70A0 writes later fields; these are not the producer of the consumed13-word prefix. No renderer body may be called just to recover the numerical prefix.
6. A zero semantic causes stock to skip publication; an unchanged/clean binding preserves its previous value. Callback absence skips these numerical writes. An uninitialized native publisher is **absence**, not permission to upload a zero row. An existing zero prefix is legitimate only with its actual original initialization/source publication, not because zero makes the shader run. Source update dirties bit11: selector[-3F8]==1 marks three lane rows, otherwise00137EE9 broadcasts across15 mask entries. The binder clears bit11 at0318D43C even on its semantic-zero/null-context skip branch; dirty consumption is not proof of a publication. Keep the CPU source event and native binding publication distinct.

### Exact prefix numerical recipe (implementation-ready)

Inputs are selected CPU camera C, captured coherently at the native activation event; all arithmetic below is binary32. The source `C[0..0x6D0]` snapshot used by existing MainView is **too short**: this prefix also reads fields through `C+0x714`.

* `n = f32[C+6D0]`, `f = f32[C+6D4]`; mode is `u8[C+714]` (not716).
* If mode==1: `q = f/(f-n)`; `sx=f32[C+6F0]`, `sy=f32[C+6F4]`; first float4 is `(sx,sy,(-n)*q,-q)`. Negations are sign-bit XOR; multiplication is a separate MUL, not a fused subtraction.
* Otherwise: `sx=(f32[C+554]-f32[C+550])*0.5`; `sy=(f32[C+558]-f32[C+55C])*0.5`; first float4 is `(sx,sy,n,f-n)` (`00137A60..A87` rejoins00136C3C and executes00136C7E).
* `u=(f32[C+708]+f32[C+6F8])*sx`, `v=(f32[C+70C]+f32[C+6FC])*sy` (ADD then MUL).
* `x=(u*f32[C+C0] + v*f32[C+D0]) - f32[C+E0]`: two separate MULs, horizontal ADD, then SUB; **not FMA**.
* `y=fma(v,f32[C+D4],u*f32[C+C4]) - f32[C+E4]`.
* `z=fma(v,f32[C+D8],u*f32[C+C8]) - f32[C+E8]`.
* Append these nine words after the firstfloat4: `C[C0]*sx, C[D0]*sy, x, C[C4]*sx, C[D4]*sy, y, C[C8]*sx, C[D8]*sy, z`.

The original shuffle/store sequence is00136E10..E6E. No row offset, scalar, sign or packed descriptor is guessed. Do not quantize or normalize these floating-point values; preserve NaN/sign behavior and operation order. A recorder-private52B binding can carry this **proven footprint**; do not install a shortened replacement as a shared288B semantic source for other shaders.

## P07487391: existing native numerical owner

Original `01969FC0` constructs all480 bytes before copying them to `0E3D0920 + 0x1E0*cameraIndex`, and publishes class3 pointer/length0x1E0 at0196ACC9/0196ACD1. `00136AE0` has the equivalent copy/publication at001379xx (pointer0013799D, length001379A5). A dirty comparison can leave the prior bound publication resident; current CPU camera bytes alone do not prove which native slot is bound.

The complete original P layout is independently described by `docs/engine/native-renderer-spec/S2b/spec.md:41-54`. Its exact native implementation **already exists for C+716==1** on coherent7cefa165:

* `native_mainview::camera::CameraSnapshot::span()` selects `C+240..410`.
* `camera::transform_and_projection(&snapshot)` calls `startup_output::camera_constant_blocks` and returns T128/P480.
* P[160..1A0] = matrix product of C[280..2C0] by C[2C0..300]. P[1A0..1E0] = C[380..3C0] by C[3C0..400]. Row0 accumulation order0,2,1,3; other rows1,3,0,2; initial MUL followed by three FMAs. The producer fully writes those128 bytes; no console descriptor encoding is present.
* `CameraPublisher::publish_tp` publishes P through `publish_transient(... Route::GraphicsOnly, ids.p, p)`, retains exact bytes+generation, and checks the current class3 slot generation before reusing it. `native_mainview::job::Run::activate_camera` calls this from a coherent CameraSnapshot.

The two producer gates are independent. In original00136AE0, P's direct publication path requires requested activation, nonnull original primary recording context, and **C+716==1** (00136B91→0013741A). It does not require the callback cell. C+716!=1 calls040A7040 at00139084 and bypasses this P publication;01969FC0 likewise takes0196AFD4→0196B00E. That alternate producer is **not** authorized by the native P480 recipe here. Without an already-proved effective prior P lease, native consumption on that alternate route must refuse rather than pretend the ordinary packer implements it. This is separate from row-prefix projection mode **C+714**, whose two numerical arms are both closed above.

Normal resolve consumes the **primary** logical binding state even though its selected stage is compute: original062EAEB9 loads R12 from guestTLS[-28], and062EC638 passes that same R12 to dispatch0920B80 at062EC649. Therefore the P source is the corresponding primary/gfx class3 publication; `Route::GraphicsOnly` is not itself a missing asynchronous-compute publication. Do not select guestTLS[-3F0]'s independent state merely because a stage is CS. The normal-frame context is replaced natively, not instantiated or checked for nonzero.

The native effect's class3 semantic must be resolved from **the current mounted readiness** (hash07487391), not copied from the old cold cell. Capture the effective P bound for the selected recording/lane using the existing Bound::Transient/TransientConst+FrameRing leases. A borrowed raw VkBuffer, global guest pool pointer, or recomputation for a different/current camera cannot replace that publication. Descriptor base remains P offset0 so original reads160/1A0 work unchanged; alternatively a shader offset adapter requires a separately pinned transformation (none proposed).

## Current integration gap and required adapter

The coherent owner snapshots in `native-camera.source.rs.txt`, `native-job.source.rs.txt`, and `native-camera-packer.source.rs.txt` are sealed Git blobs, not claims about main47c2cad8 or another worker's uncommitted work. Current `CameraSnapshot` stops at6D0; `Run::activate_camera` publishes only T/P/K and does **not** reproduce the13-word TableA prefix. The old `RegularProjectionParameters.bytes[0x120]` capture exists for a restricted ordinary stock row0 route; it is not a general native owner, carries no GPU lease and cannot justify native-job updates that never ran the original activation. `startup_standard_rdp` supplies semantic readiness only.

A concrete implementation prerequisite is required (tracked card in HANDOFF.md): add the missing **numerical source publication and leased bridge**, not an arbitrary `source_fields` vector. It must:

* Capture C and selector sum under producer admission at native activation; extend only the needed CPU snapshot/capture through714. TableA update is gated by nonnull C, SIL!=0 and callback[0E3D03E0]!=0, NOT by C+716 nor a nonnull original renderer context. P publication has a separate logical activation gate and mode716==1 contract. Produce the13-word prefix at its own source event; retain its last publication when that original gate says no update. Keep a distinct logical source publication per selected row, with source-event serial and camera identity.
* Reuse existing P owner/last binding. Associate both publications with actual view/camera selection, mounted semantic/readiness generation, device epoch and recording/segment. Reject an inconsistent effective binding snapshot or a withdrawn/reused mount. The two last-binder source cameras/event serials may intentionally differ when just one original producer updates; do not impose equality that stock does not require. Source generation is not just frame number and is not a fixed `OnceLock` semantic ID.
* Export an explicit typed pair (row prefix lease + P lease) with byte ranges and initialization proof, or a typed adapter returning the recorder's two BufferRefs. Exactly USER2+0 and USER2[290] are owned by this adapter; no class/offset wildcard fallback and no generic user0 handler. P descriptor covers at least1E0 bytes; row private descriptor at least34. Retain the immutable CPU source and upload slice contents through every descriptor/recording/GPU completion that uses them.
* Do not republish a short row into the shared class0 slot for other users. Do not add a renderer-context mirror, fake guest row, zero/magic buffer, stock renderer invocation, guessed matrix, or title-derived GPU address.
* Reuse FrameRing/page contents lifetime; last-binder slices must pin contents after GPU retirement too, until no persistent binding can reuse them. Failed recording releases unsubmitted new references, preserving already accepted prefix leases. Reload/resize/owner replacement withdraws future admission without freeing outstanding submissions.
* Preserve missing-source refusal before dispatch. The parent remains responsible for selected final manifests, common paths **with user_sgpr==0**, exact initialized byte ranges, barriers/accepted segments, and conversion to its existing ResourceOwner/BufferRef types.

No adapter implementation or normal-resolve acceptance is claimed by this diagnostic task.

## Reproduction and limits

From this worktree run `python <this-dir>/collect.py` and `python <this-dir>/collect_contracts.py` for offline byte decode/receipt extraction. Neither executes tests, GPU code, a title, an installer or a build. `elf-spans.json` seals original ranges; `receipt.json` seals canonical source/receipt blobs. No stage declarations are treated as actual access unless the actual-emission receipt includes them.

`buffer-joins.tsv` includes common6E8725E4 at +5F0. Original013261BF writes exactly4B through mapped pointer[C036978]+5F0. When byte[0BF0E388]==1, EBX comes from u32[0BF0E3F0+0x4C*s], with s=i32[0E6B6F90+58] unless guestTLS[-F0]&26!=0, then+5C (013260BB..60EB). False gate takes01326B70 xorEBX and still reaches the store: a legitimate original CPU zero arm, not a native dummy-buffer fallback. The selected rotating child mapping/publication at0131FD92..FDE9 and its existing native buffer generation must agree with this writer receipt. Root creation or a borrowed descriptor is insufficient; no claim that the entire0x800 is initialized. Missing common source stays a required refusal, not an optional dispatch.
