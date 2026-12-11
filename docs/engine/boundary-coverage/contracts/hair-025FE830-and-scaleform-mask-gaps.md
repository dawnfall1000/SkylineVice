# Hair `025FE830` and Scaleform mask push/pop — open-question contracts

Answers cards t_a56f603b (hair 06F684C0 producer region) and t_87ff38de (Scaleform mask trio). Read-only research: ELF `_decomp/ps5-retail/eboot.elf` (VA, PE RVA = VA+0x10000), `target/pseudoc`, `llvm-objdump`, `target/rdecomp/agc-callsites.tsv`, integ sources. [R] = read from bytes/pseudo-C this session; [I] = inference; [U] = not provable from the in-tree data, with the exact missing item named.

---

## Part A — `025FE830` (hair, stage selection 06F6E950 -> 06F6EB6C)

### A1 Verdict

**`025FE830` is CPU-only everywhere except ONE arm; that arm is console-command emission through the renderer context and must be skipped when the context is null. Every other path is stock-safe. Do not lower the helper, do not cut the hair region around its two call sites; keep both calls stock and add one null-context skip inside the helper.**

Signature [R]: `025FE830(rdi=ctx, rsi=&vec4a, rdx=&vec4b)`. Both hair callers pass `rdi=[fs:0]-0x28` (the renderer context, null on PC). Callee-saved `rbx,r12-r15` are preserved by its prologue (`025FE830..25FE83C`, `lea rsp,[rbp-0x28]` epilogue); nothing caller-saved is live across either call (see A4).

### A2 What it does [R]

1. Entry: `[A3E9CD8]`/`[A3E9CD0]` are weak debug cells (`call 0x0` thunks, taken only when the cell is nonnull; null in retail PC runs). 44 such `call 0x0` sites total, all behind `cmp [weak],0`.
2. `t=[fs:-0x144]`, `s=[fs:-0x3F8]`. Test `byte [E63A7E0 + t + s] == 1` at **`025FE88B`**.
   * **== 1 -> "dirty arm" at `025FEAEB..025FEC01`** (below), then rejoin `025FE895`.
   * else straight to `025FE895`.
3. `025FE895..` (always runs): copy `*rsi` (8B), `[rsi+8]`, `*rdx`, `[rdx+8]` to TLS scratch `fs:[-0xA38/-0xA30/-0xA28]` (CPU TLS); `r12d=[rsi+0xC]`, `r15d=[rdx+0xC]`; if `[E639FB8] != B6ABD0` tail-jumps `B6ABD0(r12d,r15d,r14d,ecx)` (`025FEDC9..25FEDE0`).
4. Otherwise it writes the four dwords (`r11`/`r13`=`[rsi+0xC]`,`[rdx+0xC]`,`[rsi+8]`,`[rdx+8]`) into `RetailFrameBitZeroConstantSource[...]` (global CPU array, row base `+0x20*(4*s+...)`, stride 0x20, up to 175/32 rows in the t=0 loop) and ORs `1` into `RetailFrameDirtyPhaseMasks` (`0C036A00..`, three byte rows `+0/+0x14/+0x28`, indexed `t+s`, plus `|= 0x10000000000` into `[ctx+0x20]` and `[[fs:-0x3F0]+0x20]` **only when that pointer is nonnull**: `25FE921..25FE92F`, `25FE948..25FE952`, and the `fs:-40` arms in the loop `v42` guards). All these ctx stores are null-gated [R: `test rax,rax / je`].
   `B6ABD0` (the tail target) has the same shape and no `ctx+0x12xxx` accesses; its `fs:-40` writes are the same null-gated ORs [R].
5. This is the **CPU producer of the per-frame hair/constants rows** that `skylinevice_boundary_flush_frame_constants` (bc-constants-handoff) later publishes; contracts/t_6ed9425a.md:45-50 identifies the writer of the flag (`byte[E63A7E0+t+s]=1`) and calls `025FE830` its reader. Confirmed.

### A3 The only console arm: `025FEAEB..025FEC01` [R]

