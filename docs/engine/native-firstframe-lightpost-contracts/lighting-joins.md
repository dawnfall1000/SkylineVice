# Lighting joins: tiled worklists, copies, proxy target, legacy composition (static)

> Recovery working notes, not the implementation authority. Read README.md and contracts.tsv first. Later ELF-checked corrections in lighting-worklist-cut.md, temporal-detail.md and output-handoff.md supersede conflicting statements here; do not dispatch from a stale row. Unknown selectors are data inputs, not permission to disable a pass.

Pin `984c0e8` for Rust (`git show`); PseudoC `target/pseudoc/<AA>/<ADDR>.c`. Static only, nothing built or booted. Rows: `lighting-joins.tsv` (14 fields; sub-site rows reuse the parent function address). Offsets are raw; names are not semantic claims. Extends `lighting.md`.

## Corrections to lighting.md
1. `062FBA30` ("BuildDeferredTiledCpuWorkLists") is **not** the list builder. It is a recursive in-place sort of 32 B entries (calls `062FD320` merge step x4 and `062FD800` sift step x2, `memmove` insert) that also folds a running max into a float. The real worklist build is **inline in 062F6D30** (about lines 640-1330). "New file worklists.rs owning 062FBA30" is therefore the wrong unit: the owner must reproduce the inline collect, the sort and the post-sort record loop together.
2. Legacy `0x3472EF9E` is **not** a technique of effect `0B3EF9D0`. At 019850A0:231-285 it is a binary search of a sorted u32 hash array of a dictionary (chain from `[E7923E8 + E7923F0*key]`, key `dword_AAABD3C & 0x3FFFFF`, fallback `E799740`); the hit supplies `[[dict+48]+8*i]+40`, bound to texture slot `u16[settings+2]`. Dictionary content is open.
3. `DrawDeferredLightingComposition` 019874A0 is **not** a 3-vertex fullscreen draw. It draws 6 vertices per item (48 B vertex stream, 288 B per item, chunks of at most 1024 items). The only 3-vertex `RendererDrawAuto` in 019850A0 is a separate prepass inside draw 1.

## W1. 062F6D30 CPU worklist input/output layout (facts)
Input (b = `SHIDWORD(RetailUpdateThreadBufferIndex)`):
- count `dword_B536D20[b]`; u16 index list at `B536720 + 768*b`, walked from the last element backwards, stops at 0x180 entries.
- light record = 976 B at `qword_A918C50 + 976*idx`; type dword `[+132]`; only types 1, 2, 4, 32 pass (`bittest 0x100000016`).
- per-b tables: `ymmword_B3EFB80 + 16*b` (flag table pointer; flags u32 per light), bitsets `ymmword_B536D30 + 48*b` and `ymmword_B536D90 + 48*b` (12 dwords = 384 bits), `byte_B9AAEA0`.
- Light kept when: `dword[a14+4]==0` or `!(flags&1)` or `byte_B9AAEA0!=1` or `(flags&0xFFC0000)!=0` (the decompiler tests a dword at +4 but dereferences a qword at +8; exact gate width is open).

Entry (32 B, stack array `v972`, 384 max, count `v930`): `+0 u32 idx`; `+4 i32` = `sub_00E414F0(light, bit)` when `[+124]&0x1C0` and qword `[+832]!=0`, else -1; `+8 u32` and `+12 u32` console descriptor-heap index fields derived from light objects `[+680]`/`[+664]`/`[+174]` and from `sub_00697B90(... [+688])` (transform `(ptr[+24]-ConsoleDescriptorHeapBase_T32)>>5`, else 0); `+16/+20` not written by the collect loop (read through a 16 B copy of `+8..+23`); `+24 u32` = byte `[obj+66]` of the `[+688]` object else 1; `+28 u8` = bit of `B536D30` bitset.

Sort `062FBA30(a1=&e[0], a2=&e[n], a3=n, ...)`: key(idx) = `max(f[+0x40] (+ f[+0x70]*dword_9C7B784 if type==4), that*f[+0x33C]) + dot3((pos[+0..0xF] - origin) * axis)`; origin/axis = two vec4 passed on the stack; `*a19 = max(*a19, key)` (caller seeds 1.0f in `v953`, never read again in the pseudoC). Comparator exactness and stability are medium/low confidence.

