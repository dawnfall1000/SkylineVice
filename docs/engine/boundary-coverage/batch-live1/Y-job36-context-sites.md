# Y: render job 36 (`03180380`) renderer-context sites and import frontier

Static map, read-only. ELF VA = objdump VMA of `_decomp/ps5-retail/eboot.elf`; body `03180380..03187FEC` (the `int3` padding starts at `03187FED`; later `0318xxxx` text belongs to other functions). Evidence tags: **[R]** read from disassembly / Hex-Rays `target/pseudoc/03/03180380.c`, **[I]** inferred. Job 36 = `BeginRenderPhaseJob(a1,36,1)` body, `RenderPhase36_RunJobBody` / `ProcessDecalHitDetectionPass_Candidate` (record VA = E9 thunk `03180370`).

## 1. Summary

- 104 `mov reg, fs:[0]` loads in the body [R]: 26 with `[tp-0x28]` (renderer context) directly, 2 with `[tp-0x3F0]` (second, null-checked context), the rest are other TLS cells (`-0x3F8`, `-0x144` frame-phase bytes, `-0xF0` flag word (`&6` profiler/validation gate), `-0x20` viewport-scope word, `-0x12C8/-0x12D0` TLS scratch). Full list in appendix A.
- Context-field traffic [R]: 65 `mov byte [ctx+0x12124],1` pending-byte stores (43 feed `0023F890` brackets, 15 feed the dispatch tails, 7 feed the async/AGC and render-target blocks); 34 `ctx+0x39C0` class-1 constant binds (the faulting `031805C6` is the first); 2 `ctx+0x5540` and 15 `ctx+0x40`/`0x6200` slot binds; 15 `ctx+0x12198` stage selects with their `ctx+0x10` bound-stage compare; 15 inline dispatch tails (`ctx+0x12124` store, `00920B80`, command-buffer space check reading `ctx+0x12118/0x12138/0x1213C/0x12140`, `01315870`, `011F7180` rollover); 8 `ctx+0x125D8` clears; render-state shadow writes (`0x1221C/E`, `0x1222A/C`, `0x123B0..3`, `0x125D1/2`, `0x121E8..0x12268`); 3 AGC imports; ~97 `call 0` import-slot hook stubs.
- **What already lowers** (installers): the whole-callee entry cuts below, the `03182CE7` clear, `03182D12` (`08542A00`), `031840D0` runner scope, `03184B3A` ambient arm and the C25 owner `000B55E0` (call `03185218`). **Nothing lowers the inline context code**: `031805C6` and the 14 other C1/K/T/select/tail templates (section 3) run stock against `ctx = 0` and fault on the first indexed store/compare.
- The body is built from five repeated inline templates (section 3) plus ~20 one-off sites. Templates map 1:1 onto already existing native entries (`skylinevice_hair_select_pass / _bound_stage / _bind_stage`, null-ctx `00920B80`), so the lowering is a set of window cuts, not a new owner.

## 2. Context field map used by this job [R unless marked]

| ctx offset | access | role |
|---|---|---|
| `+0x20` | `or [ctx+0x20], bit` | slot dirty mask: C1 `0x10<<(id&3)`, K `0x1000<<(id&3)`, T0 `1<<(id&3)`; `or word [+0x20],0x1011` at `03180A79`; bit 40 `0x10000000000` or'd at `03180AF9..B1E` (both contexts) |
| `+0x39C0 + 8*(id>>2)` | cmp/store | class-1 constant slot table ("C-table"); value = native resource record, id = a 16-bit semantic word in a global |
| `+0x5540 + 8*(id>>2)` | cmp/store | constant-slot ref table K; followed by `009308D0` (ReplaceLegacyConstantSlotRefAndRelease) and `word [ctx+0x7080+2*i]=0` |
| `+0x40 + 8*(id>>2)` | cmp/store | texture slot table T0; followed by `0092E0D0` and `word [ctx+0x6200+2*i]=0` |
| `+0x10`, `+0x12198` | stage select | `+0x12198` = selected pass record (`effect+0x1B0 + 24*bextr(...)`), `+0x10` = bound stage; dirty `+0x20` bit and `[ctx+0x10]` rewrite on stage change [I: same pair as hair select A/B in `attach_ps5_hair_region_cuts.py`] |
| `+0x12124` | `mov byte,1` | pending/bookkeeping byte before every `0023F890` and every `00920B80` |
| `+0x12110`, `+0x12118`, `+0x12138/0x1213C/0x12140` | read | command-buffer segment index, current DCB packet word, wrap/space counters (console space check in dispatch tails) |
| `+0x125D8` | `mov qword,0` | pending-state clear before `085425C0` (8 sites) |
| `+0x1221C/E/0x1228C/E`, `+0x123B0..3`, `+0x1222A/C`, `+0x125D1/2`, `+0x12574`, `+0x121E8..0x12268`, `+0x121B0`, `+0x48BE0/8`, `+0x12191/0x1218D+`, `+0x1E230/8`, `+0x1E398/0x1E3B8/0x1E838`, `+0x12610`, `+0x12230` | state shadows / label ring / marker stack | see section 4 |
| `+0x368A8..0x368D0` | read (not a console field) | native-side item record copied at `03181C25..C69` (`[r13+...]`, r13 = item pointer) |

## 3. Repeated inline templates and their lowering

Existing pattern to copy: `attach_ps5_hair_region_cuts.py` (`null_skip_thunk`: `test ctx,ctx; jz resume; <stock>; jmp resume`; stage-select thunks; dispatch-tail cut 06F6EDC6). All windows must be whole instructions, byte-checked, no TLS-shim `mov reg,fs:[0]` inside, no inbound branch into the interior.

### 3a. Class-1 constant binds (`ctx+0x39C0`), 17 sites
Template [R]: `movzx eax,word [IDWORD]; test rax,rax; je skip; mov edx,eax; shr edx,2; mov rcx,[VALUE]; cmp [ctx+8*rdx+0x39C0],rcx; je skip; mov [..],rcx; and al,3; mov ecx,0x10; shlx rax,rcx,rax; or [ctx+0x20],rax`.
Lowering: this is the compute-item "bind CPU array / null-ctx bind into native bind tables": null ctx -> call `skylinevice_item_bind_cbuffer(image, id_word, value_ptr)` (native bind table keyed by the semantic word, same table the `0023F890`/item entries fill), resume at `skip`. Live ctx replays stock. Window = load of `[ctx+8*rdx+0x39C0]` compare through the `or [ctx+0x20]` (first cmp VA below, window start is the `cmp`).

