# Chunk 30 — toolkit and PSR console sinks

Nine functions: eight SDK/toolkit internals and one command-context synchronization helper. All observations are from static code; a patched instruction does not establish a successful native execution.

## Toolkit

- `08F25010` appends 8-byte UC register/value pairs to a DCB indirect patch. DCB/allocator are `+0/+8`, current patch/backing `+0x30/+0x38`, remaining/minimum/capacity `+0x48/+0x4C/+0x58`. The slow allocator invokes its `+0x20` callback when space is short. The only caller is `08534F70`, from engine copy `0026A900` and Phase 43 job `06459850`. Copy has 40 distinct direct caller functions in the query, so stop at the copy primitive rather than walk the terrain/upload/postfx families. The phase job is referenced at `06459790` by its draw-list builder.
- `08F26700` already receives an encoded console image view. MaterializeColorTargetClear and the separate clearTexture helper converge here, but the two materializer callsite hooks do not cover the six clearTexture calls from the same two enclosing routines. `03149700` makes a temporary descriptor, merges packed fields from its second argument at `+4/+0x5C`, and calls the toolkit kernel selector; take the native input before that encoding. Both enclosing routines have high caller fan-in. Reuse typed image lookup and clear kernels, not the SDK kernel table.

## PSR

- `063F4480` has engine geometry source/backing selection and walks 16-byte pending build entries (source qword `+0`, discriminator byte `+8`); it is upstream of the prepared PSR batch ABI. `063F5873` and `063F58CC` call vslot `+0x2E8`. Known wrapper RELAs are `0A3DC5B0` (ACB, `0286E8C0`) and `0A3DC8D0` (DCB, `08553540`). Wrappers dereference object `+8`, then select context `+0x121B0`/`+0x12610`; when `0E7C2180==1` they record a sync pair before their batch tail jump. `08F25170` is the ACB helper for that pair.
- `08F36F90` and `08F3AC10` are DCB/ACB counterparts, not mutually exclusive Trinity/classic engines. Both have classic and Trinity empty-BVH assertion paths and prepare output headers, workspaces, kernel work, and synchronization. Preserve existing labels; add backend clarification. BLAS dispatch converges through `08F58810` (DCB) and `0853A360` (ACB), with static xref `0853A652` confirming the otherwise unlisted caller of `08F5BCA0`.
- `08F2FA00` and `08F30930` are `fake_cb_t` replay engines. Relative to the selected stream subrecord, `+8` is the end and `+0x18` the read cursor. Opcode is the low five bits; ACB path 0 dispatches directly, 1 consumes an indirect argument address, 2/3 write data with different final flags, 11 terminates. Counter waits coalesce and lower to event/acquire; assertion strings constrain wait-sequence compatibility. Do not equate packet flags with Vulkan barriers.
- The capture twins bind two packed buffer views, track eight cached SH dwords at `+0x14` with dirty byte `+0x54`, bind catalog shader 0, and can dispatch `(1,1,1)`. Their external request/consumer and whether native capture needs a separate owner are unknown. Do not claim this is specifically a CPU readback.
- This census finds 33 interior patches total: 1 ACB sync event, 6 ACB replay calls, and 26 ACB TLAS calls. They are raw ACB hooks, not an engine AS owner. The opt-in `attach_ps5_rt_build_seam.py` instrumenter observes `0286E940`/`08536DA0` and replays stock; the separate scene-hook installer is also observation. Neither establishes the build cut. The existing typed Vulkan recorder in `sv-rt/startup_rt_scene.rs` is the intended reuse point, with engine geometry/instance extraction, build/update selection, queue dependencies, publication to trace, and scratch/AS retirement still to be verified end to end.

## Remaining questions

- Recover the exact pre-encode `03149700` argument and subresource/failure contract and the unclaimed Phase 43 draw inputs before adding admissions.
- Prove engine scene identity, transient geometry and instance input lifetimes, and the publish/trace dependencies across the two wrapper paths. Resolve PSR memory-capture consumers before deciding whether any native capture output is required.