Post-sort loop (outputs, per sorted light i):
- OUT A: 512 B record at base `v961 + 512*i` (base pointer not resolved: pseudoC overlaps it with scratch `v965`), built by `sub_00C90510` from an argument struct (entry +4, `(flag&1) ? running count : -1`, light `[+780]`, entry +8..+23, entry +24, flag bytes from `BE77700/BE77760/BE77800`, `[+124]`, `[+128]&2`, prior-frame slot from the hash table or -1, `word_BE77100[384*b+idx]` or -1).
- OUT B: bitset `v970[12]` (bit i when the `[+124]&0x1000` variant flag). OUT C: bitset `v969[12]` (bit i when `[+962]&0x40`).
- OUT D: open-addressing table `ymmword_B3EFAF0[1-dword_B3EFB10]` (272 B groups, key qword `[+832]`, murmur3 fmix64 hash, value dword at group+24 = slot id); previous table gives `v977[0]`.
- OUT E: `dword_B3EFB14` = number of lights with the flag bit; `dword_B3EFB10` flips; light count `[job]`/`v930` = number of entries.
- `v971[0..1023]=0`, `v971[1024..2047]=dword_9C7A624` (depth-bin scratch, vectorised fill not decoded).

Copies (all `RendererCopyRegion`, `dst` first, access 153 before, 131 after):
| # | dst | src | size |
|---|-----|-----|------|
| C1 | `qword_D6FF2E8` | OUT A region (`&v965`) | unresolved (decompiler shows `FrameEndDeferredMutationUnlock+2`; probably 512*count, unproved) |
| C2 | `DeferredTiledProxyUintRangeRoot` = `0B9AAB20` (12x4 R32_UINT) | `v970` | 0x30 |
| C3 | `qword_B9AAB28` | `v969` | 0x30 |
0x30 B = 12 dwords = 384 bits, matches the 0x180 cap. Then `BindRetailRotatingFrameConstantRows_1208090(ctx,1)`.

