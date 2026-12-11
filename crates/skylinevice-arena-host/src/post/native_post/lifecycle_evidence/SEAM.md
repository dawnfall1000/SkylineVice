# Temporal / exposure lifecycle seam — coherent baseline 7cefa165

Task `t_25a39780`. Evidence is **static**, original retail ELF VA, not a title execution. Base is exactly `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; no legacy mirror merged. No production hooks or recorders changed here. The consumers `t_58f7ef37` and `t_82a5ac51` implement this seam. Authority-document corrections are supplied separately, not applied outside the allowed post directory.

## 1. Closed rotation diagnosis: two distinct events, neither at submission

`history-event.asm` is a contiguous original-ELF decode of `0626AB70..0626AC24`. Pooled read-only IDA independently confirms it (`ida-queries.txt:1–61,156–169`).

* `0626AB94` XORs **one byte** at `BF03ABC` (`AmbientLiveUploadRingIndex`) by 1. This exposure-buffer index is unconditional within this callback; it occurs before the TAA owner test. Cold initialization `064875B0` writes the whole dword to zero. Do not truncate arbitrary title state as an admission policy; preserve the byte operation and coherent scalar snapshot.
* `0626ABA2` loads `B3D2138` (`ActiveReconstructionOwner`). `0626ABC3/ABC6` skip on null; `0626ABC8/ABCF` skip when `B3D2140 != 0`. Only otherwise does **`0626ABD4` call vtable+88**.
* For the TAA2 owner, that slot resolves through `A34C568` to `062ED4E0`: read old byte `owner+1D0`, write `1-old` to `+1D0`, old to `+1D1`. Initialization `062E8040`, P:1829, writes word `0100`: write=0, read=1. Use owner-instance and resource-generation identities as well as indices.
* `B3D2140` is the actual byte copied from temporal input+3C at `03842910`, **not** a GPU-completion indicator. A successful compute, failed compute, successful submit, secondary post invocation or sequence increment does not constitute this callback event.
* Sole IDA incoming reference found: registration `042D704C` loads the callback address, `042D7071` places it in the callback record, and `042D708A -> 0283DB90` registers that record under hash `FD6B9B27`. This is a registered engine callback, not a direct renderer submit call. Original byte `042D704C: 48 8d 05 1d 3b f9 01` resolves to `0626AB70`. `history-registration.asm` starts at the verified direct-call boundary042D7047; the subsequent callback-address store and registration call are contiguous.

**Parent-facing cut:** consume the already-established callback event in the native game-core/render lifecycle. Preserve every unrelated scalar toggle and owner dispatch in the callback. Route only the selected native TAA owner’s slot17 event to native bank advancement, retaining non-native owner semantics. If the callback is replaced as a whole, its scalar effects must be carried at that same event. Do not execute title renderer code with a fake per-thread context. Resolve the 1.002 symbol/body with the normal version-binding system; the original VAs here are evidence, not universal hook offsets.

## 2. Three state machines, not one parity

| State | Initial value / producer | Advancement | Reader / writer identity |
|---|---|---|---|
| Persistent TAA render/output history | resident bank built by `062E8040 -> 062E9890(owner,owner+228,renderWH,outputWH)`; write/read=0/1 | gated callback `0626ABD4` only | recipe6 render history old-read/current-write; recipe0 current render history + old output history -> current output history |
| Transient TAA tuple | roots/view triplets at owner+58/+70 | recipe8 actually records, then swaps (+58,+60,+68) and (+70,+78,+80); clears +88 | result exports seven qwords (+58,+60,+68,+70,+78,+80,+88) |
| Exposure 16-byte buffers | `029936B0`; roots BF03760/68, aliases BF03770/78; both start as 16 zero bytes | unconditional exposure-index toggle `0626AB94`, independent of TAA gate | current j feeds world/post consumers; late post writes buffer 1-j for the next index period |

Normal TAA recording also increments owner+1C8 and writes modulo history at +1B4+4*idx (`062ECB75/7D`); it is a separate CPU sequence publication. Copy-only does not increment it. Never use that counter as GPU retirement.

## 3. TAA bank ownership and initialized footprint

Authority `temporal-detail.md:7–29` is retained except its now-closed rotation frontier. All offsets in this paragraph are owner-relative:

* +228 root / +230 companion: render-size RGBA8 scratch.
* +238/+240 roots, +248/+250 storage aliases: render-size R8 history pair.
* Optional (+15C != 0) +258/+260 roots, +268/+270 aliases: output-size R8 pair.
* +278/+280 roots, +288/+290 storage aliases: output-size primary history. +120 != 0 selects engine format2A/R32_UINT, otherwise table `9DCA7B9[+9C]` (verified index0/1 bytes0A/1A; index2 has integer override). +298/+2A0 are sampled views: explicitly owned only in the +120 arm, otherwise borrowed backing defaults. No double destruction of borrowed defaults.
* +58/+60/+68 and +70/+78/+80 transient roots/aliases/overrides are distinct from these resident banks. `062ECED0` builds an independent **zeroed 128-byte temporary bank record** with the same helper; that call alone does not publish replacement of the resident bank.

Creation `062E9890` passes **no initial-data payload** for history/scratch roots. The `43000000` parameter under +120 is a creation/clear parameter, not a byte span of history texels. Do not claim original GPU contents were recovered. Native first-use is supported by existing `sv-prim/src/startup_reader_first_init.rs` and `startup_prim_texfamily.rs`: newly created images without initial data are registered for owner-clear/default-zero initialization before first native rendering. Require the exact generation/range's recorded initialization receipt (or an actual earlier producer), not merely allocation or a layout transition. This is native initialization policy; it is not evidence that the original opaque allocator had identical first-frame texel values.

That initialization is genuinely needed: local selected CS2644 has `image_sample_lz` at ISA PC368 using the prior render-history descriptor; changing the input reset byte is **not** proof that this memory read disappears. Full selected-history ranges must be valid at first use. Do not mark the write slot initialized merely because its companion view exists.

Lifecycle teardown is `062E9F20` (vslot4), invoked by vslot5 `062BB330` as release then init; owner effect teardown is separately `062E7FF0`. `064B0940` removes/reselects the active owner with release then clear. On resize/reload, withdraw the old CPU publication and publish a new generation only with coherent root+sampled/storage aliases+constants. Keep all old image/view/descriptor/upload and escaped tuple leases alive through their native consumers. CPU reference release is not a GPU fence.

## 4. Input provenance and the two 208-byte blocks

`input176.tsv` is the field-by-field provenance. The source record at `rsp+D90` is copied by `062EAE60`, P:300, with **length176**, not a guessed Rust struct's padded size. The normal mode>=2 path is `03842088..0384223B`, joining `03842810..0384295B`. The code at `03842375..0384261x` is a **different, legacy mode<2 arm**: its load of exposure root `[BF03728+38+8*(1-j)]` is NOT the source for normal TAA input+68. However, the normal mode>=2 join **also** reads that opposite exposure root at `0384288F..038428E7`, immediately before both temporal call arms; this is a real131 access and must not be omitted from retirement. The actual TAA2/TAA2U shader consumer is closed below.

New closure for normal input+68: `03842205` stores r12. Conservative whole-function CFG reaching-def analysis (`provenance.py`) finds only reloads of saved `[rsp+40]`; the only reaching write of that cell is `0383CB43`. Before that, r12 is `[[D6FF320]+8]` at `0383C527/536`, or zero at `0383C657`. Nonzero arm requires `BED1F90[scheduler_index*38+10] != 0` and `[D4E5ED8]+753 == 1` (`0383C4A7..C4D6`). The later +68 store carries that registry identity; it is not an exposure buffer or guessed history wrapper. Other weak-hook arms retain the same static source; hooks themselves are not treated as observed runtime values.

Input+18 is `[[D6FABC0]+8]`; +20 is `[[B3D1858]+8]`; +28 is wrapper `[D6FABE0]`; +30 chooses prior `BF0DE50` bit0's `[BF0E718]+8` registry versus opaque black. These are not interchangeable pointer levels. +A0 uses six **signed-positive dword** tests in the selected per-view row, not normalized feature names. Raw scalar values, widths, floating-point operation order and each source's generation must be preserved.

Constant block A: owner bytes `[B8,188)`, **208 bytes**, published into backing+1E8 (13*16-byte buffer). Preserve all persistent owner bytes plus actual record-time mutations; do not zero unlisted lanes. Record-time layout and effective history-delta compare are in `temporal-detail.md:33–36`, with original ELF compare `062EAEC5..062EAF43` taking precedence over the lossy pseudo-C. Distinguish +120 (constant offset68) from +11C (offset64 effective reset). Preserve sampler LOD bias updates as title-visible native sampler policy.

Constant block B: outer stack `[rsp+14C0,rsp+1590)`, **a separate208-byte record** created only when `B3D2140!=0 || input+3E==1`. `03842991..03842A80` fully initializes this span (overlapping zero stores, -1 sentinel, scalar3, constant vectors and render/output WH/inverses), then `03842AA5` publishes it through slot B3D3156. It is not owner+B8 and must not overwrite A. Later exposure uses another **240-byte** stack record at the same stack address/program interval; lifetime aliasing of stack storage is not constant identity. Keep separate immutable ring leases per recorded use.

Result: two overlapping32-byte copies at offsets0 and18 initialize **[0,38)**, exactly56 bytes. Output qwords map to owner+58,+60,+68,+70,+78,+80,+88. Caller record capacity64 does not initialize [38,40). Preserve only seven fields; do not mint an eighth zero field. Copy-only `062ED320` samples/copies **previous history into output** (destination +88 or fallback+58; source +298[read] variant7, or +278[read] image-copy path), then the caller exports the same56 bytes. It neither writes history nor advances the bank. Nested variation1 gate inside normal producer: input+3E==0 && input+60==1; outer variation2 gate above is separate.

## 5. Actual exposure creator, initialization, writer and destructor

The historical label `RecordExposureAdaptationCompute` on `01FED3A0` is misleading: its effect is **postfx_lut**, set by `029A0700`; primary root+40648/alias+40656 is a33³ LUT from `03F709C0`. `CD260F8` is a LUT publication, not evidence of exposure feedback. Its sampled 2x2 history input comes from the separate luminance bank.

Actual chain: `03FCFED0 -> 03864D90 -> 03868C30 -> 01BC5CB0 -> 029936B0`. On ordinary pthread path, `03864E14/2E` supplies **BF03728** as the luminance bank receiver. `038651DA`'s pthread_self==-1 path instead uses a stack-local bank and a9=1; do not hardcode BF03728 for that independent request. `01BC5CB0` calls029936B0 only when `a6|a7` (caller a9 | (a10^1)) is nonzero.

| Bank-relative cells | Real object / initialized bytes | Consumers |
|---|---|---|
| +08/+10 roots; +18/+20 aliases | two2x2 engine-format02/RGBA32F images. Init payload64 bytes from ELF9DC8D30..9DC8D70, supplied to both creators029937F0/02993842 | end000F22A0 recipe23 writes one, chosen by scheduler index+58/+5C; previous image is sampled. `01FED3A0` samples current scheduler-selected root in LUT bake. Not exposure16B buffer parity. |
| +28 root/+30 alias (BF03750/58) |5x1 engine-format02/RGBA32F summary target; creation passes no data payload | final luminance downsample + optional histogram path writes it; post/LUT/tonemap consumers then late exposure kernel read it |
| **+38/+40 roots; +48/+50 raw aliases** |**two typed buffers, count1 stride16, initial [0,16)=zero**. Exact zero store029938AC, calls029938F3/0299395D, publications029938FC/02993966, view publications02993927/02993989 | global frame binders consume index j and sometimes1-j; late exposure CS49 reads first dword of j, writes all16 bytes of1-j |
| +58 root (BF03780) |1*16 structured override, initial four binary32 **1.0** words (02993980..029939D7) | explicit override paths0322A68A,0649107F,064914CC ->0091E330 bypass the pair |
| +60/+70 roots; +68/+78 aliases |two256*4-byte histogram buffers, each initialized [0,400)=zero; lazy creation only when null | histogram clear/fill/reduce passes, not a double-sized exposure record |
| +80 root/+88 alias |1x1 format02/RGBA32F, initial16 zero bytes passed in creator data record | histogram reduction publishes summary before exposure when that path is selected |
| +350/+358 (BF03A78/80), +360/+368 (BF03A88/90) | **title-mode5-only** roots/default aliases:5x1 format29 and1x1 format02 respectively; calls02993EFD/02993F5C, no initial-data payload | PSSR-only auxiliary paths including recipe17; native mode6 does not dispatch17, but title-selected creation/destruction still carries separate native owner generations |
| +370 root/+378 alias (BF03A98/A0) |1*16 typed buffer, initial16 zero bytes, creator accepts old root for reuse | histogram reduction auxiliary output; separate from pair |

Effect is `[bank+90]`, selector byte+98, actual name `avgLuminanceCompute`, technique hash **B71584AA**. Do not replace it with a named guess from the unrelated LUT body. Cold state `06486730`, P:463–494 zeros bank cells and exposure index. Resource initialization sets B3CF898=1; completed000F22A0 clears it at000FB089. It is used in the luminance reset constant as `(B3CF898|input+40)&1`, not as exposure-index advancement.

Destructor: `03865290` calls `03865B70(byte(a1)^1)`. It first destroys pyramid levels; only if that argument is nonzero does `03865B70` call/tail-transfer **03865E40**. In the rebuild call from03864D90, `a1` is the **raw E3BDD41 byte**: zero causes full-bank destruction/recreation, nonzero preserves persistent feedback while pyramid levels can change. This is only the resize/rebuild arm, not universal conditional destruction. Full teardown destroys +48/+50 views **before** releasing +38/+40 roots and clears each cell (`03865F2A..038660DA`). It likewise releases both2x2 image roots/aliases, override buffer, histogram buffers,1x1 summary and+370 root/alias; effect pointer+90 is cleared. CPU release may occur while native work is outstanding: retain old native generation independently.

**Unconditional full shutdown path:** pooled IDA `mode-reset-ida.txt` identifies containing function064B1C60 as `ShutdownRetailPostFxResources`, not a mode-change callback. At064B3518..3531 it clears B3D2128 and releases/nulls active reconstruction owner through vslot4. At064B354C/3553 it passes callback064B0930 to062B4570 (`ReleaseRow179PostFxHistoryTargets`). The latter releases its own resources and, at its final `if(a1)return a1()`, calls that callback **immediately**; it is not queued. The thunk is `xor edi,edi; jmp03865290`, so03865B70 receives1 and runs full03865E40 independent of E3BDD41. Withdraw and retire both TAA and exposure generations at these shutdown events. A later renderer cold-init/rebuild has to supply a new creation publication before recording; do not resurrect shutdown resources or infer recreation from a selector alone. Actual same-owner mode-change/reselect is separately064B0940:84–113; it invokes old vslot4, selects owner, invokes vslot3, then the ordinary bank rebuild. The `a6|a7` creator gate still applies on every call.

## 6. Branch-qualified late exposure accesses and final consumer boundary

Ordinary post reaches `03856948`: ordered `view+210 > 0.0` takes the explicit-value arm at0385875E, otherwise the automatic arm. NaN follows the non-positive/automatic path, as x86 `ja` after `vucomiss` is required. This is **not** the temporal mode test.

Automatic arm:
1. Build distinct240-byte constants. Samples summary `BF03750`; concrete binding at03856A99..03856AFD uses wordBF037CC (bank+A4), class0 hash40D6CB7B, and summary default sampled view.
2. Select relative recipe15 when evaluated title mode<2 or mode6; recipe16 for >=2 modes other than6; recipe17 only on mode5 PSSR arm, which also binds BF03A90. Exact selector code03856B08..03856B81 plus out-of-line038581AB..03858262 and038583A5..038583EE. When E3BDD41!=0 or B3D2128==0, the slow selector queries capabilities and uses E0E7650==1 && (B3D212C&10)!=0 for the PSSR-mode branch, rather than directly testing B3D2130==5. For native policy5→6, recompute native algorithm selection as recipe15; never emulate recipe17 or silently force title mode cells.
3. Set destination alias `[BF03728+48+8*(1-j)]` at03856CED,133 write access at03856D3A, bind class1 hash268B3496 through wordBF037D4 at03856D5E..03856D92.
4. Bind current exposure root `[BF03728+38+8*j]` through wordBF037F0, class0 hashE7EB5E33, at03856E02..03856E5E. Dispatch selected mounted recipe **1x1x1 at03857016**.

Explicit-value arm (view+210>0) builds constants from +214 and+224/+228, writes the **same1-j destination** at0385885F, selects recipe18 at03858952 (18*24=1B0), and jumps into the common compute dispatch tail. It does not sample the current exposure pair or the summary image in the selected shader. This arm also exists in phase36 (`03180380`, gate BED2284==0), but there it writes the alias for **j**, not1-j; after encoding, BED2284=1. These two writers must not be collapsed.

### Selected stage proof (local reference catalogue, not a1.002 live capture)

`stages.py` reads F:/GTAVIPS5/shaders.rpf's SGD5 member at40000 lengthE900DBF; slice hash `e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9`. Manifest pins wrappers/code. Private CPU disassembler built from coherent sources; no GPU or shader execution. Side-record offsets called `dword` in old inventory are actually **qword offsets** (native_pass_slots.rs29–35), so multiply by8, not4.

| Recipe / selected CS | Actual memory instruction / semantic | Exact exposure extent |
|---|---|---|
|15 /48 |image_load PC28 uses summary descriptor from SRT+10 (hash40D6CB7B); buffer_store_dwordx4 PC84 uses SRT+50 (hash268B3496); constants pointer SRT+80 (hash39169F08) |writes[0,16), no old-exposure data load even though CPU binds it |
|16 /49 |s_buffer_load_dword PC44 uses old exposure descriptor SRT+00 (hashE7EB5E33); image_load PC30 uses summary SRT+10; buffer_store_dwordx4 PCCC uses destination SRT+50; constants SRT+80 |reads old[0,4); writes destination[0,16) |
|18 /51 |constant scalar reads PC10/18, buffer_store_dwordx4 PC40 through SRT+00 (side9 hash268B3496) |writes[0,16); no prior exposure or image read |

CS48/49 side8 also lists secondary sampled input37847962 and PSSR UAVD43E2341. These are **not read/written in CS48/49**. A side-record declaration or stale slot is not shader liveness. Native mode6 does not need emulated PSSR to satisfy this shader. Native write receipts cover all16 bytes, not4 merely because smooth reads one lane.

### Normal temporal exposure read: closed through the common shader block

`0654D070`, P:1493–1496, registers C036B20 as class0 hash **DAAF2AC8** and C036B22 as class0 hash **38166770**. `0091E330(0)` binds rootj to the first and root1-j to the second. The mounted common side record `[3040,3288)` has tableA entries at qword8/14 (byte40/70), respectively. TAA2 andTAA2U each reference it as side index1; do **not** inspect only their per-pass side2/8, which omit these common bindings. Stage metadata side-index bytes+58 and the existing native pass user-layout join place this block behind SGPR0 and the per-pass block behind SGPR2.

* TAA2U CS2646: descriptor read at ISA PC00A0 from[s0+40], data `s_buffer_load_dwordx2` at00C4 reads currentj[0,8). Descriptor at12EC from[s0+70], data `s_buffer_load_dword` at12FC reads opposite1-j[0,4).
* TAA2 CS2640: descriptor PC0050 from[s0+40], data0090 reads currentj[0,4), later16A8 reads currentj[4,8); descriptor0420 from[s0+70], data07D8 reads opposite1-j[0,4).
* These are actual normal recipe0 resolve consumers inside062EAE60, not a fictional input176 field. Original outer038428E7 read131 marks the opposite root before invocation; the normal shader evidence supplies the missing numeric-load identity. Copy-only does not imply the resolve executes, so preserve its CPU access declaration conservatively without claiming a nonexecuted CS read.

**Last-consumer meaning:** there is no one global "last reader PC" for a persistent feedback bank. `0091E330(0)` publishes descriptors for rootsj and1-j (C036B20/C036B22), and numerous world/secondary/hair paths can issue real shader reads after binding. `reader-frontier.tsv` enumerates direct root consumers and resource visitors. On the automatic smooth branch, the *terminal explicit local feedback read* is CS49 PC44 in dispatch03857016. It consumes rootj; write1-j requires WAR ordering after **all prior selected consumers of1-j**, including same-frame TAA2U/TAA2 resolve reads (CS2646 PC12FC /CS2640 PC07D8), previous-frame or asynchronous work, not just this CS49 read. Mode6 recipe15 and explicit recipe18 have no feedback read in the selected kernel, but must still wait on older consumers of their destination. Scene readers after the next0626AB94 consume the newly produced bank. Neither callback return, title job order nor a stock label proves those GPU operations complete.

Implementation-ready retirement rule: acquire each backing+range+generation+lease atomically. Register all actual selected shader reads/writes against the existing native access tracker. Additionally treat **every pair bind** (0091E330 choke point and direct bypasses) and every explicit23F890 resource-read declaration as a conservative leased read covering the bound buffer range through the associated recording/accepted segments. Binding can over-approximate shader liveness; it must never be dropped while that liveness is unproved. This rule protects overwrite as well as destruction, including the normal038428E7 opposite-index read. Retain the publication through all bound/escaped native references; union **every outstanding writer and reader completion dependency** before overwrite/reuse. Releasing the bank's CPU owner removes only its registry/owner references. Destroy storage only when no escaped/bound lease survives and all accepted native command segments referring to it have completed. A missing read join cannot be replaced with a guessed "last PC"; preserve the whole leased frame dependency until the exact recorded access set is available.

## 7. Implementation interface and integration order (no context mirror)

The companion output diagnosis fixes the shared PostFrame interface in `native_post/diagnosis/interface.md` (consulted SHA256 `64cd78cf371b9a0d1291e680db77bdf47259314f1a0a17f0dfc0312895383c43`). **Temporal implementation t_58f7ef37 owns frame_contract.rs and temporal/exposure state; output implementation t_82a5ac51 only consumes it from output_record.rs/blur_record.rs.** Parent/integration owns chain/mod/installers. The nested lifecycle records below refine `PostState.temporal_state` / `PostState.exposure` and their ResourceAccess/command-segment receipts; they are not a competing PostFrame or another registry. Fields are design requirements, not existing compiled API claims. No mismatch with that companion interface was found. Pair-bind conservative retention supplements selected shader access liveness; it does not require binding every unused declared key.

Use native records (names are design decisions for both implementers, not existing API claims):

```
TemporalLifecycleKey { owner_instance, view_id, resource_generation, device_epoch }
EngineBankEvent { callback_registration: FD6B9B27, event_serial,
                  exposure_index_before, raw_B3D2140, selected_owner_identity }