| compare VA | semantic-id word | value cell (resource record ptr) |
|---|---|---|
| `031805C6` (**the live1p fault**) | `0BF037D4` | `[r12+8*[0BF03ABC]+0x48]` (r12=`0BF03728`; per-lane constant record) |
| `0318198E` | `0BE453F4` | `0BE459C8` |
| `03181BC2` | `0BE453F4` | `0BE44CE0` |
| `03181C03` | `0BE453F6` | `0BE44CE8` |
| `031821AF` | `0BE4546A` | `0BE459D8` |
| `0318245F` | `0D51B9A8` | `0D51BA20` |
| `03182929` | `0CD80604` | `0CD80610` |
| `03182E77` | `0CDA403E` | `0CDA3FC8` |
| `03182ED0` | `0CDB53B0` | `0CDB53A8` |
| `03182F29` | `0CDA4040` | `0CDA3FD0` |
| `031834B7` | `0CD80604` | `0CD80610` |
| `031837DE` | `0CD80604` | `0CD80610` |
| `03183AAF` | `0CD80604` | `0CD80610` |
| `03183AE9` | `0CD80602` | `0CD805F0` |
| `0318421F` | `0D0B517E` | `0CD805E8` |
| `03184E11` | `0C37AB10` | `[r15+8]` |
| `031868A7` | `0BF0309E` | rbx (loaded just before) |

(Each ID word is a global 16-bit semantic slot code; the semantic meaning of each word is **[I]** inferred from neighbours (ambient/hit-detection/trail/decal item constants) and not independently named.) Install status: **none** [R: no installer lists any of these VAs]. The ambient uniform at `03184B3A` is the only decal-side constant already native.

### 3b. Slot tables K / T0 (`ctx+0x5540`, `ctx+0x40`)
Template: `cmp [ctx+8*i+TBL],val; je; mov [..],val; or [ctx+0x20],mask; call 009308D0 (K) | 0092E0D0 (T0); mov word [ctx+2*i+0x7080|0x6200],0`. The leaf `009308D0` / `0092E0D0` are already entry-cut with a null-context arm (`attach_ps5_slot_ref_continuations.py`: `rdi != 0` only), so the sole fault is the inline `cmp`/store/`or` before the call.

| VA | table | id word | value |
|---|---|---|---|
| `0318140D` | K `+0x5540` | `0D51B9A2` | rbx (native ref) |
| `03184D5D` | K | `0C37AB02` | `[r14+8*rax]` after `0021EC00` |
| `031817F7` | T0 `+0x40` | `0BE45430` | `[rax+0x28]` |
| `03181C79,CC2,D0C,D5C,DAC,DFC,E4C` | T0 | `0BE453BC,BE,C0,C2,C4,C6,C8` | `[reg+0x28]` of each texture record |
| `03184DC6` | T0 | `0C37AB08` | `[rax+0x28]` |
| `03186A93,AE2,B31,B80,BCF,C1E` | T0 | `0BF03090,92,94,96,98,9A` | `[rcx+0x28]` |

Plus unconditional `mov word [ctx+2*i+0x6200],0` clears at `03182B63, 03182FE1, 0318344C, 03183741, 03183B4E, 03184DF1, 03186FCF` (wrapped by `0092E0D0` calls whose source id is a register).
Lowering: null ctx -> `skylinevice_item_bind_texture(image, id_word, record+0x28)` / `..._bind_constant_ref` with the existing item bind table; skip the `or`/word-clear/call. Install status: none.

### 3c. Stage select + bound-stage compare (`ctx+0x12198`, `ctx+0x10`), 15 sites
Store VAs: `0318063A, 031819E1, 03181EB0, 03182257, 031824B0, 0318299E, 0318303C, 03183509, 03183831, 03183B89, 03183EBC, 0318428F, 03184E6F, 03184F2D, 03187017` [R]. Each is `mov [ctx+0x12198],rax` (rax = pass record computed from `[rbx+0xC68]/[rbx+0xC70]/[rbx+0xC60]`, `bextr`, `+0x1B0`), then `mov rcx,[ctx+0x10]; cmp rcx,rax; je done; ...compare Dh/Dx/E0/E8 shader-stage hashes...; mov [ctx+0x10],rax; or [ctx+0x20],rdx`.
Lowering: identical to hair select A (`skylinevice_hair_select_pass(rax)` / `skylinevice_hair_bound_stage()` / `skylinevice_hair_bind_stage(rax,rdx,image)`, rejoin as in `attach_ps5_hair_region_cuts.py`), re-keyed to the decal item's stage; null arms save/restore all registers and flags. Install status: none for job 36 (hair cuts only cover `06F6E5ED/06F6E933`).

### 3d. Inline dispatch tails (15 sites)
Template: `mov byte [ctx+0x12124],1; call 00920B80; mov r12,[ctx+0x12118]; test [r12],0xC000000; jne JOIN; ...space check on +0x12138/0x1213C/0x12140...; 01315870 (WaitRendererWorkerSemaphoreOnce); 011F7180 (RolloverRendererCommandContext); JOIN`.
Lowering (same as hair tail `06F6EDC6`): null ctx -> keep the stock `call 00920B80` (already the native null-context item dispatch, row188/189 `startup_projected_decal_dispatch` and `skylinevice_item_select_dispatch`), skip the store and the console space check, resume at JOIN. Live ctx replays stock.

| store VA | call `00920B80` | JOIN (the stock `jne` target) |
|---|---|---|
| `03180795` | `0318079D` | `031807EF` |
| `03181B54` | `03181B5B` | `03181BAA` |
| `03182023` | `0318202B` | `0318207D` |
| `031823C4` | `031823E0` | `03182432` |
| `031825EC` | `031825F4` | `03182646` |
| `03182C26` | `03182C2E` | `03182C7D` |
| `031831F7` | `031831FF` | `03183251` |
| `03183662` | `03183670` | `031836C2` |
| `03183998` | `031839A6` | `031839F5` |
| `03183D5E` | `03183D66` | `03183DB5` |
| `03184015` | `03184023` | `03184075` |
| `031843EA` | `031843F2` | `03184444` |
| `0318507C` | `03185083` | `031850D2` |
| `031851BA` | `031851C1` | `03185210` |
| `03187160` | `03187188` | `031871DD` |

(`03181B5B` and `031823E0`: the store is further up; confirm no inbound branch before cutting.) Install status: **none**. The `01315870` / `011F7180` calls (`03182C93/CB2`, `03183294`, `03183A1C`, `03183DCC` ...) sit only inside the skipped region, so they need no separate lowering.