## W2. Branch-qualified sub-steps after the copies (not a fixed recipe)
- Depth-prefix compute (unconditional in the walked region): effect `B9AAA10`, pass index `([[root+3176]+4*byte_B9AAAF3]>>15)&0x1FF`, grid `ceil(W/8) x ceil(H/8) x 1`, W/H from the backing of `D6FF300` at level `(D6FF300[+18]>>1)&0xF` (0 rounded to 1). Binds `B9AAB78`(F0 alias) / `B9AAB18`(F8 alias) as 133, `B9AAB80`, `g_retailSceneTileFormat10Primary` view. The first-world selection is tiled_lighting technique 2, variation 0, CS2712. The scene 19 primary is acquired by its publication token. See [live tile depth and draws](../boundary-coverage/world62.md#the-first-three-proxy-draws).
- For nonzero lights, 062F8340 puts the count at byte 12 of the 32-byte CC56944 record. The three reciprocal dimensions begin at byte 16. The live AAA23C2 selector is 11. The +24 pass selects infiniteRR variation 1 (CS273) and dispatches once at 062F87B1 with grid [1, 1, 1]. The zero-light transition from a positive previous count instead selects CS272 at 062F88F7. Zero after zero skips both.
- Laser: RT scene `0BED1BF8` present and nonempty (+9C/+AC) else fallback arm 062FB8A3 (variation 7). Mask reset (var 2) and bounds reset (var 3) are reached from both count arms.
- Proxy buckets by light `[+132]`: 1 -> array `v946` (variation 1, index root `g_Row181IndexRoot36`), 4 -> `v944` (5, root36), 32 -> `v945` (7, root36), 2 -> `v947` (3, `g_Row181IndexRoot42`, uses sincosf). 136 B (0x88) records; verified fields `+12 u32 = (sorted index & 0x1FF) | ((light[+960]!=0xFF)<<31 under [+770]==2 / [+963]&2 && [+124]&0x8000000)`, `+44 u32 = byte_B9AAEA0==1 ? flagtable[idx] : 0`, type-1 `+28 = 0`; remaining vector-store fields not decoded.
- Draw order: variations 1, 5, 7, 3 via `DeferredTiled_DrawLightProxies(a1=&{g_DeferredTiledRoot, ctx, AB00, ScreenBoundsAliasBank[DeferredTiledResourceBankMode], AB10, AB18, AB78}, count, array, stencil byte, variation, index root)`; record slots `[+12]` upload buffer (stride 136), `[+16]` = `B9AAB20` texture view, `[+44/+48/+52/+54/+56]` the aliases.
- **Proxy target identity:** `SelectRenderPhaseColorTargets(ctx,0,0,1)` selects zero colour targets and the depth call passes no view, so the proxy draws are attachment-less; viewport/scissor equal the extent of `D6FF300`. Outputs can only be storage writes (inference: AB00/AB10/bounds bank/F0/F8, accessed 133 after the draws).

## TiledPipeline API (pin) vs the above
`lower_pass(db, TiledPass::{Proxy(0..=8), Classification})`, `TiledPipeline::build(instance, physical, device, &features, &[Lowered], Option<&ProxyRaster>)`, `dispatch(rec, &StageBindings{bindings:&[Binding{source:ResourcePath,binding,resource:Resource,lease}],push:&[u32]}, [u32;3])`, `draw_portal(rec,&[StageBindings;2],stream:Lease,instances)` (0x3c verts), `draw_proxy(rec,&[StageBindings;2],BufferSlice u16 index,indices,instances)`. Classification 8..=11 (RT) bails. No parameter carries a CPU worklist: lists must arrive as `Binding` resources by reflected path plus `push` dwords. The 136 B record array is bound as the buffer in record slot `[+12]`, not as a Vulkan vertex stream in the console code (choice inferred).

## Legacy 019850A0 -> 019874A0 (child = `[[D7000F0]+144]`)
Body gate `byte[settings+120]==1`. Item arrays (28 B items): A0 `child+60`, count `child+5436`; A1 `child+5440`, count `child+10816`; A2 `child+10820`, count `child+16196`.

| draw | gate | colour target (field, engine fmt) | extras | mips afterwards |
|------|------|-----------------------------------|--------|-----------------|
| 1 | `child+32737` latch clear or empty list | `+0x7FE8`, 0x1c | texture slot `u16[+32752] <- [[+32824]+40]`; prepass `RendererDrawAuto(3,0)` with rec `[+32800]`/variant `[+32756]`; comp a7=0,a8=0,a9=`[+32757]`,a10=`[+0x8000]` | `+32744` (=0x7FE8) |
| 2 | body runs | `+0x8028`, 0x31 | pre-bind rec `[+32792]`/variant `[+32760]`; comp a7=1,a8=0,a9=`[+32758]`,a10=`[+32776]` | |
| 3 | `byte child+32736==1` | `+0x8030`, 0x3d | comp a7=0,a8=1,a9=`[+32759]`,a10=`[+32784]`; no separate pre-bind found | one call after draw 3: `+32808` (=0x8028) |
Mip calls: 019850A0:710 (`+32744`) and :1235 (`+32808`); `+0x8030` is single-mip. Formats (existing owner): 0x31 R8G8_UNORM 1024^2 mip 6, 0x1c R8G8B8A8_UNORM 512^2 mip 6, 0x3d R8_UNORM 1024^2 mip 1.
Next readers: in-function slot `u16[+32754]` bound to `[[[+32808]+8]+40]` (access 131 on `+32808` and `[[+32816]+8]+40`); `sub_93F9B0` loads child `[4093]/[4101]/[4102]` (= +0x7FE8/+0x8028/+0x8030) at 0093F9B0.c:498-503; weathering driver `0633B760` reads `+32808` and `[[+32744]+8]+40` (:638-648). Tail: if `byte[child+16240]==1`, `SubmitDeferredLightingFullscreenHelper(qword_BF00F28)` over a 48 B entry table at `[settings+152]` (target unknown).

## Missing formats (title creators)
`BuildCascadeShadowTargetsAndGeometry` 02F2DB00:345-400 via `CreateKeyedRenderTargetAndView`: BE85BD0 desc dword `0x00FF5601` (byte1 = 0x56), BE85BD8 same desc with byte1 = 0x38, BE85BE0 desc `0x00FF3701` (byte1 = 0x37, key 4522038). Extent w = `v239 >> v25` (owner `[+328]`: 0->2, 1->1, 2->0), h = 4*w, 1 mip, created only if `(owner[+332]|owner[+341])&1`. Through `vk_formats`: 0x56 -> `A1R5G5B5_UNORM_PACK16` (storage sibling `R16_UINT`), 0x38 -> `R16_UNORM`, depth 0x37 -> `D16_UNORM`. Already created natively at standalone sites 02F2DE3A (0x56) / 02F2DE83 (0x38) in `sv-prim/startup_prim_texfamily.rs:3155-3156`. Confidence medium: a 5551 render target is unusual; confirm with the shadow-mask reader before wiring.

## Facts / inference / open
- Facts: everything cited with offsets above.
- Inference: proxy outputs are storage-only; OUT A size; sort key meaning; light object roles at +664..+688.
- Open selector/runtime values: `B9AAAF3`, `AAA23C2`, `B3EFA90/91` values, `B3EFACD`, `DeferredTiledResourceBankMode`, `byte_B9AAEA0`, `dword_AAABD3C`, dictionary `E7923E8/E799740` content, legacy bytes `+32756..+32760`, qwords `+0x8000/+32776/+32784/+32792/+32800`, the `v961` record base, `sub_00C90510`, `sub_00E414F0`, vector-store fields of the 136 B and 48 B records. Resolve code/layout/creator facts statically first. Only genuinely data-selected gate/selector values belong to the eventual first-world witness after native owners and the boundary gate are closed.