Entered only when `E63A7E0[t+s]==1`. It:
```
25FEB2B  mov byte [rbx+rax],0            ; CPU: clears the dirty flag   (KEEP)
25FEB2F  movzx eax,word [E63A808]        ; slot id (set once at 01BC4120: LookupClassedFxdbSemanticId(1675000319))
25FEB36  test rax,rax / je 25FE895       ; zero slot -> no ctx use, rejoin
25FEB3F..25FEBA6                          ; console: ctx[0x40+8*i]=ctx+0x1E840+32*i ; [slotrec+0x18] = 16B buffer descriptor
                                          ;   {lo32(E639D48), hi16|0x300000, (E639E04*0xAAAAAAAB)>>37 = size/0x30, 0x5204} ; ctx[0x20] |= 1<<(slot&3)
25FEBAA..25FEBF5                          ; console: ctx[0xE780+8*i] release-list: dec legacy-segment refcount; at zero push to ctx+0x12180/0x12188
                                          ;   -> 02600270(ctx) reads ctx[0x12118]; WaitRendererWorkerSemaphoreOnce(01315870); RolloverRendererCommandContext(011F7180)
25FEBEA..25FEC01                          ; ctx[0xE780+8*i]=0, ctx[0x6200+2*i]=0 ; jmp 25FE895
```
* First unguarded ctx deref with null ctx: `25FEB6E mov [rdi+8*r15+0x40],r9` (rdi=ctx), reached whenever `E63A808 != 0`. Flag (`E63A7E0`) is set by the hair producer, so on PC this AV is guaranteed on the first hair frame.
* Depth-3 console reach [R]: `011F7180` Rollover issues `sceAgcCbReleaseMem/DcbJump/CbNop/DcbRewind/DcbCondExec/JumpPatchSetTarget_0300` (agc-callsites.tsv rows `011F7320..011F7BA7`); `01315870`, `02600270` are ctx/semaphore helpers. No AGC/driver import is reached outside this arm.
* The descriptor it publishes is the **hair key-bank buffer** (`qword E639D48` address, `dword E639E04`/0x30 = record count; `064D2A90` stores `E639E04`). On PC the consumer is the native hair compute item, not the console slot, so nothing consumes the slot record.

### A4 Implementable spec (card t_a56f603b)

1. **Do not lower `025FE830`; keep both call sites stock.** Sites: `06F6EC67` (`rdi=[fs:-0x28]`, `rsi=rdx=[r13+r15+0x18]` via `lea rdx,[r13+r15+0x18]; mov rsi,rdx`), rejoin `06F6EC6C test r12,r12`; `06F6EED1` (`rsi=rdx=rbx=r15+0x18`), rejoin `06F6EED6 cmp [A3E9CC0],0`. Both rejoin sites use only callee-saved regs (`r12,r13,r15`) and reload `rax/rsi/rdx/rcx/rdi` from memory/TLS [R] -> **no live-out registers; rax unused**. So the hair region cut at `06F684C0` may treat both calls as opaque stock CPU calls inside the owned region (nothing to jump over).
2. **One null-ctx skip in the helper** (refusal class (b): stock would dereference the absent console context): replace the 7-byte `25FEB2F movzx eax,word[rip+..]` with `jmp thunk` + 2 nops; thunk: `test rdi,rdi; je 025FE895; movzx eax,word [E63A808]; jmp 025FEB36`. `rdi` is still the entry `a1` at this point on every path to `25FEAEB` except after weak-call reloads, which restore it (`mov rdi,r14`-style at `25FED91/25FEDAD`) [R]. Dirty-flag clear at `25FEB2B` stays stock (it precedes the cut). Live-in at rejoin `025FE895`: `rsi,rdx` (a2,a3: unchanged, `rdx` never clobbered in the arm: `r12<-rdx; ... rdx<-r12` at `25FEBC4/25FEBD3`), `rdi`=ctx; `rbx,rax,rcx,r8-r15` dead (rewritten at `25FE895..25FE8C4`).
   * The native frame-constants/hair item must obtain the key bank itself: read `qword [E639D48]` (base) and `dword [E639E04]/0x30` at dispatch time. It must not rely on the console slot record.
   * Install order: the thunk byte-checks `25FEB2F: 0f b7 05 d2 bc 03 0c` in ELF and unpatched PE (+0x10000) and runs before any installer that reads `025FE830` bytes (none found in this base).