### 3e. `0023F890` bookkeeping brackets (43 call sites)
Each is `mov rdi,[tp-0x28]; ...; mov byte [rdi+0x12124],1; call 0023F890(rdi, 1, record, 0x85/0x9C/...)` (F5 family, census `inline-console-census`: job 36 has 43 F5, 3 F7). The byte store is the first ctx touch and faults; the `0023F890` entry itself is chained into the native state-block thunk (`attach_ps5_render_state_publish.py` / `arena.py` ~4776).
Lowering: `NULL_SKIP` window (`test ctx,ctx; jz resume`) over `mov byte [ctx+0x12124],1` as for the 44 hair sites, and for null ctx call the context-free bridge `0023F890` is already reached by the hair cut (`skylinevice` S1 bridge). All 65 `0x12124` store VAs [R]: `03180576 03180795 03180840 031808B7 0318134A 03181376 031813ED 03181712 031817BE 0318185C 031818A4 0318195E 03181B54 03182023 031820D5 0318213A 0318217E 03182201 031823C4 031825EC 0318268A 0318282D 031828DE 03182C26 03182D66 03182DC9 03182E2C 031831F7 03183305 0318336C 03183486 03183662 031837AD 03183998 03183A7E 03183C30 03183D5E 03183E28 03183E70 03184015 031840AE 031841D4 031843EA 031844C3 03184B75 03184BBF 03184C8B 03184CDE 03184D28 0318507C 031851BA 03186674 03186882 031868FA 03186941 03186988 031869CF 03186A16 03186A5D 03187160 03187473 03187AB1 03187C0E 03187DEB 03187E17`. The 15 dispatch-tail stores (3d table) are lowered together with their tail; `03186674` pairs with `ctx+0x1222C/0x123B2` (section 4), `03187AB1/03187C0E` are the async-compute block. Install status: only `03184B3A` (ambient, sets the byte natively) is handled; `03182CE7` is the separate `0x125D8` clear. The remaining stores are **not** lowered.

### 3f. `ctx+0x125D8` clears (8)
`03182CE7` (`DecalJobPendingStateClear`, lowered by `attach_ps5_hair_region_cuts.py` NULL_SKIP) and `03183275, 031836C2, 031839F5, 03183DEE, 03184075, 03184463, 0318448C` (the others are **not** lowered; same `mov qword [ctx+0x125D8],0` window, same NULL_SKIP thunk, flags dead before `085425C0`).

## 4. One-off context sites

