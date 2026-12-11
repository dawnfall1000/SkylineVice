# Constructor joins and consumer readiness — t_b41a619e

## Status and source pins

**Two named constructor/ABI joins are recovered. The complete consumer prerequisite is still open.** Continued research is in [type30-closure.md](type30-closure.md), [lifetime-closure.md](lifetime-closure.md), [scheduler-closure.md](scheduler-closure.md), and [profile-closure.md](profile-closure.md), with reproducible selected bytes/call census in `frontier-evidence.json`. The source+0x10 writer is now recovered; the source lifetime and second resource output still need closure. These reports supersede the corresponding first-attempt open-frontier statements below, not the original execution limitations. This report does not install a proxy, job, visibility owner or effect-admission event. `constructor-evidence.json` is actual read-only extraction from the ELF; `recover-consumer-abi.py` regenerates it. No compiler, tests, GPU/window fixture, title, shared build cache, installer or canonical IDA database was run or changed.

The task worktree was clean at `461e7a9d`; it fast-forwarded to the exact required coherent runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542` **before editing**. Legacy `ed3e0a2b` runtime was not merged. Its E2 table is read as historical decoder data only. Original ELF SHA256 is `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses below are ELF VAs; PE RVA is VA+`10000` for this image, not a cross-version mapping.

Existing partial implementation `0a9cc928` and receipt `21342eac` from `t_ecf3cb67` were inspected read-only, not merged. They already contain resource-input decoding, frozen-admission scaffolding, publication identity fixes and further child joins. Downstream workers must compare/selectively reuse that work, not rediscover it or wholesale import its tree. Its report explicitly does **not** close the remaining lifetime, admission-ordering or visibility-output frontiers.

## 003E85D0: slot6 is two inputs, not a batch-callback ABI

Recovered guest ABI: `void slot6(Proxy* self /*RDI*/, DrawParams const* params /*RSI*/)`. Return is ignored. Extra incoming GP/vector/stack arguments in the pseudo-C prototype are not a supported ABI.

Construction/publication:

1. `01180F50`, entity type byte `entity+30 == 3`, selects the arm at `01181261` and pool `0B3F5C48`.
2. `011812D6` calls `01493920`. That base constructor loads `0A34D5B0` at `0149394A`, stores it at `01493966`. This base address point's slot6 is `044960C0` — **INT41;RET**, not success.
3. The derived constructor loads `0A34D1F0` at `011812E4`, stores it at `011812EF`. RELA `0A34D220 -> 003E85D0` is exactly `vptr+30`.
4. Factory returns the proxy; callers publish it at `entity+28`, including `0117BDDE` and `01180DC4`.
5. Phase-type35 route `064C2BF0 -> 064C2D20` takes this proxy from `entity+28` into the 32-byte list entries' `+8`; relevant stores `064C3DD3`, `064C3F54`, `064C4003` select the `R+280/320/360` families. This is a static path, not a runtime observation.
6. The list calls at `000AF6F3`, `000B234D`, `000B4253` load the actual entry proxy and call `vptr+30`. They do not populate a richer batch-key ABI. `003E81B0` and `012039F0` likewise construct their replay inputs locally.

The ordinary body saves RSI and reads params `+0` (job), `+9` low5 lane mask, `+0C` input, `+10` kind, `+28` gate. Deferred arms copy **48 bytes**, using overlapping 32-byte loads at `003EC416/41A` and `003EC7F8/7FC`; do not copy a decompiler-inferred larger record. Original weak-cell `call 0` branches carry incidental registers into their instrumented prototypes. In particular EDX tested at `003E8C23` was just produced by `vmovd edx,xmm0` at `003E8C1F`, not a third input.

Outbound `003E9C0D` is a different ABI: `(self, params, chosen_transform, second_transform, local_u8, local_u8, stack_u32)`, where transform bases are chosen from self+`160`/`1A0` and self+`1E0`. Matching `0A34D1F0+1A8 -> 063798F0` is mixed renderer work. Replace it natively; never call it or resume the mixed body. Slot+`140` on this actual address point is the bare `000012D0` ret, omittable only on the matching route.

Ownership:

- Pool allocation owns the proxy until its deleting owner returns the slot (`011ABCB0`, destructor body `011ABD60`). `011ABD8B` is a **destructor vptr rewrite**, not construction.
- `011ABD8E` atomically exchanges self+`150` to null, then `011ABD9E` decrements the separate referenced object's count. It does not retain the proxy for queued list/replay records.
- `063718D7` publishes selected resource at self+`158`; complete acquisition/rebinding relationship to `+150` is not recovered here. Do not equate the two fields or acquire by bare pointer.
- Deferred nodes store raw **self**, not their bucket resource key, at `003EC5EC`/`003EC932`. Node `+8` can hold subitem index; `+C` the lane ordinal. The append paths do not retain self. Synchronous 64-entry drains at `003EC681`/`003EC9C8` recursively consume them. End-of-job drains clear counts. This supports a job-local native queue of **owned prepared inputs**, not raw guest pointers surviving an arbitrary submission/fence.

## 028ACFD0: resource extension receiver, not proxy vptr

`028ACFD0` is an instruction inside `028AC9A0`, **not a function**. Original receiver is `payload = node[0]`; RDI=payload, virtual offset `10`, result EAX compared with `dword[0C1501D4]`. The native contract is `u32 type_id(Payload const*)`, not a draw callback.

Exact lookup and zero handling (`028AC9A0.c:385–439`; ELF `028ACBE5..028ACFDD`):

- Enter only when proxy flags `u64[self+123] & 02800000 != 0`.
- ID is low22 of `u32[self+100]`. Registry membership is checked with bitmap `qword[0E758078]`; entry table `qword[0E758058]`, u32 stride `0E758060`. Match original u32 multiply/widening semantics; no Rust usize multiplication substitution.
- If registry record exists, initial **key is `qword[record+60]`, not the address `record+60`**. Missing registry record uses zero only on the ordinary arm with bit25 clear. If bit25 is set, typeID<=3D, and the registry record is null, stock subsequently dereferences record+10 at028ACC6F: this is an invalid required source, not a zero-key success. The native decoder must diagnose it rather than invent a resource or follow the null access.
- Only flags bit25 (`02000000`) enables the extension lookup. Require type ID<=`3D`, type presence bit in `u32[record+18+4*(id>>5)]`, nonnull list head `qword[record+10]`; walk `{payload,next}` pairs, first type match wins. On match take `u64[payload+8]` **even when zero**. Missing match preserves the prior key. No invented nonzero readiness gate.
- Matching value goes to `0650A360` and the subsequent image-map lookup (count `0CC65B38`, storage `0CC65B40`; `0CC65B30` is a sibling-map root). `0650A360` treats it as an opaque **full-width hash-map key**, not an object/texture pointer: map `0D6FF2D8`, default value cell `0D6FF2C8`, resolved record's `+28` feeds the texture-slot bind selected by `u16[0D6FF2D0]`. The original binding body is mixed; a native resource owner must resolve and lease its native counterpart. A decoded key is not a GPU resource or successful draw.

Construction/type closure:

- `0672F852` creates packed constant `0000003000000001`; store at `0672F85C -> 0C1501D0` establishes high dword `0C1501D4 = 30`.
- Factory vptr `0A1C57B0`, slot+10 -> `06733030`; singleton registration is `021BB603` via `0A9446C0` and the key at `[qword[0A94C5C0]+68]`.
- `067330F2..06733106` constructs 16-byte payload from pool `qword[0C1501C0]`, writes vptr `0A1C60E0`, initializes +8 to zero. `0673318A..198` prepends a node from `0E63A6C0` to record+10. `067331BD` publishes the presence bit. Pool is initialized by `03D22300`, called at `021BAFE2`; 16-byte stride.
- RELA slots on `0A1C60E0`: +0=`000012D0`, +8=`0673A5A0` pool release, +10=`0673A640` pure type getter, +18=`00011550`, +20=`06738BD0` assign. Getter is `mov eax,[0C1501D4];ret`. Assign is exactly `payload+8 = qword[source+10]`; no implicit retain.
- `014979A0` and `01494B80` derive proxy bit25 from the source record's extension presence. This proves why this arm can be selected, not that every earlier heterogeneous node has this type. Unknown predecessor vptrs cannot be blindly called or silently skipped.