3. The other regions of the card (`06F685D2`, decal `03182CE7/03182D12`, `06F6E933/06F6EA64/06F6EDC6`) are unaffected by this finding; their cut windows remain as in review-batch1 / comment 617. Because `025FE830` is now stock-safe with ctx null, the stage-selection path 06F6E950->06F6EB6C->06F6EB7F->06F6EE93 may be replayed stock inside the lowered region.
4. Tests: GPU-free installer staging asserting (a) the thunk window bytes in ELF+PE, (b) null `rdi` reaches `025FE895` and live ctx replays `movzx` then `25FEB36`, (c) `E63A7E0[t+s]` is cleared in both. Add a log-once line `025FE830 dirty arm skipped (null ctx)`.

---

## Part B — Scaleform offscreen mask: `0050C0F0` / `00510D00`

### B1 Signatures and call sites [R]

* `02588EFE call 0050C0F0` : `PushRetailRenderTargetEntry(rdi=HAL, rsi=r14 retained mask RT (from pool vslot+0x38(mgr,&extent,9) at 02588EAA), edx=r15d flags, rcx=r13=&HAL+0x1190 (float x0,y0,x1,y1), r8=&[rbp-0x434]=0)`; returns to `02588F03`. Flags = **0x28** (clear) or **0x29** (no clear, selected when a nearest non-null predecessor mask RT exists, scaleform-filter.md step 3).
* `01A1E30D call 00510D00` with `rdi=HAL, esi=0x20` (`PopRetailRenderTargetEntry(HAL, 32)`), return `01A1E312 or byte [rbx+0x214],0x80`; reached only if `[HAL+0x5C]` bit `0x48`, stack length >= 2, current stored mask count 0, parent stored count nonzero, and the parent's last mask flag byte `[mask+0x30]==1`.

### B2 `0050C0F0` split [R]

Gate: `[HAL+0x5C] & 1` (display active) else returns 0. Bits of `flags` that matter: `0x10` skip the final `vtbl[+0x118](HAL)` call; `0x08` "viewport-scoped target" (sets `HAL+0x5C |= 0x10`, resets MatrixState transform to identity via `SetLegacyCtxTransform`/offsets `+0x160..+0x1BC`, `HAL[0x1198]=0`, `HAL+0x118C |= 1`); `0x04` skip bind; `0x01` forwarded to bind = **no clear**; `0x20` has no effect inside push (kept in the stored entry flags `[entry-52]`).

CPU bookkeeping (**stays stock**, no console access):
| Step | Effect |
|---|---|
| grow stack | `HAL[0x35]` (+0x1A8) stack base, `HAL[0x36]` (+0x1B0) length, `HAL[0x37]` (+0x1B8) cap; 832-byte entries; `sub_3B82760` grow, stale-suffix teardown loop |
| write entry `E=base+832*len` | `[E-832]=RT` (refcounted: vtbl `+0x10` add-ref via `00504FD0`, old `+0x18` release), `[E-52]=flags`, `[E-48]=*r8` (clear dword), `[E-16]=0`, `[E-0x70..]` = saved `HAL+0x1190` (16B), `[E-0x60]/[E-0x54]` = saved `HAL+0x1164/+0x1170` (viewport snapshot), MatrixState (`HAL+0x258`) snapshot copy into `[E-0x320..]` via `8EE7270`/inline copy, `[E-0xB0]=1,[E-0xAF]=[MS+0x281],[E-0xA8]=[MS+0x288]` with refcounted holder `[E-0xA8..]` |
| `HAL+0x5C` | `&= ~0x10`; `|= 0x10` if flags&8; `&= ~0x20`; `|= 0x20` after bind if flags&8 |
| counter | `++HAL+0x280` (`dword _RBX[0xA0]`) after bind |