| VA | what | status / lowering |
|---|---|---|
| `031803C3, 031803E9` | `BindRenderPhaseDefaultState 011E6BB0(ctx=[tp-0x28])` at job begin (+ `BeginRenderPhaseJob 011F6070` earlier) | `011F6070` entry-cut (`attach_ps5_render_phase_cuts.py`); `011E6BB0` **uncut**: reads/writes ctx, needs a null-ctx entry cut (same shared native pair as begin/end, or a context-free default-state bind) |
| `03180408` / `3180B5F` / `31809A5` | `SwitchRetailLegacyCommandRange(ctx,21/22/...)` + `01208090/01209E40` rotating rows | `011F5120`, `01208090`, `01209E40` entry-cut; fine |
| `031804D7..0318051B` | `00090520` publish of the 0xF0-byte record `[rbp-0x760]` + `009308D0` + `mov word [ctx+0x7080+2*r15],0` | callees cut; the `word [ctx+...]=0` store is inline: NULL_SKIP |
| `03180555..0318058A` | `0023F890(ctx,1,rec,0x85)` | 3e |
| `03180599..031805E4` | first C1 bind | 3a (**fault**) |
| `031805FE..03180764` | stage select | 3c |
| `03180773..031807EF`, `03180957`, `03180924` | `0x12110` segment index reads, dispatch tail | 3d; `0x12110` read at `0318093B/6E, 031826C9, 03187B1C` is the command-segment index used by label ring (null: skip with the surrounding AGC region) |
| `03180983..03180C0C` | pass end: `53C1F80/53C2350/53C1560` (sub_), `RenderPhaseContextEndAndPublishTicket 053C3D40`, `0021ECF0`, `FlushRenderPhaseFrameConstants 01202760`, `0249EF50`, `ctx+0x1E398/0x1E3B8=0`, `or word [ctx+0x20],0x1011` (`03180A79`), `ctx+0x12192` | `01202760` cut; `053C1F80`, `053C2350`, `053C1560`, `053C3D40`, `0249EF50`, `0021ECF0` **uncut** and take the context: need null-ctx entry cuts (shared `EndRenderPhaseJob 011F61E0` pair covers the begin/end pair only). Inline `0x1E398/0x1E3B8` stores `03180A6B/A72` and the `or word [ctx+0x20],0x1011` `03180A79` need NULL_SKIP; same at `03180BF8/BFF` |
| `03180A84..03180C96` | `fs:-0x3F8` / `-0x144` frame-phase byte arrays (`0E3D1BE0` array writes `0xFFFFFFFF`), then `or [ctx+0x20],0x10000000000` for ctx (`03180AFF`, null-checked) and for `[tp-0x3F0]` ctx (`03180B1E`, null-checked) | context-free CPU arrays (stock runs); both ctx writes are already null-guarded in stock |
| `03180D4C..03180DDF` | marker stack `ctx+0x12191` / `0x1218D+`, `lea [ctx+0x12610]`, `ctx+0x1E838`, then **AGC #1 `sceAgcCbReleaseMem` @ `03180DDF`** (6-arg, label `0x65555136`, value 1, addr from `0E3BEE18/0E3BEE0C`) and `03180E29` pop | AGC import site `agc-callsites.tsv` `03180DDF` (not patched). Lowering: guard window from `03180D4C` (`cmp [0E3F5374],0x65555136`) to `03180DE8` on null ctx: log-once, skip (native recorder owns labels via the item/pass record; the marker byte is console-only) |
| `03180DF6..03180E6D` | `[tp-0xF0]&6` gate -> `DecalHitDetectionPassContextGroupRun 0025B260(flag)`, `ActivateCameraForRendererWorker 00136AE0(&0DCC8350+0x730*[0E6B6FEC],1)` x2, `01972560` | `-0xF0` bits are profiler/validate gates [I]; `0025B260`, `00136AE0` (cut by `attach_ps5_regular_alias_camera.py` for the regular callers only), `01972560` need null-ctx entry cuts or confirmation that they are context-free |
| `031816C4..0318172E` | `SelectRetailCurrentRotatingBufferLane 0021EC00`, `01208090`, `sub_63D2C30`, `01202760`, `0023F890` | callees; `0x12124` store NULL_SKIP; `63D2C30` uncut [R: unknown ctx use] |
| `03181151..03181468` | K bind (3b), `RendererCopyRegion 0026A900(...)`, `sub_16478C0`, `SelectRotatingRootChildByLiveSerial 0133E600` | `0026A900` already cut for the ambient copy (`03184BFE`) only; this copy at `031813BA` targets the trail/hit upload and needs the same native copy owner or `0026A900` null-ctx arm |
| `03181749..0318181D` | `SwitchRetailLegacyCommandRange`, `0092E0D0` | callees cut |
| `03182718..03182799` | `SwitchRetailLegacyCommandRange x2`, `01208090`, `01202760` | cut |
| `031826B2..031826DF` | `0x12110` read then `RunParticleAmbientShellCompute 064252B0(...,sub_6426920)` | `064252B0` uncut [R]; `064252B0` is a native-compute candidate (ambient shell) |
| `03182B21..03182B78`, `03182F9F..`, `031833CC..` | `PublishTransientShaderConstantRecord 00090520`, `UploadAndBindTransientBufferViewDcb 00090C10`, `0092E0D0` (+ `ctx+0x12198/0x10/0x20` select) | `00090520/00090C10/0092E0D0` cut; selects 3c |
| `03182D01..03182D21` | `BindComputeItemTargets 085425C0`, `DeclareComputeItemFlaggedRecords 08542A00(item,3)` at `03182D12` | **both lowered** (hair compute items; `HairComputeItemBindEntry`, `DecalJobFlagDeclarationsCall` -> `skylinevice_item_flag_declarations`) |
| `03182D45, 03182DA8, 03182E0B, 03182E4F..03182F01` | `0x12124` bracket + `or [ctx+0x20]` writes before `WriteComputeScalarArguments 001537B0` (rdi=ctx) | `001537B0` entry-cut (`skylinevice_item_scalar_args`, null ctx native); `0x12124` stores and `or [ctx+0x20]` NULL_SKIP |
| `031840D0` | `UpdateProjDecalTrails_Candidate 081571D0(...)` | **lowered** (`DecalTrailRunnerCall` runner scope; entries `085425C0/08542770/001537B0` inside it are native) |
| `031840E4..03184254` | `01202760`, `011F5120`, `01208090`, `0x12124` store+`0023F890`, `or [ctx+0x20]` | 3e + callees cut |
| `031843C8..0318448C` | dispatch tail (3d), `0x125D8` clears (3f) `03184463/8C` | 3d/3f |
| `03184B3A..03184C03` | ambient uniform upload (`0026A900` copy of the `0x120` byte payload to `0D0B54A8`) | **lowered** (`attach_ps5_ambient_compute.py`, status 1 sets `0x12124` natively, resumes `03184C03`) |
| `03184B4C..03184CAA` | `0x12124`, `01208090`, `0023F890`, `0021EC00` | NULL_SKIP + callees |
| `03185218` | `RunRetailRegularPostAdmissionOwner 000B55E0` | **lowered** (C25 owner entry cut, `attach_ps5_c25_frame.py`; the 3 callers include this one) |
| `03185239 / 03185245 / 031852C2 / 031852DC / 031852E1..03185474` | `010D8140`, `00001050 PedSamplerStockReplayCall`, `memcpy`, `00001000 FrameEndDeferredMutationUnlock`, `SwitchRetailLegacyCommandRange`, `06470390` x10 | `00001000/00001050` are ped-sampler replay stubs [R]; `06470390` is a context-taking helper (not cut) |
| `031854E3..03185570` (`tp-0x12C8`, `fs:-0x12D0`) | save/restore `ctx+0x1221E/0x1221C`, set TLS scratch `-0x12D0 = 4` | state-shadow save; null ctx: NULL_SKIP the ctx loads, keep TLS writes (stock) |
| `0318567C..0318575D` | `ctx+0x1221E/C`, `0x1228E/0x1228C`, `0x123B0`, `0x1221C`, `0x12228` writes; `ctx+0x125D1/2` at `03185781`/`3185793/3185796` | render-state shadow updates: NULL_SKIP windows (writes only; no console effect once the native binds own the state) |
| `03185C1B..03185F4D` | viewport/scissor rect shadow compare and update (`ctx+0x121E8..0x12268`, dirty word `ctx+0x123B0` bit 27 `0x8000000`), reads `ctx+0x12574` | `03185C2B` has a stock null check (safe); `03185F25..03185F45` loads `[tp-0x28]` then reads `[ctx+0x121F8]` **without** a check: needs `test rax,rax` guard window (jump to `03185FD2`) |
| `0318660B..0318667B` | `SelectRenderPhaseColorTargets 011EBD40`, `SelectRenderPhaseDepthTarget 011EB9D0`, `ctx+0x1222C=1`, `ctx+0x123B2|=0x40`, `ctx+0x12124=1`, `PrepareSelectedRenderTargets 01989580` | `011EBD40/011EB9D0/01989580` have partial cuts for other callers (`regular_mode1`, `shadow_blit_readers`, `reader_chokes`); verify each takes null ctx here. The 3 ctx stores need NULL_SKIP. `031866E7..03186790`, `31867BC`: `ctx+0x1221C/E`, `0x1228C/E`, `0x123B0`, `0x125D1` restores (same state-shadow family) |
| `0318726B..0318731D` | `0x1222A`/`0x123B3` byte update | NULL_SKIP |
| `03187222` | `[tp-0xF0]&6` | CPU gate |
| `031874B3..03187552` | `SwitchRetailLegacyCommandRange`, `WaitRendererStampOrContextArm 08534EA0` (`0x1D..` cut by `third_head`) | cut |
| `031875B3..03187886` | `sub_53C1560`, `memcpy`, `__cxa_guard_acquire/release`, `sub_3867690`, `RetailAllocateFromCurrentThreadAllocator16 0006B700`, `__stack_chk_fail` | no ctx; imports are libc |
| `031879AE..03187AF1` | `GetRendererAsyncComputeFlagBit5 06527CB0`; if true: `rbx=[tp-0x3F0]` (second context, **not** null-checked), `FlushDeferredOpsAndSignalTicketLabel 00259DA0(ctx, sub_6426920, 0)`, `sub_6426920`, `ctx2+0x12124=1`, **AGC #2 `sceAgcAcbWaitRegMem` @ `03187AE8`** (on `ctx2+0x121B0`, 5 args + 0x190), `ctx2+0x48BE0` list push | async-compute branch. On PC `06527CB0` should return 0 (confirm) so this block is not entered; if not, it needs a guard window on `31879D2..31879D7` that forces the skip target `031826A4`. AGC import: `agc-callsites.tsv` `03187AE8` (not patched) |
| `03187B1C..03187CA8` | `ctx+0x12110` index, `sub_208620` x2, `0x12124`, `ctx+0x1E230/8`, `sub_249FFB0`, **AGC #3 `sceAgcCbReleaseMem` @ `03187C8C`** (value 1, label from `0E7BB964`), `ctx2+0x48BE8` push | same async-compute block (joins `031826E4`); same guard as #2 |
| `03187CBC..03187CEC` | `01208090(ctx,0xB)`, `01202760` after hook stubs | callees cut |
| `03187D2F..03187EB7` | `[tp-0xF0]` gates, `ctx+0x12100` (`03187FCF/FD6` reads) | `-0xF0` CPU gate; `0x12100` reads at body end (`03187868/6F, 031878F8/FF, 3187955`) are the segment-count compare of the final flush: part of the NULL_SKIP epilogue window (treat like hair 06F6F0E7 rollover region) |

## 5. Calls out of the body whose callee touches the context (disposition)