LeasedTemporalBank { key, read_index, write_index, render_pair,
                    optional_pair, output_pair, sampled_aliases,
                    first_init_receipts, persistent_constants_A }
TemporalInvocation { selection:{title_mode,native_mode}, input176_provenance,
                     constants_A_208, nested_constants_B_208_if_selected,
                     source_tuple7, resources_with_ranges_and_leases,
                     mounted_readiness_and_selected_accesses, command_segment }
ExposureInvocation { bank_generation, frame_index_j, title_mode, native_mode,
                     automatic_or_explicit, constants_240,
                     summary_if_read, current_if_read, destination,
                     selected_recipe, actual_accesses, command_segment }
RecordedTemporal { initialized_result7, cpu_sequence_delta, retained_leases,
                   accepted_segment_receipt }
```

* Parent snapshots title policy and native algorithm policy separately. Mode6 chooses the engine producer; owner init selects TAA2 when renderWH==outputWH, otherwise **TAA2U** (`062E8040:259–264`), technique688111F6. Recipes6/0/8 are prepare/resolve/optional sharpen. Local selected CS2644/2646/2645 are actual engine programs, not a PSSR wrapper. Equal-extentTAA2 uses CS2640.
* A new bank generation cannot inherit previous generation initialization, counter receipts or escaped result aliases merely because the address is reused. Keep owner-instance identity through reconstruction.
* The exact callback advances persistent indices. A draw/dispatch receipt publishes initialized outputs and the normal CPU sequence only after the actual operation was encoded; copy-only publishes56 bytes without normal sequence. Submission changes GPU dependency state, not engine indices.
* Resource owners provide precise image-view effective usage, format/range and coherent generation. Keep raw engine wrapper versus backing versus sampled/storage alias identities explicit. Do not allocate a parallel final-target registry.
* PostFrame must carry source/result tuple7, selected leased bank/resources/accesses and actual accepted command-segment receipts, not only view/mode or a parity number. Never roll back already accepted command prefixes when a later suffix fails. A recorder which failed before writing cannot publish initialized output or rotate history as compensation.
* Preserve normal primary E7BBB58[index], BF0E1D0 working post, HDR/secondary output and AFAEDF8/v205 overlay distinctions. Lifecycle does not redefine output composition. Required PO refusals stay until the actual selected output recorder exists.

Vulkan API basis (consulted official synchronization chapter and vkDestroyBuffer00922): use read-after-write memory dependencies from compute writes to actual next shader reads; write-after-read execution dependencies before slot reuse, and completion+lease retention before destruction. Existing native resource/access/frame owners implement those operations. This seam supplies semantic hazards, not an untested blanket barrier or a claim that layout transition initializes contents.

## 8. Closure, limitations, and acceptance boundaries

Closed here: exact history callback, conditionality and original continuation; independent exposure-index callback; actual exposure/luminance creators including title-mode5 auxiliaries, initial byte ranges, rebuild-preserve and unconditional shutdown destructors; automatic/explicit writers and stage-specific exposure accesses; local terminal smooth feedback read and actual normalTAA previous/current exposure reads; conservative bind/read-declaration lifetime rule for persistent reader sets;176B provenance with newly resolved+68; separate208B and240B constant lifetimes;56B tuple footprint; mode6TAA2U versus PSSR selection.

**Blocking integration obligations, not missing static lifecycle diagnoses:** each live mounted1.002 stage must match its own readiness/publication identity and real resource owner; chosen world/secondary/HDR values come from the parent, not the reference1.0 catalogue; actual native access/initialization and completion receipts must be wired by the implementation tasks. None was executed or demonstrated here. If an implementation cannot supply a selected resource's actual access receipt or an initialized range, that selected recorder remains blocked; do not invent a completion value, silently skip, or call this T5/gameplay acceptance. No claim is made that every world shader binding C036B20/22 was individually traced to its final numeric pixel use; untraced binds and direct read declarations are deliberately retained as conservative readers for the full recording lifetime, so they cannot escape the retirement set. The normalTAA2/TAA2U numeric exposure load identities are now explicit. This is a safe lifetime design, not a guessed scalar last-use event.

No title/GPU/window/test workloads were run. Only read-only binary analysis and an isolated sv-shader disassembler build were performed. Canonical IDA names were **not** mutated; queued names are an artifact for its single writer.