Console-context use (**the only parts to replace on a null ctx**):
1. `BindRetailRenderTargetBacking` (`022ED9F0`, HAL,`[RT+0x18]` holder,flags,color ptr) at the bind site, only if `flags&4==0`: loads `[HAL+0x9BA0]` (`+0x9BA0`=39840), `RecordResourceAccessBookkeeping`, `SelectRenderPhaseColorTargets/DepthTarget`, then `(flags&1)==0` -> `UpdateRetailViewportMatrices(00514F10)` + `ClearRetailBoundRenderTargets(ctx,255,color)`; `flags&1` -> sets `ctx+74284=1, +74674|=0x40, +74020=1` (load, no clear).
2. `UpdateRetailViewportMatrices(HAL)` again after the bind if `flags&8` (reads HAL ctx at `00515217`).
3. `vtbl[+0x118](HAL)` (`*(rbx)+280`) when `flags&0x10==0` — same call as the already-accepted flags-8 path (existing owner leaves it stock).

Therefore for flags `0x28/0x29` the **same window as the existing flags-8 temp-begin cut (`0050CB8E..0050CC3B`, rejoin `0050CAAB` after CPU store `0050CC26`)** is correct: native `begin` replaces only the bind + viewport update; MatrixState reset and everything else replay stock. The mask differs from flags 8 only in:
* gate (`attach_ps5_ui_context.py:134-169` requires `[rbp+8]==TEMP_BEGIN_RETURN (00514E8A)` else `reject`; mask return is `02588F03`; `startup_ui_restore.rs:1920` hard-asserts `flags==8` and rect `==[0,0,w,h]`),
* rect: **`[HAL+0x1190..]` = `(x0,y0,x1,y1)` floats**, not zero-origin. Offscreen extent per scaleform-filter.md is `(x1-x0, y1-y0)` truncated; native target is that extent and the viewport origin must be subtracted (`HAL+0x1164/+0x1170` snapshot rows carry the stock viewport),
* clear: `0x28` -> clear colour dword `*r8 == 0` (transparent) [R: `mov dword [r8],0` at `02588EF7`]; `0x29` -> **no clear, `LOAD`** of the previously published mask content (do not drop the image; it is the predecessor's retained RT contents),
* attached depth/stencil: bind uses `[RT+0x18] holder` colour only for a pool mask RT (no depth attach unless the pool RT carries a depth, which stock adopts at `02589681 -> 022ED9F0(HAL,holder,1,&zero)` for the **parent** — see B5).

### B3 `00510D00(HAL,32)` split [R]

Gate: `[HAL+0x5C]&1`, stack length `!=0`, top RT nonnull. Flags 32: `0x10` clear, `0x04` clear, so the bind/viewport/`+0x118` branches all run.

CPU bookkeeping (**stock, must replay**), in order:
1. Optional display work: `vtbl[+0xD0]` (display) -> if `[HAL+0x5C]&2` and top RT `vtbl[+0x20]` gives a nonnull object: acquire a pooled `ScaleformRefCountedBatch` (`+0x60/+0x80/+0x94/+0x98` freelist; `sub_50D8B0` alloc) and swap into `[obj+0x20]`; then `sub_8EE7650(display, holder_obj+0x20)` if holder present. (CPU: refcount/freelist.)
2. If top holder `[RT+0x18]->[+8]` object exists and `[obj+0xC]==5`: `sub_8D04980(holder)` + `Bind(HAL,holder,1,&0)`. **Kind-9 mask RTs do not take this branch** (kind 5 only) [R]. Therefore no console call from the popped mask target itself.
3. MatrixState restore from the popped entry: `8EE76E0(HAL[0x4B]=+0x258, E-816)` (or `8EE7270` variant) — CPU.
4. Restore `HAL+0x1190` (16B) and `HAL+0x1164/+0x1170` (32B each) from the entry snapshots (`00510D00` writes at pseudo-C `486-490`; `vmovups [rbx+1190h]` etc.) — CPU; this is the "viewport stack" the card asks about.
5. Entry teardown: release child vector (`+0x28 stride 5`), `sub_50ACC0`, restore vptr `ScaleformViewportMatrixContextVtable`/`A2DC6E0`, release `[E-168]` holder and `[E-832]` RT (refcount `04..`; at zero calls RT `vtbl+8` destroy, `8CF71D0` fast path); shrink `HAL[54]=len-1` (with realloc arm `(len+6)&~7` if `len-1 < cap/2`); `HAL+0x5C &= 0xFFFFFFCF`.
6. If `len-1 > 0`: `prev=E'-832`; `h=[RT_prev+0x18]`; if `[prev-52]&8` then `HAL+0x5C |= 0x10`.

Console-context use (**replace on null ctx**): `00510DE9..` only — `Bind(HAL, prevRT.holder, flags|1, &0)` (**no clear** — restore must LOAD the parent), then `HAL+0x5C |= 0x20` and `UpdateRetailViewportMatrices(HAL)` (since `flags&4==0`), then `vtbl[+0x118](HAL)` (flags&0x10==0; stock, same as existing). The existing cut at **`00510DE9`** (`skylinevice_ordered_ui_restore_pop`, "ctx restore block skipped, entry pop continues stock") already covers exactly this and requires either `pop_is_default` (EndDisplay) or an armed temp (`startup_ui_restore.rs:1983-2006`, armed by `arm_restore` at `0051373D`).
Delta needed: a **third discriminator by return address `01A1E312`** (`[rsp]` at the cut) that (a) is allowed with a null ctx, (b) finds the popped mask in the native stack by RT (`[E-832]`) instead of `renderer+0x1F0`, (c) ends the mask's rendering scope and publishes its image as sampled (`HAL+0x214 |= 0x80` is stock CPU at `01A1E312`), (d) re-begins the **parent** target with `LOAD` (not clear) and the parent's saved viewport rows.

### B4 Kind-9 holder publication (what CPU state must be replayed)

CPU replays everything in the B2/B3 tables stock. The native owner must additionally make guest-visible state equal to what stock bookkeeping expects, **without** a console context:
1. **Holder object for the mask RT.** Stock `+0x38(pool,&extent,9)` (default `08EC9050`, contract steps 3-4) materializes RT + holder (`01A1AFD0`/`01A1B2B7` has `sceAgcDcbAcquireMem`; contract says do not replay a pool miss into stock materialization on the null arm). On the null arm the pool call must return a **guest-resident RT stub** whose fields CPU bookkeeping reads: `[RT+0x18]` holder -> `[h+8]` obj with `[obj+0xC]` kind (**9 for the mask**, so the kind-5 resolve branch is skipped) and `[obj+0x28]` refcounted aux; RT `+0x20` sampled-texture vslot and `+0x28..+0x37` used rect (consumers `01A1FA70`, `08D09C60`). These stubs register in the native temp-target registry keyed by RT pointer (not by surface), reusing `temps.begin(surface)` shape.
2. Push publishes entry `[E-832]=RT` (refcount through vtbl `+0x10`); pop releases it (RT destroy at zero must also drop the native image, **after** the GPU consumer: timeline retirement).
3. The stale-row retention ("retained mask primitive can outlive pop") means native image lifetime = RT refcount, not stack presence.
This is the unpinned frontier the worker flagged: the pool vslot `+0x38` null-arm owner is a **separate cut** (`02588EAA` indirect call / `08EC9050`); it must exist before the trio can be armed. [I]: no verified byte-level layout of the holder beyond the fields above; the worker must read `08EC9050/08EC9A70/01A1AFD0` exports and block with the exact missing field if one is read that is not listed.

### B5 SF mask drawing: A8 alpha->R, write mask, blend (evidence state)

[R]: mask rectangles are drawn by `01A1F0B0` with selector `0x800008` -> material 708 / name hash `6BD34881` = **`SF_BatchSolid`** (effect row 7 `scaleform_shaders_base_text`, ordinal 32, `vs_batch_rows=yes`, batch index via UNORM8 semantic 25), or `SF_Solid` (selector base `0x800000`, material 676, ordinal 0) when a material callback picks it; stencil/depth modes: mode table `09EC3B60` / `02F342D0` (mode 2 ALWAYS+REPLACE, 3 LEQUAL+REPLACE, 4/5 EQUAL+INC/DEC, 6 enable test, 7 depth-only). Colour state for the draw is `HAL+0x20C/+0x210` selected from the interner `0E389002` word table `HAL+0x9F02+2*idx`, "color entry 40 for the special class (`0x9C` bit mask)" (08CF7C50). Blend/depth/raster key sources are listed per technique in `docs/engine/scaleform-draw-audit/techniques.tsv` (`SF_BatchSolid`: "colour: word[HAL+9F02+2*idx] via interner 0E389002 (op3) with record flag4 override; depth: begin id [HAL+9F56] + record flag 2/0x40; raster: begin table + record flag1; stencil ref: record flag 8 else 0; blend constants none"). `SF_DepthMaskClear` is a separate effect `scaleform_shaders_mask_clear` ordinal 0 (audit verdict NOT SERVED); stock uses it only for the depth-only variant.

[U] — **cannot be proven from in-tree data**: (1) no lowered `SF_BatchSolid/SF_Solid/SF_DepthMaskClear` PS export dump, `SPI_SHADER_COL_FORMAT`/`CB_COLOR_*_INFO swap` for the format-9 target, or per-technique blend word decoded to a Vulkan state is checked in (`find` for those names under `docs`, `crates`, `tools`, `target` returns nothing except the audit TSVs and the stage names in `startup_sf_surface_fill.rs` / `startup_ui_restore.rs`); (2) `sv-vkcore::vk_formats::engine_format_to_vk` has no entry for engine code 9 (R8_UNORM comes only from `0x3D|0x41`). Do not assert A8 behavior until the worker produces it.

Derived requirement [I] (consistent with the contract's stored mapping "R8_UNORM storage, identity attachment, alpha-from-R sampled view"): the stock A8 target stores the PS **alpha** export; an R8 Vulkan attachment stores output component `R`. Therefore the mask pipelines need a fragment-output remap `out0 = vec4(alpha, 0,0,0)` (equivalently `out0.x = export.a`), applied by the `sv-shader` lowering when the attachment format is the kind-9 target; **colour write mask = R only** (`R8_UNORM` has no other channels; set `colorWriteMask = R` explicitly so a 4-channel decoded key does not widen it); blend = the decoded colour-state key with its RGB terms applied to the remapped channel (for the standard mask rectangle `SrcAlpha/…` terms use the **remapped alpha** as both factor source and value; if the key is *opaque/ replace* — expected for mask fill since mask draws use colour entry 40 — blend disabled). The **0x29 branch** loads previous contents and then draws additional rectangles with the same state: it must preserve the image (`loadOp=LOAD`, attachment layout kept) — a clear there deletes the predecessor mask.
Required proof before arming (worker, GPU-free): (a) decode `HAL+0x9F02[idx]` for the mask `idx` and the special-class `entry 40` through the shared state decoder, assert the golden blend (replace vs blend) and write-mask bits; (b) lower `SF_BatchSolid` PS via `sv-shader` for an R8 attachment and assert the single output equals the exporter's alpha lane; (c) if the stage hash/name is not resolvable from the mounted FXDB by name, **block with the exact name** (`SF_BatchSolid`, hash `6BD34881`; `SF_Solid`; `SF_DepthMaskClear`).

---

## Part C — Implementable specs

### Card t_a56f603b (hair / decals)
| Item | Spec |
|---|---|
| Hair `025FE830` | Keep both call sites `06F6EC67`, `06F6EED1` and the stage-selection arms stock. Install one thunk at `025FEB2F` (7-byte `movzx`), `test rdi,rdi; je 025FE895` + replay + `jmp 025FEB36`. Native hair item binds the key bank from `[E639D48]`/`[E639E04]/0x30`; the console slot record is unused. |
| Region cut at `06F684C0` | `025FE830` is not a frontier; ingress/rejoin for it: calls `06F6EC67->06F6EC6C`, `06F6EED1->06F6EED6`; no live-out regs; callee-saved preserved. Continue lowering `06F685D2`, `06F6EDC6->00920B80`, decal `03182CE7/03182D12` per review-batch1 using the item API. `06F6EEA9 cmp [A3E9CC0]` weak-cell gate and `call 0x0` thunks are untouched. |
| Tests | Staging test for the thunk (ELF+PE bytes, null/live replay), a CPU test that `E63A7E0` is cleared on the skipped path; keep the hair/decal tests of the card. |

### Card t_87ff38de (mask trio)
Sites and what each owner does:
1. **`02588A20` entry** (`554889e54157`; gate `[HAL+0x5C]` bits, see scaleform-filter.md): null-context arm (`[HAL+0x9BA0]==0`) -> run stock CPU (mask refcount/vector/cache) except the console-touching reads (`+0x12510` depth view classification at `02588AD5`, `+0x1221C/+0x1228C/+0x12218/+0x12228/+0x123B0` pending-state compares). Native replacement for those: depth-kind classification from the parent target's native attachment format (shared `vk_formats`: `0x14/0x76` stencil+depth, `0x28/0x37` depth only); pending-state compares are replaced by writing the **desired** raster byte / depth-stencil id / stencil ref / colour state id into native recorder state (no ctx fields).
2. **`02588EAA` pool vslot `+0x38`** null-arm owner returning a guest RT stub (B4). Prerequisite.
3. **`02588EFE -> 0050C0F0`**: widen the existing temp-begin cut `0050CB8E..0050CC3B` (rejoin `0050CAAB`, CPU store `0050CC26`) to accept return `02588F03` and flags `0x28/0x29`; native `begin(RT stub, rect=[HAL+0x1190], clear = (flags&1)==0 ? zero : LOAD)`; leave `HAL+0x9BA0` null; MatrixState reset and entry publication stock.
4. **`01A1E140` (+ `01A1E30D -> 00510D00(HAL,32)`)**: entry cut as scaleform-filter.md (`8b475cf7d0`); restore branch uses the `00510DE9` cut with a **return-address discriminator `01A1E312`** (B3): native: end mask scope, publish sampled image (alpha-from-R view), re-begin parent with LOAD and the saved viewport. CPU: the pop bookkeeping runs stock; `01A1E312 or [rbx+0x214],0x80` stays stock.
5. **`01A1DD50`**: stock CPU pop of the mask row (`+0x30` offscreen: RT `+0x30(rt,0)`, release `+0x18`); on a supported target decrement depth and restore enclosing stencil mode/ref `(6,new_depth)`/`(1,0)` as native recorder state; pop of the last offscreen row clears HAL `+0x214.7` (stock CPU).
6. **Draw of the mask rectangles** (`01A1F0B0 -> 01A1F3F0`) must go through the native Scaleform draw list with `SF_BatchSolid` (A8 remap, R-only mask, blend per B5) targeting the mask image or the parent depth/stencil; stencil via dynamic reference + decoded key (`mode 2/3/4/5/6/7`).
7. **Tests**: installer staging for all windows (ELF+unpatched PE+`+0x10000`), return-address discrimination (`02588F03`, `01A1E312`, `00514E8A`, `0051373D`), null vs live replay; Rust: state machine of push/pop (stack, `HAL+0x5C` bits `0x10/0x20/0x40`, `+0x214.7`), LOAD-vs-clear (`0x28/0x29`), extent/origin from `HAL+0x1190`, mask retention after pop, A8 lowering golden (B5), recording plan: mask write -> sampled -> covered draw -> parent restore.

### Open items the worker must block on, with exact names
* `08EC9050/08EC9A70` null-arm RT stub layout (fields B4 only verified as listed).
* `SF_BatchSolid` / `SF_Solid` / `SF_DepthMaskClear` lowered PS export and the format-9 CB swap (B5 [U]); engine format code 9 is absent from `engine_format_to_vk`.
* Whether `vtbl[+0x118](HAL)` (HAL vslot at `+0x118`, called from push/pop) is CPU-only for mask flags (existing flags-8 path accepts it stock; not re-proved here).
