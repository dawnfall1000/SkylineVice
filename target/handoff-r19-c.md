# Round 19 fix C: packed scene companion readers and colour-target table consumers

Branch `restructure/r19-c` (worktree `D:/SkylineVice-wt/r19-c`, from `restructure/r19-a` a7e9c89). IDA: private headless copy of `retail.i64` (scripts and outputs `scratch/ida-ro/r19-c/q1..q8`, db deleted); canonical untouched. No boot.

## 1. Correction to fix A: null backing is not safe
Fix A published the primary with `+8 == null` and said every backing reader takes a stock null branch. The colour-target table walk disproves that. `PrepareSelectedRenderTargets` (`01989580`, per selected colour slot) does `v22 = [view+8]` and tests `[v22+0x5C] >= 0x400` / `[v22+0x5A] & 0x3FFFFF0` with no null test (only the bookkeeping call is gated on `v22 &&`). `227890` (`2278A2`) does `[[companion+8]+0x12]` unguarded. `sub_11EBD40` slot 0 reads `[[rec+8]+0x38/+0x3A]`. A zero stand-in is also wrong for `931DF9` (`mov rcx,[backing+0x28]`): the null branch (`932406`) stores a **null sampled slot**, which the draw owner refuses (`null slot read by the lowered program`).
So the packed scene now follows the texfamily shape the other primitive owners use: real CPU objects, console metadata null, native resource keyed by object address.

## 2. Companion readers (task a)
| site | reads | class |
|---|---|---|
| `92FE51` (PE `0093FE51`), `9304D9` (PE `009404D9`) | **no field**: `rcx = companion` then `cmp/mov [ctx+idx*8+0x39C0], rcx` + dirty bit (`[r15+7Ah]` semantic word) | CPU-only pointer copy; consumers are the ctx+0x39C0 slot readers (DRAW-AUTO/INDEXED, COPY via `read_view`) |
| `2278A2` (`sub_227890`) | `[comp+8]` -> `[backing+0x12]` (no null test); `+0x12/+0x16` only if registry id valid | needs a real backing; id 0 skips |
| `423757A`, `42375CA` | stock constructor (`ConstructTextureViewOfExistingBacking`, `01BC9780`), skipped by the A thunk | n/a |
| `64E6D05` | retire cut from A | native |
Both guards removed from `attach_ps5_arena.py` (PE `0093FE51`, `009404D9`). Full installer run on `ps5-boot-current/retail.exe`: both sites original bytes (`488b0d..`), as are the four sites A freed.
Serving: slot value is the companion record; `startup_packed_scene_reader::resolve(companion, Descriptor)` -> R16_UINT storage view (STORAGE usage) of the same image; the draw owner picks `STORAGE_IMAGE` from the pass table.

## 3. Colour-target table `ctx+0x124D0` (task b)
Entries enter via `0644E7A5` / `0644EC91` (`[r12|r13, primary]` -> `sub_11EBD40(ctx, 2, arr, 1)`, packed record = slot 1). Scan: 76 functions touch `124D0..12510/1251C` (q4), 125 colour-view loads (q5), plus decompiles of the heavy ones (q7). Direct callers of `sub_11EBD40`: 159, all generic; none re-derive the packed record.
| consumer | reads from the view | class |
|---|---|---|
| `sub_11EBD40` (bind) | `+0x13` -> `ctx+74400+i`; pointer cached at `74960+8i`; slot-0 only: `[+8]+0x38/+0x3A`, `+0x12 >>1 &0xF`, `[+8]+0x41` | CPU; packed is slot 1 so the backing is read only if it ever becomes slot 0 (now safe) |
| `sub_11DA9C0`, `11E3B20`, `120FF40`, `3256CB0`, `6462240` | `+0x12` (mip nibble) | CPU (`1`) |
| `11ED730`, `229C80`, `11EB9D0` (reset/depth) | none (zero / pointer) | CPU |
| `22EDE80` (default clear draw) | `+0x13` | CPU |
| `3855208`, `3855238` (`RenderFrameWithTemporalReconstruction`) | `+0x13` | CPU |
| ~100 other loads in ~60 functions (`11D89B0`, `11DB0C0`, `2609760`, `3837D00`, `62Bxxxx`, ...) | pointer identity only (`cmp`/copy) | CPU |
| `1989580` PrepareSelectedRenderTargets | `+0x18/+0x1C`; **`[+8]` backing** `+0x5A/+0x5C/+0x12/+0x10/+0x0E/+0x3F/+0x42/+0x43` | **needs backing**; console fast-clear arms skip on zero metadata; SELECT choke records first-use clear |
| `22EDB90` ClearRetailBoundRenderTargets | `+0x18/+0x1C` | CPU |
| `129BB0` FlushRetailPendingDrawState (`12A4C8`/`12A4D5`) | `+0x12`, `+0x18/+0x1C`, body `+0x20`; registry id of `[+8]` | **needs native**: RT-EMIT choke (`emit_target`) returns NATIVE, register list skipped |
| draw/copy emitters (`0006E830`, `0008DF30`, `0026A900`) via ctx slot tables | slot value = `[backing+0x28]` (sampled) or companion | **needs native**: `read_view` -> shared probe |
Not walked in depth: the AVX array-base loops (`lea rax,[ctx+124D0h]` at `12A680`, `1989580` `1159`, `11ED730`, `22A658`) were classified from decompile as pointer compare/zeroing; the long tail of identity-only users was classified by the 70-instruction linear scan, not by hand.