**Continued publication join:** `00CCB2C0` dispatches the factory and `06738BD0` assign from a reflected 24-byte definition; name-key member loaders write source+0x10. `00CCDFC0` publishes the registry pointer before assignment, so pointer/bit visibility is not completed readiness. Full-chain and selective node unlink/destruction are now mapped in `type30-closure.md`; their exclusion against consumption is still unproved. `payload+8 != 0` is NOT proven readiness. Created-but-zero may be an intentional zero-key override; the callsite forwards it. A native decoder may return `ResourceKey(0)`; it may not return `LeasedResource` without the map owner/publication/lifetime join.

## Jobs69/70/71: exact queue identity and phase source

These are decimal list offsets; hex spellings are `118/140/168`. Never interpret the prose `+280/+320/+360` as hex.

```text
b = i32[0E6B6FEC]                    // upper dword of RetailUpdateThreadBufferIndex
p = u32[queued_argument + 0C]
R = qword[0D4B61A8 + 0548*b + 0210 + 24*p]
list69 = R + 280; list70 = R + 320; list71 = R + 360
queue_view = u32[qword[qword[0E6B70A0]+0520]+008C]
```

Original queue stores in `01917610`:

| Job | callback loaded at | exact value written to record+8 at | phase at record+10 | type/flags at record+18 | list runner |
|---|---|---|---|---|---|
|69|`01917BE8` -> `011FD3C0`|`01917BFC`|`01917C00` = RBX|`01917C04`: u64 `4500000000`|`011FD5F4`|
|70|`01917CEA` -> `01200FF0`|`01917CFE`|`01917D02` = RBX|`01917D06`: u64 `4600000000`|`01201224`|
|71|`01917EEE` -> `011FC350`|`01917F02`|`01917F06` = RBX|`01917F0A`: u64 `4700000000`|`011FC589`|

Original callbacks start with ordinary prologues, **not tail aliases**. Register these exact callback VAs in the existing central NativeJob registry. Historical aliases `RunVisibilityComputePhaseJob_69`, `RunVisibilityComputePhaseJob_70`, `RunVisibilityComputePhaseJob_71` name these same VAs only; do not normalize other function pointers by type, native pass ordinal, guessed jump or proximity. Consumer flags are record+18's low dword; job type is +1C, not flags69/70/71. The serial at+20 and completion protocol remain owned by the central scheduler.

Job67 is a separate required producer/consumer: `019176E6` loads `011F9F10`, `019176F0` stores it to record+8. It consumes deferred child queues through `003E77F0`. Closing69/70/71 alone must not claim this edge covered.

## CPU lifetime fence and the exact missing writer-side join

Recovered ordering: update phase walker `0627DFA0` calls phase+70 at `0627E283`; `0A1BAA90` resolves `019174A0 -> 01917610`. `064FE420` appends end-of-batch and signals the queue at `064FE7CD`. Worker calls body inline `08BD23BA` or child `08BBEF53`. Ordinary completion stores worker+5C at `08BD278D`, clears busy byte, signals handle `[worker+40]-1` at `08BD27C1` (the decrement is `08BD27BE`); its encoded-handle cell is `0E6B6FD0`, whose decoded handle is waited at `08BD3BB5` (game-state pump `0449ABCE`). **This is CPU completion, not GPU timeline retirement.** The conditional signal branches are real; do not collapse them to an unconditional signal.

Deferred child maps drain synchronously inside job67 (`011FA3A3/011FA4E6/011FA628`) or picker (`013193BE/01319565/013196B5`). `003E7D4E` calls **outer+188** with child in RDX. Constructed outer address points `0A38BEA8` and `0A38BCE8` both relocate +188 to `06391B10`, which still calls mixed outer+190 and child+40. `06F684C0/06F703E0` recycle node storage, not those objects.

A frame semaphore does not by itself prove a CPU-object lease. Exact **remaining** potentially concurrent mutation/deletion entries:

- Three direct rebuild calls to `0638CCD0`: `0310DEE9`, `06048F6F`, `0604A19E`. The latter two belong to `06047E50`, reachable from `03CEDA20` and callback `06047BC0`. `0604A19E` mutates an existing entity+28 object, not just unpublished construction.
- Alternate teardown `01C794C0 -> 003A9F90`, also `00684800` and rebuild cleanup.
- Composite deleting owners `011ABD60/011ABCB0`; their +150 atomic operation is not a proxy borrow fence.