| callee | sites | ctx use | entry cut? |
|---|---|---|---|
| `0023F890 RecordResourceAccessBookkeeping` | 43 | `+0x12124`/native state block | chained in `render_state_publish` / `arena.py` ~4776 (store itself not cut) |
| `00920B80 RecordScheduledItemComputeDispatch` | 15 | stock reads ctx cmd buffer | native null-ctx dispatch (`row188_189`, `hair_compute_items`) |
| `011F5120 SwitchRetailLegacyCommandRange` | 11 | yes | cut (`renderer_context_cuts`) |
| `01208090`, `01209E40` rotating frame constants | 13+2 | yes | cut (`rotating_rows_cut`) |
| `01202760 FlushRenderPhaseFrameConstants` | 15 | yes | cut (`boundary_frame_flush`) |
| `00090520`, `00090C10`, `009308D0`, `0092E0D0` | 1,6,2,21 | yes (table at +DAC0/E780..) | cut with null arm (`transient_constants`, `boundary_constant_upload`, `slot_ref_continuations`) |
| `011F6070 BeginRenderPhaseJob` / `011F61E0` End | job head | yes | cut (`render_phase_cuts`) |
| `001537B0` scalar args, `085425C0`, `08542770`, `08542A00` | 10,1,..,1 | yes | cut (`hair_compute_items`, `hair_region_cuts`) |
| `000B55E0` C25 owner (`03185218`) | 1 | yes | cut (`c25_frame`) |
| `011E6BB0 BindRenderPhaseDefaultState` | 2 | yes | **no** |
| `053C1F80`, `053C2350`, `053C1560`, `053C3D40`, `0249EF50`, `0021ECF0` | 2+2+2+2+2+1 | yes (phase context end/ticket) | **no** |
| `0025B260`, `01972560`, `016478C0`, `063D2C30`, `064252B0`, `06470390/0590`, `00001000/1050` | 1,1,1,1,2,11+1,3+1 | probable (unread) | **no** [I for ctx use] |
| `0026A900 RendererCopyRegion` | 3 (`031813BA`, `03184BFE`, `03187E64`) | copy to console upload slot | only the ambient copy (`03184BFE`) is lowered |
| `01315870`, `011F7180` | 15 each | yes | only inside skipped tails (3d) |
| `011EBD40`, `011EB9D0`, `01989580`, `01969FC0`, `019678A0`, `01959C50`, `0195A3D0`, `00136AE0`, `0133E600`, `0021EC00` | camera/target selects | yes | partially cut for other callers; verify null arms here |

## 6. Import frontier

- AGC: `03180DDF` `sceAgcCbReleaseMem`, `03187AE8` `sceAgcAcbWaitRegMem`, `03187C8C` `sceAgcCbReleaseMem` (all `agc-callsites.tsv`, module `not-renderer`, none patched today). #2 and #3 are only in the async-compute branch (`06527CB0`); #1 is the per-pass label release of the marker stack.
- Other imports: libc (`memcpy 08F67840`, `sincosf 08F68980`, `cosf 08F68850`, `__cxa_guard_*`, `__stack_chk_fail`). No other `plt_sce*`.
- `call 0` sites (97, objdump target 0 = relocated import slot) are the weak-cell debug hook `sub_0(ctx)` gated by `cmp [0A3E9CC0],0` (one at `031879E9` gated by `[0A3E9D68]`). Cell is zero in the image, so they are inert; do not stamp them. They are always adjacent to a `mov reg,fs:[0]` reload (appendix column `stub`).

## 7. Suggested installer batch (not applied)

1. `attach_ps5_decal_job_binds.py`: window cuts for 3a (17), 3b (K 2 + T0 15 + 7 clears), with `skylinevice_item_bind_*` exports keyed by semantic word (same bind-table family as `startup_compute_item_entries.rs`).
2. Reuse `hair_select_*` for 3c (15 sites) and the hair dispatch-tail cut for 3d (15 sites).
3. Extend `NULL_SKIP` list with the 41 `0x12124` stores, 7 further `0x125D8` clears, the state-shadow stores of section 4, `0x1E398/0x1E3B8/0x12A79`.
4. Entry cuts with null arms for `011E6BB0`, `053C1F80`, `053C2350`, `053C1560`, `053C3D40`, `0249EF50`, `0021ECF0`, `0025B260`, `01972560`, then re-census `016478C0`, `063D2C30`, `064252B0`, `06470390`.
5. Guard `03187995`/`031879D2` block for the async branch if `06527CB0` is not zero on PC; marker label `03180D4C..03180DE8` skipped on null ctx with log-once.
Verification: boot with the staged PE, expect job 36 to pass `031805C6` and record the decal-hit/trail items through the native bind tables; check completion of the item dispatches, not just recording.

## Appendix A: all 104 `fs:[0]` sites (auto-extracted from the disassembly, spans end at the next site)