## 4. Change
- `sv-frame/startup_scene_registry.rs`: `PackedSceneBacking` (0x80: texfamily backing + inline sampled view, vtable `0A398C50`, usage flags, desc copies at `+0x38/+0x3E`, `+0x28`->inline sampled view `+0x60`, `+0x12` id 0, `+0x5A/+0x5C` 0), `PackedSceneRecord` primary (aux colour view, vtable `0A398CF8`, `+0x12`=1, `+0x13`=0x56, `+0x18/+0x1C` whole-resource all-ones as `BuildAuxiliaryColorTargetView` initialises and `view_bits` returns for 1 mip/1 layer), companion record (vtable `0A295F50`), `PackedVtables::from_image` (PE base + 0x10000 + ELF), `PublishedPackedScene.target: Arc<PackedSceneTarget>`, `lookup_packed` (identity only, no guest read), `PACKED_RETIRED` (retire leaks the small CPU objects and records identities so stale table entries error instead of reading freed memory), `publication = [primary, companion record]` (was the Vulkan view address).
- `sv-frame/startup_scene_retire.rs`: retire no longer needs an exclusive target; outstanding recording leases keep the Vulkan objects alive through the `Arc`.
- `sv-vkcore/startup_targets.rs`: `PackedSceneTarget` adds `TRANSFER_DST` (the engine's white creation clear is recorded by `prepare_attachment`, which refuses a clear without it) plus `image_usage()`, `storage_format()`.
- `arena-host/prim/startup_packed_scene_reader.rs` (new) + `startup_sched_reader_hooks.rs`: first arm of the early resolver, by identity: primary+Body -> Color attachment (A1R5G5B5, clear white when flags&0x60), sampled view+Descriptor -> Sampled, companion+Descriptor -> R16_UINT storage view; wrong field or retired identity -> error, never stock. This is the single shared choke for SELECT, RT-EMIT, `current_targets`/`begin_rendering`, `read_view` and COPY (through `backing+0x28`).
- `startup_output.rs`: passes the title image base for the vtables.
- `attach_ps5_arena.py`: removed the two companion guards.
No new thunks: all consumers reach the existing chokes. No owner-qualified guard was needed, because the consumers resolve rather than trap.

## 5. Fixtures (passing)
- `cargo test -p sv-frame --lib -- packed_ scene_retire`: 4 passed. `cpu_objects_serve_every_walked_reader` replays over the bytes: `+0x13` (2F318EF, 11EBD40, 4237595, 22EDEBB, 3855208), backing non-null at every `+8` reader, 1989580 console arms (`+0x5C<0x400`, `+0x5A&0x3FFFFF0==0`), registry-id gate (`u16(id)-1` not `< word_E7BBC50` for id 0; 1989580, 227890, 36B3F42, 36B6450), 11EBD40 slot-0 extent/mip/sample byte, `931DF9` sampled view, range bits, null console body, vtables, 4237595 set test, 644E7A5 count. `packed_scene_publishes_and_serves_stock_readers_rtx` (real RTX 5080): publication, three identity lookups, usage/format, retire with an outstanding lease, identities `Retired` afterwards.
- `cargo test -p skylinevice-arena-host --lib -- reader startup_packed`: 17 passed, including `packed_scene_resolves_through_the_shared_choke_rtx`: primary Body/Descriptor, sampled, companion, unknown, `resolve_attachment`, `resolve_binding`, `current_targets` over a fabricated `ctx+0x124D0/+0x1251C` (slot 1 = primary), `emit_target(RT_COLOR) == NATIVE`, retire with outstanding leases, stale identity error.
- `attach_ps5_arena.py` on `ps5-boot-current/retail.exe`: PE `0093FE51`, `009404D9`, `00941DBF`, `02F418E5`, `02F41979`, `036C3F34` unchanged bytes.

## Lock audit
- `PACKED_SCENE` (leaf) and `PACKED_RETIRED`: `retire` takes PACKED_RETIRED while PACKED_SCENE is held (order PACKED_SCENE -> PACKED_RETIRED); `lookup_packed` takes them one after the other, never nested. The choke `STATE` lock is never held around `probe` (select/emit call `probe` first, then `with_state`); the resolver takes only PACKED_SCENE. Dropping the last lease (chokes `retire_image`, under STATE) drops Vulkan objects only; it takes no registry lock. Bridge unchanged: Vulkan creation before PACKED_SCENE, no engine call under it.

## Risks / not done
1. Evidence limits in the CPU objects (all inferred, none read by a walked reader): backing `+0x08` element count (linear texel count, texfamily convention), `+0x0C` bpe 2, `+0x10` 2432, refcount `+0x46` = 3, companion record type word `0x0241` and range fields (copied from the inline sampled view). `+0x0E` = usage 0xA8 (`& 0x60` = creation clear). Check them if a boot reads other fields.
2. Chokes' `STATE.targets` keeps a Color binding lease per (image, ctx) until the next emit or `retire_image`, so the Vulkan target outlives the title retire by that margin. A later pass rebinding the slot releases it.
3. Rendering: the target is created, resolvable and clear-initialised on first attachment use, but the tinted-shadow passes (`PackedSceneTarget` storage shader, RGB-only write mask, packed sampling precision) are not lowered; first draw that binds the companion as a storage descriptor will go through `read_view`/`draws` and may stop on a pipeline-table gap there.
4. The retire cut at `064E6D05` still skips the stock virtual destructor and `sub_3A4CA0` on the primary (CPU objects are Rust-owned and leaked on retire). Stock `+0x46` refcount decrements on the backing are also skipped.
5. IDA names suggested (canonical read-only, not written): `0BF1A400`/`0BF1A408` cells -> `PackedSceneRecord`; backing type with `+0x28` = inline sampled view; `931DF9` sampled-slot copy; `2278A2` companion bookkeeping read.
6. Not booted.