I did not establish that these paths cannot mutate/free the objects while the renderer consumes either list traversal or deferred queue. **Needed fact:** common writer-side happens-before against the render completion semaphore, or an existing equivalent title ref/lock service covering these exact objects. Neither a copied Vec, readable address, static vptr match, GPU lease, generation guessed at read time, nor bank flip supplies that fact. This is an unresolved static ownership frontier, not a request for user UX/design input and not permission to insert a state-shape guard.

## FXDB admission: real source events found, exact concurrency still open

Original `0851E830` materializes selectors at `0851FCD6`: samples profile count once, scans actual rows, fills rows beyond prefix through154 with FF (`0851FD64..8D`). In `00329E30`, original stores `0032AC42..92` write all20 hashes **before plain count store `0032AC9A`**. Contrary to an earlier research hypothesis, the count increment is **not LOCK/atomic RMW**, and it is not published before the row. This is machine-code order only; an unsynchronized native Rust read/write is not made safe by saying acquire or tolerating torn rows.

Actual events:

- Mounted loader `08547EE0` calls `0851E830` at `0854926F`, then parameter layout/name/hash/publication. Init mode0 caller `06542BA0@06547377` runs the main set of profile registrations before the mount. Full mode1 caller `0654D070@0654D2A0` adds none locally.
- Cold registry miss `03948FC0 -> 0851E320@0851E48D -> 0851E830` is separately gated by completion readiness; it is not every native lazy retain.
- Existing native replacement already bypasses the stock mounted effect loop. Mode0's `skylinevice_publish_effect_semantics(image)` builds readiness and publishes `composition.effects` (`startup_output.rs:1513–1555` at base7cefa165). Mode1's `skylinevice_load_full_effect_member` builds catalog/owner and publishes `composition.full_effects` (`abi/startup_full_effect_mount.rs:178–260`). These are real load/publication seams; no new per-effect installer arm is needed merely to reach them.

A generation-frozen profile prefix belongs at each effect materialization event, then `Tables`/OwnedEffect must receive the matching snapshot without re-reading live rows. `profile-closure.md` recovers the normal mode0-before-mode1 ordering, post-full row180 dependencies and four missing device bootstrap operations, but does **not** justify a mount-wide freeze. Use its explicit shared-registrar/per-effect admission protocol; all retained foreign readers and residual cold paths must participate or be excluded by proof. **Not proved:** global scheduler exclusion of dynamic registrars versus a mount loop. Need writer scheduling/serialization closure, or an explicitly native-owned registrar/publication protocol preserving operation ordering. A mount-wide snapshot at publication after expensive shader lowering is not automatically equivalent to the original sample, nor is first draw/first retain. Missing snapshot is a separate nonfatal admission diagnostic; absent registered-at-load rows are FF/miss and may use permitted same-column fallback, not missing-input errors. Do not clamp an invalid count to155 or synthesize hash-zero rows.

## Required next investigation, without boot-crash discovery

1. Close `06047E50`/`06047BC0` and alternate/composite deleting-owner scheduling against the specific CPU render fence, then encode one real producer lifetime capability; capture all data needed for native deferred replay before releasing it.
2. The `06738BD0` writer/source+0x10 and primary `0D6FF2D8` structured-buffer creation/destruction are joined in `type30-closure.md`. Close the complete predecessor vptr set, cross-writer lifetime and independent image map (`0CC65B38` count/`0CC65B40` storage) producer/retirement/native acquire before admitting the complete proxy binding pair.
3. Implement the shared primitive/per-effect protocol from `profile-closure.md`, including the four device registrations before mode0, and cover/exclude the residual cold loader. No mount-wide snapshot, lazy-retain sample or defensive read check replaces this protocol.
4. Visibility worker owns native mode2/activePathA resource/output closure. The constructors/ABIs here do not establish its bytes or workgroup/indirect output meaning.

The requested full prerequisite must not be marked complete while these required facts remain open. `consumer-handoff.md` defines disjoint files and proposed interface ownership, including which signatures must not be publicly constructible until a real lease producer exists. Parent installation and nonempty PreparedWorld/submission acceptance are unverified.