| # | VA | tp field | tables bound | calls in span | ctx fields | stub |
|---|---|---|---|---|---|---|
| 1 | 031803C3 | 0x28 | - | BindRenderPhaseDefaultState@31803DD | - | 1 |
| 2 | 031803E9 | 0x28 | - | BindRenderPhaseDefaultState@3180403 | - | 0 |
| 3 | 03180408 | 0x28 | - | SwitchRetailLegacyCommandRange@318041D BindRetailRotatingFrameConstantRows_1208090@3180437 | - | 1 |
| 4 | 031804D7 | 0x28 | - | PublishTransientShaderConstantRecord@31804FD ReplaceLegacyConstantSlotRefAndRelease@318050B | - | 1 |
| 5 | 03180555 | 0x28 | - | RecordResourceAccessBookkeeping@3180585 | 0x12124 | 1 |
| 6 | 03180599 | 0x28 | C1@31805C6 | - | - | 1 |
| 7 | 031805FE | 0x28 | - | - | 0x12198 | 1 |
| 8 | 03180773 | 0x28 | - | RecordScheduledItemComputeDispatch@318079D | 0x12118 0x12124 0x12138 0x12140 | 1 |
| 9 | 0318081E | 0x28 | - | RecordResourceAccessBookkeeping@3180847 FlushRenderPhaseFrameConstants@318084F | 0x12124 | 1 |
| 10 | 031808A4 | 0x28 | - | RecordResourceAccessBookkeeping@31808BE | 0x12124 | 1 |
| 11 | 03180924 | 0x28 | - | - | 0x12110 | 1 |
| 12 | 03180957 | 0x28 | - | - | 0x12110 | 0 |
| 13 | 03180983 | 0x28 | - | SwitchRetailLegacyCommandRange@3180998 BindRetailInterfaceRotatingFrameConstantRows@31809A5 sub_53C1F80@3180A12 sub_53C1F80@3180A43 FlushRenderPhaseFrameConstants@3180A58 sub_249EF50@3180A7F | 0x12192 0x1e398 0x1e3b8 | 0 |
| 14 | 03180A84 | 0x3f8 | - | - | - | 0 |
| 15 | 03180AAE | 0x144 | - | - | - | 0 |
| 16 | 03180AE6 | 0x28 | - | - | - | 0 |
| 17 | 03180B09 | 0x3f0 | - | - | - | 0 |
| 18 | 03180B22 | 0x144 | - | RenderPhaseContextEndAndPublishTicket@3180B4D sub_21ECF0@3180B52 BindRetailInterfaceRotatingFrameConstantRows@3180B5F sub_53C2350@3180B9F sub_53C2350@3180BD0 FlushRenderPhaseFrameConstants@3180BE5 sub_249EF50@3180C0C | 0x12192 0x1e398 0x1e3b8 | 0 |
| 19 | 03180C11 | 0x3f8 | - | - | - | 0 |
| 20 | 03180C3B | 0x144 | - | - | - | 0 |
| 21 | 03180C73 | 0x28 | - | - | - | 0 |
| 22 | 03180C96 | 0x3f0 | - | - | - | 0 |
| 23 | 03180CAF | 0x144 | - | - | - | 1 |
| 24 | 03180CDD | 0x28 | - | SwitchRetailLegacyCommandRange@3180CF2 RenderPhaseContextEndAndPublishTicket@3180D47 sceAgcCbReleaseMem@3180DDF | 0x12191 0x1e838 | 0 |
| 25 | 03180DF6 | 0xf0 | - | DecalHitDetectionPassContextGroupRun_25B260@3180E18 ActivateCameraForRendererWorker@3180E4D sub_1972560@3180E52 ActivateCameraForRendererWorker@3180E6D | 0x12191 | 1 |
| 26 | 03180E81 | 0x28 | - | - | - | 0 |
| 27 | 03180ECC | 0xf0 | - | - | - | 0 |
| 28 | 03181151 | 0xf0 | K@318140D | RecordResourceAccessBookkeeping@3181352 RendererCopyRegion@31813BA RecordResourceAccessBookkeeping@31813F5 ReplaceLegacyConstantSlotRefAndRelease@3181437 BindRetailRotatingFrameConstantRows_1208090@318144F FlushRenderPhaseFrameConstants@3181457 sub_16478C0@318145E SelectRotatingRootChildByLiveSerial@31814B8 | 0x12124 | 4 |
| 29 | 031816C4 | 0x28 | - | SelectRetailCurrentRotatingBufferLane@31816DE RecordResourceAccessBookkeeping@318171A BindRetailRotatingFrameConstantRows_1208090@3181727 sub_63D2C30@318172E FlushRenderPhaseFrameConstants@3181736 | 0x12124 | 0 |
| 30 | 03181749 | 0x28 | - | SwitchRetailLegacyCommandRange@318175E | - | 0 |
| 31 | 03181763 | 0x28 | T0@31817F7 Tw@3181822 | BindRetailRotatingFrameConstantRows_1208090@318177B SelectRetailCurrentRotatingBufferLane@318178A RecordResourceAccessBookkeeping@31817C6 SelectRetailCurrentRotatingBufferLane@31817DD ReplaceLegacyTextureSlotRefAndRelease@318181D RecordResourceAccessBookkeeping@3181870 RecordResourceAccessBookkeeping@31818B8 | 0x12124 | 1 |
| 32 | 031818CC | 0xf0 | - | - | - | 1 |
| 33 | 0318191F | 0x28 | C1@318198E C1@3181BC2 C1@3181C03 T0@3181C79 Tw@3181CA2 T0@3181CC2 Tw@3181CEB T0@3181D0C Tw@3181D35 T0@3181D5C Tw@3181D85 T0@3181DAC Tw@3181DD5 T0@3181DFC Tw@3181E25 T0@3181E4C Tw@3181E75 C1@31821AF C1@318245F | RecordResourceAccessBookkeeping@3181971 WriteComputeScalarArguments@3181B41 RecordScheduledItemComputeDispatch@3181B5B ReplaceLegacyTextureSlotRefAndRelease@3181C9D ReplaceLegacyTextureSlotRefAndRelease@3181CE6 ReplaceLegacyTextureSlotRefAndRelease@3181D30 ReplaceLegacyTextureSlotRefAndRelease@3181D80 ReplaceLegacyTextureSlotRefAndRelease@3181DD0 | 0x12118 0x12124 0x12138 0x12140 0x1218c 0x12198 0x368a8 0x368b0 0x368b8 0x368c0 | 0 |
| 34 | 031826B2 | 0x28 | - | RunParticleAmbientShellCompute@31826DF | 0x12110 | 0 |
| 35 | 031826F2 | 0x28,0x28 | - | BindRetailRotatingFrameConstantRows_1208090@3182707 FlushRenderPhaseFrameConstants@3182713 | - | 0 |
| 36 | 03182718 | 0x28 | - | SwitchRetailLegacyCommandRange@318272D | - | 1 |
| 37 | 0318275E | 0x28 | - | SwitchRetailLegacyCommandRange@3182773 | - | 1 |
| 38 | 0318277F | 0x28 | - | SwitchRetailLegacyCommandRange@3182794 | - | 0 |
| 39 | 03182799 | 0x28 | - | BindRetailRotatingFrameConstantRows_1208090@31827AE | - | 4 |
| 40 | 031827DF | 0x28 | - | SelectRetailCurrentRotatingBufferLane@31827F9 RecordResourceAccessBookkeeping@3182835 | 0x12124 | 1 |
| 41 | 031828BD | 0x28 | - | RecordResourceAccessBookkeeping@31828ED | 0x12124 | 1 |
| 42 | 03182901 | 0x28 | C1@3182929 | - | - | 1 |
| 43 | 03182962 | 0x28 | - | - | 0x12198 | 2 |
| 44 | 03182B21 | 0x28 | Tw@3182B63 | UploadAndBindTransientBufferViewDcb@3182B50 ReplaceLegacyTextureSlotRefAndRelease@3182B5E | - | 1 |
| 45 | 03182B7D | 0x28 | - | WriteComputeScalarArguments@3182BB8 | - | 1 |
| 46 | 03182BC4 | 0x28 | - | WriteComputeScalarArguments@3182BFF | - | 0 |
| 47 | 03182C04 | 0x28 | - | RecordScheduledItemComputeDispatch@3182C2E WaitRendererWorkerSemaphoreOnce@3182C93 RolloverRendererCommandContext@3182CB2 | 0x12118 0x12124 0x12138 0x12140 | 1 |
| 48 | 03182CD7 | 0x28 | - | BindComputeItemTargets@3182D01 DeclareComputeItemFlaggedRecords@3182D12 | 0x125d8 | 1 |
| 49 | 03182D45 | 0x28 | - | RecordResourceAccessBookkeeping@3182D75 | 0x12124 | 1 |
| 50 | 03182DA8 | 0x28 | - | RecordResourceAccessBookkeeping@3182DD8 | 0x12124 | 1 |
| 51 | 03182E0B | 0x28 | - | RecordResourceAccessBookkeeping@3182E3B | 0x12124 | 1 |
| 52 | 03182E4F | 0x28 | C1@3182E77 | - | - | 1 |
| 53 | 03182EA8 | 0x28 | C1@3182ED0 | - | - | 1 |
| 54 | 03182F01 | 0x28 | C1@3182F29 | - | - | 3 |
| 55 | 03182F9F | 0x28 | Tw@3182FE1 | UploadAndBindTransientBufferViewDcb@3182FCE ReplaceLegacyTextureSlotRefAndRelease@3182FDC | - | 1 |
| 56 | 03183004 | 0x28 | - | - | 0x12198 | 1 |
| 57 | 03183170 | 0x28 | - | WriteComputeScalarArguments@31831A2 WriteComputeScalarArguments@31831D0 | - | 1 |
| 58 | 031831D5 | 0x28 | - | RecordScheduledItemComputeDispatch@31831FF | 0x12118 0x12124 0x12138 0x12140 | 1 |
| 59 | 03183262 | 0x28 | - | WaitRendererWorkerSemaphoreOnce@3183294 RolloverRendererCommandContext@31832B3 | 0x125d8 | 1 |
| 60 | 031832C9 | 0x28 | - | RecordResourceAccessBookkeeping@3183318 | 0x12124 | 1 |
| 61 | 0318334B | 0x28 | - | RecordResourceAccessBookkeeping@318337B | 0x12124 | 1 |
| 62 | 031833CC | 0x28 | Tw@318344C C1@31834B7 Tw@3183741 C1@31837DE C1@3183AAF C1@3183AE9 Tw@3183B4E | UploadAndBindTransientBufferViewDcb@3183439 ReplaceLegacyTextureSlotRefAndRelease@3183447 RecordResourceAccessBookkeeping@318349A WriteComputeScalarArguments@318364C RecordScheduledItemComputeDispatch@3183670 UploadAndBindTransientBufferViewDcb@318372E ReplaceLegacyTextureSlotRefAndRelease@318373C RecordResourceAccessBookkeeping@31837C1 | 0x12118 0x12124 0x12138 0x12140 0x12198 0x125d8 | 1 |
| 63 | 031840E4 | 0x28 | - | FlushRenderPhaseFrameConstants@31840F4 | - | 1 |
| 64 | 03184100 | 0x28 | - | FlushRenderPhaseFrameConstants@3184110 | - | 0 |
| 65 | 03184115 | 0x28 | - | SwitchRetailLegacyCommandRange@318412A | - | 1 |
| 66 | 03184159 | 0x28 | - | BindRetailRotatingFrameConstantRows_1208090@318416E | - | 1 |
| 67 | 0318417A | 0x28 | - | BindRetailRotatingFrameConstantRows_1208090@318418F | - | 0 |
| 68 | 031841B3 | 0x28 | - | RecordResourceAccessBookkeeping@31841E3 | 0x12124 | 1 |
| 69 | 031841F7 | 0x28 | C1@318421F | - | - | 1 |
| 70 | 03184257 | 0x28 | - | - | 0x12198 | 1 |
| 71 | 031843C8 | 0x28 | - | RecordScheduledItemComputeDispatch@31843F2 | 0x12118 0x12124 0x12138 0x12140 | 1 |
| 72 | 03184453 | 0x28,0x28 | - | - | 0x125d8 | 1 |
| 73 | 0318447C | 0x28 | - | RecordResourceAccessBookkeeping@31844D3 | 0x12124 0x125d8 | 1 |
| 74 | 031844E7 | 0x28 | - | FlushRenderPhaseFrameConstants@31844F7 | - | 0 |
| 75 | 0318468B | 0xf0 | - | cosf@3184AF2 cosf@3184B07 | - | 0 |
| 76 | 03184B4C | 0x28 | - | RecordResourceAccessBookkeeping@3184B7C | 0x12124 | 0 |
| 77 | 03184B8F | 0x28 | - | RendererCopyRegion@3184BFE | 0x12124 | 1 |
| 78 | 03184C42 | 0x28 | K@3184D5D T0@3184DC6 Tw@3184DF1 C1@3184E11 | BindRetailRotatingFrameConstantRows_1208090@3184C5A RecordResourceAccessBookkeeping@3184C9B SelectRetailCurrentRotatingBufferLane@3184CAA RecordResourceAccessBookkeeping@3184CE5 SelectRetailCurrentRotatingBufferLane@3184CF4 RecordResourceAccessBookkeeping@3184D2F SelectRetailCurrentRotatingBufferLane@3184D46 ReplaceLegacyConstantSlotRefAndRelease@3184D89 | 0x12118 0x12124 0x12138 0x12140 0x12198 | 0 |
| 79 | 031852E1 | 0x28 | - | SwitchRetailLegacyCommandRange@31852F9 sub_6470390@3185474 | - | 1 |
| 80 | 031854E3 | 0x12c8,0x12c8 | - | - | - | 1 |
| 81 | 03185518 | 0x28,0x28 | - | sub_6470590@3185654 | 0x1221c 0x1221e | 2 |
| 82 | 0318567C | 0x28,0x12d0 | - | BindRetailRotatingFrameConstantRows_1208090@31856C3 | 0x1221c 0x1221e 0x12228 0x1228c 0x1228e 0x123b0 0x123b2 | 0 |
| 83 | 03185781 | 0x28 | - | sub_6470390@31857B6 sub_6470390@318581E sub_6470390@3185904 | 0x125d1 0x125d2 | 0 |
| 84 | 03185C1B | 0x28 | - | - | 0x12574 | 0 |
| 85 | 03185D1C | 0x20 | - | - | 0x121e8 0x121f8 0x12268 0x123b0 | 0 |
| 86 | 03185F08 | 0x20 | - | - | - | 0 |
| 87 | 03185F25 | 0x28 | - | sub_6470390@3185FE7 ActivateRetailCameraConstants@31863F8 ComputeDerivedCameraMatrices@318657F UpdateRendererForActiveCamera@3186587 ActivateViewportCameraConstants@31865D8 ActivateCameraForRendererWorker@31865E9 | 0x121e8 0x121f8 0x12268 0x123b0 | 1 |
| 88 | 0318660B | 0x28 | - | SelectRenderPhaseColorTargets@3186637 SelectRenderPhaseDepthTarget@3186652 PrepareSelectedRenderTargets@318667B ActivateCameraForRendererWorker@31866B7 | 0x12124 0x1222c 0x123b2 | 1 |
| 89 | 031866E7 | 0x28 | - | - | 0x1221c 0x1228c 0x123b0 | 1 |
| 90 | 03186745 | 0x28 | - | - | 0x1221e 0x1228e 0x123b0 | 0 |
| 91 | 031867A0 | 0x12d0 | - | - | - | 1 |
| 92 | 031867BC | 0x28,0x28 | - | FlushRenderPhaseFrameConstants@31867EC | 0x125d1 | 1 |
| 93 | 031867F1 | 0x12c8 | C1@31868A7 T0@3186A93 Tw@3186AB7 T0@3186AE2 Tw@3186B06 T0@3186B31 Tw@3186B55 T0@3186B80 Tw@3186BA4 T0@3186BCF Tw@3186BF3 T0@3186C1E Tw@3186C42 Tw@3186FCF | RecordResourceAccessBookkeeping@3186891 RecordResourceAccessBookkeeping@318690B RecordResourceAccessBookkeeping@3186952 RecordResourceAccessBookkeeping@3186999 RecordResourceAccessBookkeeping@31869E0 RecordResourceAccessBookkeeping@3186A27 RecordResourceAccessBookkeeping@3186A6E ReplaceLegacyTextureSlotRefAndRelease@3186AB2 | 0x12118 0x12124 0x12138 0x12140 0x12198 | 0 |
| 94 | 03187222 | 0xf0 | - | WaitRendererWorkerSemaphoreOnce@318732D RolloverRendererCommandContext@318734B WaitRendererStampOrContextArm@318747B | 0x12124 0x1222a 0x123b3 | 4 |
| 95 | 031874B3 | 0x28 | - | SwitchRetailLegacyCommandRange@31874D0 sub_53C1560@31875B3 WaitRendererWorkerSemaphoreOnce@31875D3 WaitRendererWorkerSemaphoreOnce@31875EE WaitRendererWorkerSemaphoreOnce@3187609 WaitRendererWorkerSemaphoreOnce@3187624 RolloverRendererCommandContext@3187633 RolloverRendererCommandContext@3187645 | 0x12100 0x12192 | 2 |
| 96 | 031879AE | 0x28 | - | SwitchRetailLegacyCommandRange@31879C3 GetRendererAsyncComputeFlagBit5@31879D2 | - | 2 |
| 97 | 031879EE | 0x3f0 | - | - | - | 1 |
| 98 | 03187A0D | 0x28 | - | FlushDeferredOpsAndSignalTicketLabel@3187A2D sub_6426920@3187AAC sceAgcAcbWaitRegMem@3187AE8 RunParticleAmbientShellCompute@3187B3D sub_6426920@3187BBC sub_208620@3187BE1 sub_208620@3187C09 sub_249FFB0@3187C41 | 0x12110 0x12124 0x1e230 0x1e238 0x48be0 0x48be8 | 2 |
| 99 | 03187CBC | 0x28,0x28 | - | BindRetailRotatingFrameConstantRows_1208090@3187CD1 FlushRenderPhaseFrameConstants@3187CE2 | - | 4 |
| 100 | 03187D2F | 0xf0 | - | - | - | 2 |
| 101 | 03187D4B | 0xf0 | - | - | - | 1 |
| 102 | 03187D6D | 0xf0 | - | - | - | 3 |
| 103 | 03187DAB | 0x28 | - | RecordResourceAccessBookkeeping@3187DF2 RendererCopyRegion@3187E64 FrameEndDeferredMutationUnlock@3187E91 | 0x12124 | 5 |
| 104 | 03187EB7 | 0xf0 | - | RetailAllocateFromCurrentThreadAllocator16@3187F7A RetailAllocateFromCurrentThreadAllocator16@3187F9D | 0x12100 0x12192 | 2 |

