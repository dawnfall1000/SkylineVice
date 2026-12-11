# SMH static map (read-only): what the row-180 SMH owner guards, and how to drop it

Tags: **[R]** read from code (pseudo-C / disassembly / installer / Rust), **[I]** inferred. Addresses are ELF VA (PE RVA = +0x10000).
Evidence files in this directory: `q1..q7.txt` (IDA pool queries), `idx.json`/`clo*.py`/`fl.py` (callee closure tooling, text-based: follows direct named/`sub_` calls only, so indirect calls are not covered [I]), `elf.py`, `sites.tsv`.
Pseudo-C citations: `pseudoc/AA/ADDR.c:line`, or `q1.txt`/`q5.txt` for functions not in pseudoc (`0626DF90`, `0628A6A0`).

## Bottom line

* [R] **SMH is not a console-resource subsystem.** It is a CPU instance pool and registry for hair-bearing model instances: 536-byte records in a lock-free pool, handle ring, per-frame selection lists, a per-frame 176-byte scratch array, and effect-lookup hash maps. The stock registry initializer `03947E20` and every guarded function have **zero AGC/AgcDriver call sites** in their direct-call closure (`target/rdecomp/agc-callsites.tsv`) and **no `[fs:0]-0x28 / -0x3F0` dereference** (closure depth 6, `fl.py`). Only indirect reachability exists, via generic camera activation (guard 1) and via the hair resource tails (guard 9), both of which end in primitives that already have shared owners or are not SMH-specific.
* [R] The native `startup_row180_smh_*` owner publishes **only scalars** into title memory and nothing consumes its Rust registry/pool (`SmhRegistry` field is `_registry`, pool only `live_count/capacity`; grep shows no other users). It exists only to avoid running stock `03947E20`, which is pure CPU plus effect lookups already served by the shared `sv-effects` registry by name hash (caller-independent, `crates/sv-effects/src/startup_effect_registry.rs:93-158`).
* **Plan: delete all ten guards, the three specs, the byte-check anchors, the draw-entry arms and the warm thunk; let stock `03947E20` run.** The two genuinely new shared owners needed for hair to draw/dispatch are not SMH-specific: **(A) BindRetailCpuStructuredBuffer `00933580` / `009252B0`** (reads the SMH scratch array) and **(B) a universal `MapHairKeyBankWriteSource 0133D230`** (CPU-write map of a record's backing; 22 callers, 3 hair callsite arms today).

## a. What SMH is (engine terms)

Name evidence [R]: effects `smh_sim_%d` (0..7), `smh_pose_%d` (0..2), `smh_gen_%d` (80 sparse suffixes of 0..511), `smh_draw_%d` (suffixes 2,3,4,8,16,32,64,128) and `smh_modify` (names in `03947E20.c`, `startup_row180_smh_registry.rs`); techniques `hair_draw, hair_draw_sw, InterpolateStrands`. "SMH" expansion is not given by the code; role = hair strand sim/pose/generate/draw instance system [I].

Registration (stock `03947E20 InitializeRetailSmhRegistry`, `pseudoc/03/03947E20.c`) called from `InitHairResolveEffect 0647CE90` at `0647E19C` (`06/0647CE90`, caller `064D3DA2` in `064D2A90` line 1530, before `WarmRetailShadowZcm... 0642E6F0` at line 5714) [R]:

1. `03947560 BuildRetailSmhSizedInstancePool` (`03/03947560.c`): capacity = shared-config key `0xEC72813F` from `[0E799608]` hash (default 1, -1 means 1); storage `536*cap` align 64 from allocator `[E7911D0+8]` (`sub_2E97080`); pool object 48 bytes, published at **`0E676388`** (`g_retailSmhStockInstancePool`) [R].
2. `E67D848=1` (registry-initialised flag), then handle arrays sized `cap+1000` (`sub_3946950` -> `E6765C8`, `sub_3947A50` -> `E6765E0` ring/tables) [R].
3. Hash maps (16-slot control groups, entry stride 24, group stride 400/0x570-ish rehash helpers `03946F30`, `03946DA0`) keyed by suffix+1: sim (`E676688`), pose (`InitSmhPoseNEffects` / `03947790`), gen (`E6766B8` first map), draw (`E6766B8+0x10` second map, key = suffix+1, value = {effect*, flags, hw selector byte, sw selector byte}), each effect obtained via `RequireRetailRegisteredShaderEffect 03948FC0`; `InitSmhModifyEffect 03947970` -> `E6766C8` (`g_SmhModifyEffect`) [R].
4. Active-selection buffers sized `min(cap,0x2000)`: `E676580` (240-byte records + u16 id list), `E6765A0` (144-byte-group hash set + u16 list) [R].
5. History scalars: `E676729=E67672B=0`, `E676650[16]=0`, `E676718/71C/720 = frame_serial-255`, `E67672A=2`, `E676730` (wave stage available byte) [R].

Owning globals and layouts (as far as the code shows):

| Cell | Meaning | Layout evidence |
| --- | --- | --- |
| `E676388` | instance pool object | `+0` storage base, `+8` stride 536, `+0xC` capacity, `+0x10` live count, `+0x18` freelist head (u32 idx | tag<<32; `0x1FFFE` = end), `+0x20` next-index array (u32), `+0x28` flag mask OR-ed into the index word; pop at `0423AB38-0423AB6B` [R] |
| `E6765C8` | handle state array (u32 per handle idx): top byte refcount/0x80 live, `0xFF0000` generation | `011BBD90.c`, `0423B764-0423B772` [R] |
| `E6765D0/D4/D8`, `E6765E0` (+0,+8) | handle free ring: mask size, head, tail, slot array, index array | `0423B6DB-0423B73F` [R] |
| `E6765E0+0x10/+0x14/+0x18` (= `E6765F0/F4/F8`) | instance pointer table by handle idx: capacity, count (`cap+1000`), pointer array | `03947E6C-03947E91`, `064DE872-064DE8A3` [R] |
| `E676558` | migration slab (phase 3) | `+0` bitmap, `+8` base, `+0x10` freelist head (u16 idx, tag, live count in high 16), `+0x18` stride 0x218, `+0x1C` count 1000; built at `0626F00C...` (`q1.txt` LABEL_152) [R] |
| `E676550` | backing handle word for the slab | `sub_2C1DA70(&E676550, 537000,1,31,0)`; 537000 = 1000 + 1000*0x218 [R] |
| `E67D848` / `E67D849` | init flag / phase byte (1 normal, 2, 3 migrating) | `0626EBFA-0626EFC0` [R] |
| `E676580` | per-frame selected-item list: `+8` ptr to 240-byte records, `+0x14` count, `+0x18` u16 id list | `0628A6C2-0628A6F4` [R] |
| `E6765A0` | dedup set: `+4` count, `+8` u16 list, `+0x10` capacity, `+0x14` used, `+0x18` groups (144 B) | `0628A70D-0628A7F9` [R] |
| `E676620/E676628/E67662C` | per-frame scratch array (176 B records), reserved count, capacity | allocated at `0626E71E` via `sub_14A8520(176*n,4,1,1)`; bound by `00933580(ctx,u16 slot,E676620,176*E676628,176)` from `00924760`, `0092BC00`, `00939C00` [R] |
| `E6764D8/E676470/E676540`, `g_hairKeyBank128/150/320` | key-bank CPU maps (random-evict 1/10 per frame) | `0626E7A0-0626E977` [R] |
| `E676630..E676648` | two hair global buffer roots/aliases (36 B and 4 B stride) | `08B895E0`, doc `ps5-row180-hair-resource-tails.md` B [R] |
| `E6766B8` (+0x10) | gen-effect map / draw-effect map (`FindRetailSmhDrawEffectEntry 025244F0` reads the +0x10 one) | `03947E20.c`, `025244F0.c` [R] |
| `E6766C8` | `g_SmhModifyEffect` | read at `00123894`, `030F56FB/5807/58F4` [R] |
| `E676018/20/28` | **a different, shared** fixed-record pool ring used by 17 functions (`003AA240`, `00C87C80`, `011BCBE0`, `0423A150` ...). Not SMH-specific [I] | `q1.txt` xrefs |

Per-frame maintenance is `sub_626DF90` (`0626DF90..0626F061`, not in pseudoc; indirect-called) [R]: frame-time smoothing, clears the active lists (`E6765A0/E676580` counts = 0), evicts key-bank entries, allocates the scratch array, runs the 3-state phase/migration machine. Selection/camera step is `sub_628A6A0`.

## b. Per-site map (verdict classes: i pure CPU / ii shared owner exists / iii no shared owner / iv ctx or AGC)

Full per-site detail incl. bytes in `sites.tsv`. Summary:

| # | Site | Function | Guards | Stock next | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1 | `0628A6D1` mask-list read (cell `E676598`) | `sub_628A6A0` (`q5.txt`) | `mov r12,[E676580+0x18]` after the real zero-count branch `0628A6C2` | dedup into `E6765A0`, `sub_8B91B20` sort, camera copy then `ActivateViewportCore 0196C4A0`, `UpdateRendererForActiveCamera 0195A3D0`, `ActivateViewportCameraConstants 019678A0` -> `UpdateCameraConstantBinding 0196D630` (reads `[fs:0]-0x28/-0x3F0`) -> `PublishTransientShaderConstantRecord 00090520`; also `011F7180` rollover, `000227E0` (via `fl.py`, indirect [I]) | **i** for the list work; **iv-generic** for camera activation: the same path every view runs, no SMH console half; `00090520` has no owner yet (renderer-map missing-owner list) |
| 2 | `0423AB27` instance insertion (cell `E676388`) | `sub_423A150` `0423A150..0423C032`, 18 callers | pool pop | memset 0x158, fields, handle ring, `sub_25DC340`, `sub_11B5490`, `sub_11B8850`, `sub_1CAC1F0` (all CPU; `0423A150.c:1053-1117,1588-1617`) | **i** |
| 3 | `0423B6EF` alias queue (cell `E6765D0`) | same | handle ring pop | stores ptr in `E6765E0+0x18`, gen in `E6765C8` (`0423B6DB-0423B775`) | **i** |
| 4 | `011ABFC8` release A (`E676388`) | `sub_11ABD60` owner dtor (vtbl `A34D1F0`) | pool freelist push | `sub_11AC310` -> `011BCBE0` -> `00C88D30`, `00C87990` (already patched shared texture/descriptor releases) | **i** (+ **ii** for the descriptor releases) |
| 5 | `011BBEF7` release B | `sub_11BBD90` (12 callers) | pool freelist push | handle refcount/ring, slab or pool return (`011BBD90.c`) | **i** |
| 6 | `08B89A35` scratch reservation (`lock xadd E676628`) | `ReserveHairKeyBankSlot 08B897F0` (3601 insns, caller `014C2BCF`) | atomic reserve | 176-byte record written to `[E676620]` (CPU frame arena), key-bank CPU maps | **i** here; consumer is **iii**: `BindRetailCpuStructuredBuffer 00933580` (41 callers; no owner), `009252B0` twin |
| 7 | `0626EC20` migration with live records | `sub_626DF90` | pool pop in restore loop | memcpy 533 B slab->pool (`q5.txt` LABEL_121), second unguarded pool read `0626EC95` | **i** |
| 8 | `0626EF80` backing request (`E676550`) | `sub_626DF90` | `mov eax,[E676550]` | `sub_2C1DA70` / `sub_11D75B0` / `sub_2C21360` = title `RetailStreamingAllocationModule` (`E6BDC60`), kernel sema only | **i** (engine memory store CPU code; no AGC; not SMH-specific) |
| 9 | `0647E7C0` unported recreation (prologue) | `RecreateHairResourceTails` (resize callback) | whole function | `BuildHairExtentResourceBank 040B98F0` + `BuildHairKeyBanksAndGlobalBuffers 08B895E0` -> `0386A690`, `0386BC10`, `01BC9780`, `0135DB40`, `025D58D0`, `01BCBCD0` | **ii** (all have shared owners; re-creation/previous-generation release is the one open risk [I]) |
| 10 | `064DE872` teardown read (`E6765F4`) | `ShutdownRetailCRenderer 064DAA70` | table walk | frees records, clears `E6765F8/F4`, `E6765C8`, `E676558`, `E676388` (`064DEB53`) | **i** |
| S1 | `0647E19C` register call | `InitHairResolveEffect` | call `03947E20` | see section a | **i + ii** (effect lookups: shared `03948FC0` miss branch) |
| S2 | `0626E3F7` before-resets (TLS `-0xF0` flag test) | `sub_626DF90` | capacity check + replay | list/flag resets | **i** |
| S3 | `0626E6C1` pool read | `sub_626DF90` | replay w/ native capacity | `sub_14A8520` frame arena alloc | **i** |

Import/ctx check [R]: `agc-callsites.tsv` sites inside any of: `0423A150, 011ABD60, 011BBD90, 08B897F0, 0647E7C0, 03947E20, 025242C0, 0626DF90` = none; `[fs:0]-0x28/-0x3F0` in these functions = none (guard 1 only through callees above).

`INT 41` [R/I]: `03947E20` has two `cd 41` (`03948C8F`, `03948CEF`) at the map-grow labels reached only if the pre-reserve (`sub_3946F30(count)` before each loop) was insufficient; `0423A150` and `011B5490` have allocation-failure `int 41h` paths. These are title asserts on failure, not console sinks [I].

## c. What the native registry replaces and publishes

[R] `skylinevice_prepare_row180_smh` (`startup_row180_smh_bridge.rs`): builds a Rust `SmhRegistry` (effect catalog lookup of the same names, `wave_available`) and a Rust `SmhInstancePool` (capacity from the same config chain), then writes **only** `E67D848=1`, `E676730=wave`, `E676729=0`, `E67672B=0`, `E676650[16]=0`, `E676718/71C/720=frame-255`, `E67672A=2`, and sets the Rust flag `skylinevice_row180_smh_native`. `skylinevice_row180_smh_draw_entry` returns a pointer to a Rust static `COLD_DRAW_ENTRY {effect 0, flags 0, selector 0xFF}` in `rax` at `02524448`/`025244A3` (the only pointer into Rust memory that reaches stock code; transient, not stored in a cell).

Cells left null/zero where stock expects engine objects, and unpatched stock readers (from xrefs, `q1/q3/q6/q7.txt`) [R]:

* `E676388` pool: unpatched readers `0626EC95`, `064DE9E3`, `064DEAF3`, writer-clear `064DEB53`.
* `E6765F8` pointer table / `E6765C8` gen array / `E6765D0..` ring: `00C95D26`, `014C21D9` (`sub_14C1510`, caller of ReserveHairKeyBankSlot), `01CAC79A`, `027D6950`, `05282F8E`, `05C66227`, `05C694AE`, `05C7354B`, `05C73707`, `06289D96`, `0637AD70`, `0637AF2D`, `08B89888`, `08B89C8E`, `08B9E6CE`, `08BA4B96`.
* `E6766C8` modify effect: `00123894`, `030F56FB`, `030F5807`, `030F58F4`.
* `E676688` sim map: `030F314A..030F4DAD` (13 reads), `03947C40`.
* `E6766B8` draw/gen maps: `02608604`, `02AB5724`, `064539ED` (loops over `E6765A0` count, so skipped while empty), warm sites patched.
* Scratch array `E676620`: stock allocates it each frame even natively (`0626E71E` kept), consumers `00924EBF`, `0092BC4B`, `00939E41`, `0637AE1F`, `064565DB`.

All are safe today only because guards keep instance count at 0; any stock change that reaches an instance (hair model spawn) hits a UD2 thunk instead of these null reads. With stock registry running, every cell is a real engine object.

## d. Replacement plan (rework terms)

1. **Delete** (all in `attach_ps5_row180_smh.py` and satellites): the 10 `_GUARDS`, specs `_register`, `_before_resets`, `_pool_read`, the `Row180SmhRow180SmhAnchor19..24` and `NamedScopes86/87` byte checks (they only protect the removed specs), `attach_ps5_row180_smh_draw_entry.py` arms (`02524448`, `025244A3`), the `WarmRetailSmhDrawRecipeTechniques` early-return thunk in `attach_ps5_regular_pixel_arm.py`, and the Rust `startup_row180_smh_{registry,bridge,pool}.rs` plus the export symbols. [I: removing the exports also requires removing their IAT entries in the installer's `_SYMBOLS`.]
2. **Stock then runs** `03947E20` at `0647E19C`. Its console-adjacent dependencies: effect lookups via `03948FC0` -> shared registry serves by hash (smh_sim/pose/gen/draw/modify must be in the mounted FXDB; the old native code already required that) [R/I]; `0299ADE0 LookupClassedFxdbSemanticId` already patched; allocations through the title allocator.
3. **Order** that makes the cells valid before the first insertion [R]: static init `08B3DEA0` zeroes cells; `InitHairResolveEffect` calls `03947E20` (pool `E676388`, `E67D848`, handle arrays, sim/pose/gen/draw maps, `E6766C8`, `E676580/E6765A0`); then `0647E376 BuildHairExtentResourceBank`, `0647E37E BuildHairKeyBanksAndGlobalBuffers`; per-frame `sub_626DF90` allocates the scratch array; instances are created by `0423A150` callers only afterwards. The warm callers of `025242C0` (InitCableEffect, rope, `0642E6F0`, `064D6EC8`) run after in stock, otherwise the retail title itself would fault (AV at `02524347` was observed only because the native owner left the map empty) [I].
4. **Primitives**, each serving every caller (admission by engine args):
   * Existing: grid roots `025D58D0`, structured child `014C9990`, raw views `0135DB40/014CCAA0`, keyed targets `0386A690/0386BC10`, texture family `01BCBCD0/01BC9780` serve guard 9 (`RecreateHairResourceTails`, `08B895E0` 3 banks x2 textures + 2 global root/alias pairs, `040B98F0`). The hair callsite arms at `08B893FD/08B89432/08B8969B/08B896CD/08B896FE/08B89723` become unnecessary once the shared owners are universal.
   * **New owner A, `BindRetailCpuStructuredBuffer 00933580` (compute ctx) and `009252B0` (graphics ctx):** args `(ctx, u16 semantic slot, CPU ptr, byte size, stride)`; stock body calls `00936560`/`001342DE0` then `0092E0D0`/`930790` and writes the slot-valid word at `ctx+2*(slot>>2)+25088`. Console half = encode a buffer descriptor for the slot; native half = copy `ptr[0..size]` into a per-frame host-visible slice (the SMH scratch array lives in the frame arena: bytes `176*E676628` at `E676620`) and bind it as a storage buffer at the slot; size 0 unbinds. SMH readers: `00924EBF`, `0092BC4B`, `00939E41` (all pass stride 176). 41 callers, many unrelated, so this is the shared "transient constants and buffer views" family in `renderer-map.tsv` (`00090520`, `00090C10` are siblings).
   * **New owner B, `MapHairKeyBankWriteSource 0133D230` (universal):** args `(a1=map-owner record whose +0x30 points at the backing record; layout/format fields +8,+0xC,+0x10,+0x3C..)`; console half = backing pointer for CPU writes. Return the persistent host mapping of the native buffer keyed by the record; flush/upload at the consumer (hair key-bank transfer callback `06F684C0`, `CloseHairKeyMapsAndReadGlobalGeometry 06288250`). 22 callers (picker, dynamic ring `0133CA50`, scaleform planes, hair x3 at `0626E7E1/E8AC/E977`); the three hair callsite arms and `startup_row180_hair_key_banks.rs` fold into it.
   * Not new but must stay stock: `02C1DA70/11D75B0/02C21360` memory store (guard 8), `0423A150` and release paths, `sub_8B91B20` sort, camera activation (`019678A0` etc.) which belongs to the generic Phase-3 readers (`00090520`, `011F7180` rollover reserve, `000227E0`).
5. **Consumers not covered by the ten guards** [R]: SMH compute orchestration `sub_30F2970` (13 reads of `E676688`, `E6766C8`, `E676630/640`) -> `EmitRetailComputeDispatchStateFlush_1236D0 001236D0` / compute dispatch `00920B80` (per-caller owners, `RecordScheduledItemComputeDispatch`), draws `02607970`, `02AB5370`, `06453990` (consume the draw map and `E676640` view; patched ripload fences at `02AB54A3`, `06453940..D76`, `00924EE0`, `0092BC6F`, `00939E62` should be deleted under rule 6). They are CPU until they reach the dispatch/draw primitives; with zero instances they do nothing, so the SMH registry swap itself does not need them.

Open limits [I]: indirect calls and vtable calls are not in the closure tooling; `UpdateCameraConstantBinding`, `PublishTransientShaderConstantRecord` have no owner, so any boot where a hair instance is selected will reach them (same as every other view); re-creation of keyed targets on an existing shell (guard 9) depends on the shared owners honouring the previous-generation release branch (`0386BC10`).