## Appendix B: raw bind compare list (auto-extracted)

| compare VA | table | dirty bit | slot-id word (VA) | value source | publish/release call |
|---|---|---|---|---|---|
| 031805C6 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbf037d4 |  |  |
| 0318140D | K ctx+0x5540 | 0x1000<<(id&3) | 0xd51b9a2 |  | ReplaceLegacyConstantSlotRefAndRelease 009308D0 |
| 031817F7 | T0 ctx+0x40 | 1<<(id&3) | 0xbe45430 | qword ptr [rax + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 0318198E | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbe453f4 | qword ptr [rip + 0x8cc404b] # 0xbe459c8 |  |
| 03181BC2 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbe453f4 | qword ptr [rip + 0x8cc3123] # 0xbe44ce0 |  |
| 03181C03 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbe453f6 | qword ptr [rip + 0x8cc30ea] # 0xbe44ce8 |  |
| 03181C79 | T0 ctx+0x40 | 1<<(id&3) | 0xbe453bc | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181CC2 | T0 ctx+0x40 | 1<<(id&3) | 0xbe453be | qword ptr [r14 + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181D0C | T0 ctx+0x40 | 1<<(id&3) | 0xbe453c0 | qword ptr [r12 + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181D5C | T0 ctx+0x40 | 1<<(id&3) | 0xbe453c2 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181DAC | T0 ctx+0x40 | 1<<(id&3) | 0xbe453c4 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181DFC | T0 ctx+0x40 | 1<<(id&3) | 0xbe453c6 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03181E4C | T0 ctx+0x40 | 1<<(id&3) | 0xbe453c8 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 031821AF | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbe4546a | qword ptr [rip + 0x8cc383a] # 0xbe459d8 |  |
| 0318245F | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xd51b9a8 | qword ptr [rip + 0xa3995c6] # 0xd51ba20 |  |
| 03182929 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcd80604 | qword ptr [rip + 0x9bfdcec] # 0xcd80610 |  |
| 03182E77 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcda403e | qword ptr [rip + 0x9c21156] # 0xcda3fc8 |  |
| 03182ED0 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcdb53b0 | qword ptr [rip + 0x9c324dd] # 0xcdb53a8 |  |
| 03182F29 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcda4040 | qword ptr [rip + 0x9c210ac] # 0xcda3fd0 |  |
| 031834B7 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcd80604 | qword ptr [rip + 0x9bfd16a] # 0xcd80610 |  |
| 031837DE | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcd80604 | qword ptr [rip + 0x9bfce43] # 0xcd80610 |  |
| 03183AAF | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcd80604 | qword ptr [rip + 0x9bfcb66] # 0xcd80610 |  |
| 03183AE9 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xcd80602 | qword ptr [rip + 0x9bfcb0c] # 0xcd805f0 |  |
| 0318421F | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xd0b517e | qword ptr [rip + 0x9bfc3ce] # 0xcd805e8 |  |
| 03184D5D | K ctx+0x5540 | 0x1000<<(id&3) | 0xc37ab02 |  | ReplaceLegacyConstantSlotRefAndRelease 009308D0 |
| 03184DC6 | T0 ctx+0x40 | 1<<(id&3) | 0xc37ab08 | qword ptr [rax + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03184E11 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xc37ab10 | qword ptr [r15 + 0x8] |  |
| 031868A7 | C1 ctx+0x39C0 | 0x10<<(id&3) | 0xbf0309e |  |  |
| 03186A93 | T0 ctx+0x40 | 1<<(id&3) | 0xbf03090 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03186AE2 | T0 ctx+0x40 | 1<<(id&3) | 0xbf03092 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03186B31 | T0 ctx+0x40 | 1<<(id&3) | 0xbf03094 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03186B80 | T0 ctx+0x40 | 1<<(id&3) | 0xbf03096 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03186BCF | T0 ctx+0x40 | 1<<(id&3) | 0xbf03098 | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
| 03186C1E | T0 ctx+0x40 | 1<<(id&3) | 0xbf0309a | qword ptr [rcx + 0x28] | ReplaceLegacyTextureSlotRefAndRelease 0092E0D0 |
