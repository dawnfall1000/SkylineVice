# World publication and writer lifetime contract

## Gate and authority

**This is a verified static checkpoint, not a closed production borrow or an installable complete patch plan.** `production_borrow_issuer_exists=false`, `full_domain_coverage=false`, and `deadlock_safe_full_patch_plan_closed=false` are deliberate in `evidence.json`. No race was observed. No native renderer, installer, canonical IDA database, main tree, test, build, window, GPU fixture or title boot was changed/run. The source work closes several concrete indirect frontiers below; it does not turn their remaining ownership dependencies into invented success.

Runtime pin: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. Research baseline: `1da32d59cb0568dfc97aeed306f6173daad4a7b8`. This private branch fast-forwards to the latter, which contains that runtime; no legacy `ed3e0a2b` geometry was imported. Original ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses here are that ELF's VAs, not installed-image addresses. Shared exports are `D:/SkylineVice/target/pseudoc/<AA>/<VA>.c`. A missing export is not implied to have been read: the reproducer retains its original containing FDE bytes/decoded instructions instead. See `evidence.json:missing_sources` and `missing_source_original_functions`.

`contracts.tsv` uses the requested ten-column schema and separates concrete operation boundaries, CPU last-use and unproved coverage. `hook-plan.tsv` uses the same schema; its original complete entry windows are **requests**, not installed hooks or safe original-body gateways. `names.tsv` queues role aliases for the single canonical writer; preserve existing meaningful names. `reproduce.py` regenerates the TSVs and raw evidence without executing the title.

## 1. Publication starts before the queue

### World lists and actual row identities

The early source boundary is `064C2BF0(EDI=source index)`, before its `064C2C38` phase-record load. The type35 path calls `064C2D20(RDI=update slot, RSI=selection mask)` at `064C2CA7`. That body reads `[slot+10]` at `064C2D5D` and a proxy at `064C2F08`, before publishing raw `{entity, proxy}` rows. The enclosing source slot must itself be protected; acquiring at the row store is too late. Fill return at `064C6AB4` is not a seal: `06210F50 -> 004B6BA0@06210F8E` sorts the same 32-byte rows in place. Its RDI is a pointer to a u32 work index, not the slot itself: it resolves C906720[index] through C906408+1D0 and constructs the slot at06210F86. `061C2610@061C2687` publishes this callback. Fill and sort belong to one mutable publication-builder interval.

`064C2BF0` has12 jump-table filler arms plus type3C→064CE340; the array/count-store derivation below is specifically type35, not universal to every filler. For phase slot `p=u32[phase+C]` and the captured signed bank `b`:

```text
R = qword[D4B61A8 + 548*b + 210 + 18*p]  // numbers in this formula are hex
world69 header = R+118
world70 header = R+140
world71 header = R+168
world67 headers = R+0, R+28, R+50, R+78, R+A0
header.capacity:u32@18, count:u32@1C, backing:qword@20
row stride=20 hex; entity:qword@0, proxy:qword@8
```

The 69/70/71 count writes are `064C3C8B / 064C3E50 / 064C3BEC` at `R+134 / +15C / +184`; corresponding backing cells are `R+138 / +160 / +188`. Earlier reports' `064C3DD3 / 064C3F54 / 064C4003` are shared row-store tails, **not exclusive proof of jobs69/70/71**: for example `R+0` count write `064C506D` reaches `064C3F54` through `064C50A7`. Job67's five independently tested arrays are consumed at `011FA2C8 / 011FA3D5 / 011FA47E / 011FA518 / 011FA5C2`; queue admission ORs their nonzero counts. Do not lose job67 while reasoning only about the three later lists.

### Exact accepted record and bank transfer

`01917610(RDI=phase)` transfers an existing protected publication; it cannot create the first borrow after raw rows were published. The earlier enclosing `019174A0` also reads phase viewport state. Accepted ring stores for 67/69/70/71 are `01917733 / 01917C3F / 01917D41 / 01917F45`; serial stores are `01917705 / 01917C11 / 01917D13 / 01917F17`. Picker serial/store are `01916959 / 01916987`. The record fields are:

```text
+00 viewport; +08 callback; +10 phase; +18 flags:u32;
+1C job type:u32; +20 serial:u32; +28 extra qword
```

Exact callbacks on the `01917610` producer route: `011F9F10` (67), `011FD3C0` (69), `01200FF0` (70), `011FC350` (71), and `01317B80` (picker, decimal type45 = hex2D). Both dispatch sites `08BD23B0..23BA` and `08BBEF4B..EF53` pass **RDI=phase, ESI=flags**, not a record pointer. The existing native central dispatcher has the popped record and is the proper attachment/take seam; do not alter the guest callback ABI or identify a lease by phase alone. The stock dispatcher also publishes the record in guest TLS at fs:[-418] (`08BD1BC0`, `08BBD149`) and clears it after use (`08BD1CEB`, `08BD2510`). Job67 reads that exact record type at `011FA271/433/576`. Preserve this genuine record-identity publication through native take/child execution; it is not a license to recreate the removed renderer-context TLS mirror.

Publishers use update bank `i32[E6B6FE8]`; consumers use render bank `i32[E6B6FEC]`. Both begin at zero (`08BCFDFD`). Normal kick `064FE7CD` precedes update-bank flip `064FE7E5`; alternate/initial kick `08BD3B05` precedes flip `08BD3B19`. Worker ordinary/discard drains flip render bank at `08BD278D / 08BD175B` before the corresponding CPU receipt. This is **paired rotation**, not a pointer-copy operation or a source-object lease. Deletion bank `E639FB0` is separate.

This callback set is not all records emitted by019174A0. That function first appends type66/hex42 (`0134EF90`, serial01917559, ring01917589). If B3F4EB0==0 it additionally calls06454820 at019175F2, then rejoins019175A3 and **still** tail-jumps01917610 at019175A7. The original ELF disproves an interpretation that this is an alternative instead of01917610. B3F4EB0 is set1 at064D3CCE in064D2A90; dominance/exclusion of the zero arm on every admitted lifecycle is unproved.06454820 has another type42 arm and uses09ED2950's six20-hex-byte records:

| Header index / type (hex) / mode | Callback A / B |
|---|---|
| 0 / 43 / 0 |06454E00 /06454F20|
| 6 / 44 / 1 |06455070 /06455190|
| 8 / 46 / 4 |064552E0 /06455400|
| B / 49 / 5 |06455550 /06455680|
| 9 / 47 / 6 |064557D0 /064558F0|
|15 / 4B / 7 |06455A40 /06455BE0|

Accepted ring stores include06454917/06454A5F/06454BEF. These are additional source-domain consumers or require a real init/lifecycle exclusion proof, not ignore-by-job-type. `evidence.json:alternate_queue_table` pins the table bytes and relocated pointers.

Bind any native handoff to `(image generation, queue lifetime/batch generation, accepted record address, serial, exact callback, phase, slot, captured source bank, R)`. A native-generated queue generation may distinguish native publication events, but it does not invent a generation for a guest allocation. Failed append, discard, shutdown and delegated-child retirement need distinct outcomes; record allocation/callback initialization alone is not enqueue success.

## 2. Picker ingress has its own seal

`01EB3210` consumes a request at RDI (entry overwrites RSI/RDX; decompiler extra inputs are not semantic arguments), returns a u32 request result in EAX, and updates request `+71/+72`. An earlier LOCK INC word at `01EB3355` is also part of ingress. The count reservations are LOCK-CAS instructions beginning at `01EB33F8` (+17A4,96-byte rows), `01EB352A` (+1D54,8-byte rows), and `01EB35ED` (+ED4,112-byte rows), not the following opcode byte. They reserve before their row bytes are filled; the 112-byte row has a raw pointer store at `01EB370C`. Count CAS does not publish completed row bytes or retain the referent.

`0036E3F0(RDI=phase)` copies ingress `+EE0/+17B0/+1D58`, counts `+ED4/+17A4/+1D54`, into pointer/count snapshots `+34A0/+34A8`, `+34B0/+34B8`, and the 8-byte stream at `+39AC` with count `+49AC`. It also builds separate culling storage at `+3490/+3498` from update-bank `R+0`. Reset exchanges at `0036E4AA/BA/CA` follow the copies. Snapshot protection must start before its first read, the730-hex-byte memcpy from phase+20 at0036E422; a queue hook after snapshot is too late. Its heap copies truncate the112/96-byte row counts to u8 (0036E7A4/0036E754), not arbitrary widened native counts. Source `0036E3F0.c:27–98` makes the shallow copy/reset order explicit.

Configured update graph `042FD320`, owner `D81E1F0`, contains world `061C14E0 -> 064C2BF0` and counted `061C2510 -> 0071BC30 -> 06210FA0 -> 064C2BF0`; picker ingress includes `061D6E30 / 061DBF50 / 061EBB50 -> 01EB3210`. Normal `01848C70` kind2 dispatch is followed by that graph's counted join at `018491A1..1DE`, then `01849890 -> 08BD3A50(1)`. But graph A also includes picker issuers `06265E50 -> 01EA8870 -> 01EB3210` and `06267E80 -> 01EB38F0 -> 01EB3210`. **The earlier update join cannot seal every request producer.**

Within A, `0627ABD0 -> 0645C4D0` invokes phase+90 at `0645C6DC`; picker relocation `A1BAE90 -> 0036E3F0`. Configured `0627ABD0 -> 0627DFA0` precedes phase+70 enqueue at `0627E283`; picker+70 is `019168A0`. `064FE420` joins A's counted work at `064FE615..63D`, before kick. This closes snapshot→enqueue→kick on the mapped route, **not all ingress→snapshot exclusions**, nor relative order of every world/picker phase. No null-viewport no-work substitution is authorized.

## 3. Deferred child graph: non-null and null routes are different

The shared node primitive's semantic guest ABI is:

```text
07D0A350(RDI=inner map, RSI=u64 key, RDX=outer,
         RCX=child, R8=DrawParams*)
node = {child:qword@0, outer:qword@8, lane:u8@10,
        word:u16@12, next:qword@18} // hex offsets, size20
```

Exactly three direct calls and two direct tail jumps were resolved for this primitive: `00CFAD3E / 00CFB01B / 02DC92CE / 07D09951 / 07D0998D`. `00CFABB0` gets actual child row arrays through wrappers `00CFAB30(child+124/+128)` and `00CFAB70(child+18C/+190)`; keyed rows have stride18 hex. `07D09830` matches outer `+37C/+380` rows by child identity and masks. The real child comes from the `outer+848` group graph at `0638A5B2`, outer saved at `0638A14D`. Its constructor/vptr/+108 joins include `063E0F90 -> A2603C8 -> 07D09830`, `063E13A0 -> A38AF20 -> 00CFAB70`, and `063E14E0/063E15F0 -> A38B6A0/A38B820 -> 00CFAB30`.

`02DC92CE` is the distinct **null child** path through `02DC8D40`, with outer address points `A38C5A8/A38C228` and +188=`06390950`. Non-null alternate outers `A38BEA8/A38BCE8` (and base `A38C068`) have +188=`06391B10`. These cannot be interchanged.

`07D0A350` is not the only publisher. `07D09BA0` writes the same raw pair under key0 at `07D09CD3..CF6`; `0638A060` inlines existing-bucket publication at `0638AA4B..AA86` and `0638ADCB..AE0A`. `07D0A350`'s pool CAS only owns node storage. Lane is `tzcnt(params[9]&1F)`, word is `u16[params+A]`; plain next/head/tail stores do not retain either object.

At `003E7D05`, replay publishes current key to map+3520; `003E7D15..D4E` replaces only params+9 low five bits and params+A word, then invokes **outer+188(outer, params, child)**. Next is read **after** the callback (`003E7D54`): last CPU use is later than the call operand loads. Non-null `06391B10` still needs its +355C gate/matrix selection, outer+190 and child+40. Those are mixed renderer paths, not CPU fallback. Null-child `06390950` instead owns its keyed predicate scope (`07D0F0E0` equality), outer+80=`028AC9A0`, `063424C0`, and outer+88=`0634FAB0`; it is not stock-safe either.

Map count/key clearing `003E801D/8024` and node recycling `06F684C0 -> 06F703E0` do not release an object reference. The domain must encompass all job67 drains `011FA3A3/4E6/628`, picker drains `013193BE/19565/196B5`, wrapper `003E8448`, and composite raw-self/recursive drain `003EC5EC/003EC932`, `003EC681/003EC9C8`, `003E831C/003E837F`. Deferred GPU work must contain owned CPU data and actual native resource leases, not these raw nodes.

### The optional bucket callback is now resolved

On new-bucket collection, `0638AE55..AE79` selects `010D8130` only for key9, otherwise null. This corresponds to selector9 child `063E1870 -> A38B3A0`, +70=`02FA4B60`, +108=`07D09BA0`. Key0 producer stores null at `02DC8FB2`. `02DC9370` copies temporary+330 to persistent bucket+340 at `02DC95C7/CE` on insertion; existing-key return does not replace it; rehash preserves it. Replay copies/sorts it with the row and calls it with **no arguments** at `003E7C5D` before the inner-key walk, even for an empty bucket.

`010D8130` tail-calls `010D8140` with EDI=1. Semantic `u16[C62BA40]==0` is source no-work. Otherwise backing `qword[C62BA48]`, optional access declaration81, and backing+28 bind all read/write legacy context (`010D8177`, `010D81D8..81FA`). **It is a binding operation, never an ignorable CPU callback.** Source publisher `039509A0` stores semantic/backing at `03950A7D/AD4`; `0648A260` resets and `064DAA70` releases it. Native `bind_tables/entries.rs` has binding machinery, not this installed callback owner. Acquire coherent source/backing generation and retain the actual root lease while translating it.

## 4. Writer closure: common helpers are often too late

- `06047E50(RDI=entity, RSI=linked, RDX=optional source)` first writes entity+34 at `06047E82`, then +94/+90/+B0 and linked fields, before virtual dispatch. Entity+28 is replaced at `06049ECF`, before nested receiver load/call `0604A194/19E`. Direct ingresses are `03CEE229` and `06047CF8`; the latter must still reach asset-record+50 at `06047D12`. A lock only on nested `0638CCD0` misses these writes.
- `0310D940` writes +B06/+B08/+830 at `0310D9AA/B2/CD`; `0310DEE9` is a callsite, not entry. `0638C450` mutates +B50/+B06 even earlier and continues after the common body. `0638CCD0(RDI=outer, RSI=entity, RDX=source)` first writes +830/+B06 at `0638CCF2/CD05`, even on its null-RSI false return; preserve AL. It changes +844/+848 child groups, invokes child+C0 and +78 and can reject/delete children directly. `00684800` is a nested +B06/array mutator with only0638CCD0 callers0638CF1D/0638D04F, not an earlier ingress. The three direct0638CCD0 calls are06048F6F,0604A19E and0310DEE9.
- `00333060` publishes outer `{key,mask,child}` rows (`003331AF..331C3` and siblings), growing through `03877C10`. `031117DF..11877` removes by child identity and compacts. Count can precede row bytes; no acquire fence makes those plain writers synchronized.
- Composite +28=`011BC160` exchanges +E4 at `011BC169`, drops dependencies/type14 before tail `011BC240 -> 011BC2B0`. Alternate +28=`011BC7B0` exchanges at `011BC7C1`. Queue iff `E639EBB==1 && (SIL!=0 || E639EBA!=0 || u32[self+10]==E639FB4)` at `011BC2B0`. Its caller011BC160 computes SIL from self+129 bit7 at011BC22E..239; the alternate011BC7B0 inlines that same semantic gate. Immediate branches inline deleting `037557A0/011BCBB0/011BC490`, not merely indirect+78. Two additional direct tails into `011BC2B0` come from `033CAC80` (write+180 at `033CAC87`) and `03962800` (write+41D8 at `03962807`). Both bypasses are full +28 virtual release entries (relocations A1B8F40/A34CA88), inlining +E4 exchange, +AA decrement,011BD2B0 and ring recycle after those first writes. All need an outer scope, not a queue-helper-only hook.
- Composite body+70=`011ABD60`: first vptr write `011ABD8B`, +150 exchange `011ABD8E`, referent decrement `011ABD9E`. Deleting+78=`011ABCB0` returns the slot at `011ABD47` after body. Alternate+70=`06389180` is the exact five-byte tail `E9 3B 03 8F FB` to `01C794C0`; first body write `01C794D8`. Deleting wrappers `01C793E0/01C79410/06390BB0` add free/pool return after that body. Scope must include wrapper completion, not just body return.
- `003A9F90` has seven decoded direct ingresses (two `00684800`, four `0638CCD0`, one `01C794C0`), calls child+8 **before** its first own store (`003A9FBA`), clears child backpointers, removes parent entries and frees+B0. Each caller separately returns the C0 record through `003AA0D0`; protect the pair. Direct child rejection+8 at `00684BF5/00684F8C` and `0638DB8E/DF59/E108` bypass it. Child factory set resolves to deleting bodies `003AA0A0/003AA3F0/003AA4A0/003A9E90/003A9CE0/003AA5A0/003A9970`, converging on `003AA240` **after derived cleanup**, sometimes handing detached `07D118E0` to counted work. Body return need not mean resource retirement.
- Queued deleting+78 at `011BC6C8`, `062742A8`, `08B25CA8`, `08B25D17` occurs **under E639F70**. Shutdown `064E5009/5068` bypasses that locking loop. The conditional render poll→drain is retained, not promoted to universal exclusion.

### Independent +E4 replacement is also a writer

`032E6050(RDI=proxy, ESI=new u32 handle)` retains the new E63EF60 record via LOCK INC +AA, exchanges proxy+E4 at032E6090, then decrements/resets/recycles the old. Direct callers are006A786B,0507557E,058EAF77,058EF3B5,059665EB,06048836 in owners006A75B0/05075550/058EA8A0/058EF040/05965720/06047E50. Hooking06047E50 alone misses five.011BD2B0 also has independent owners00D58750/011BB690/01CAC1F0/0423A150/08B9CE30. The class/referent alias join for each is still a concrete source prerequisite; calling the reset a common decrement/release is wrong. Protect before the new retain as well as the exchange, preserving actual return registers (the decompiler's char result is not a new bool ABI).

### Dependency and renderer halves cannot be hidden behind a trampoline

+E4 release decrements record+AA before `011BD2B0` reset and ring recycle; other callers inline the decrement. Type14 drops before `01913AB0`; `00BDCFC0 -> 00BDCFD2` is independent. Composite+150 has independent `011BBFD0` and `0637B0F0` release routes. A hook on final reset/free misses earlier source mutation.

Some operations above are ordinary CPU ownership work and must continue, but the **whole bodies are not certified CPU-only**. `01C794E8 -> 0039E860 -> 00C88D30` and `011BCBE0 -> 00C88D30` release console resources; composite `011AC2E1/2EF` and strong/weak drop callbacks also need actual owner joins. Existing inside-body native texture/descriptor cuts are not a proof of full source exclusion or authorization to replay mixed renderer code. Exact CPU refcount/array/free semantics must be preserved while resource operations terminate in existing native owners; a complete decoded split remains required.

## 5. +150 source record, +158 selected alias, and three writer arms

On composite `A34D1F0`, +1B0=`06374D10`; direct ingress `02C34343` supplies entity+28. `06374D10` and `0637B150` (ingresses `05C3EF65/05C3F36C`) either update existing S=`outer+150` in place through `05C71CA0`, or allocate a 944-byte `B9C2720` pool record with refcount1, initialize it, publish+150 at `06374FF8 / 0637B390`, then drop old. `06371200` starts writing at `0637122F`, takes+150 at `0637157F`, calls `014BF330` and conditional `014C08B0`, and publishes selected alias+158 at `063718D7`. Sibling `014BF6F0` writes at `014BF718`, publishes/clears alias at `014BF9FA/014BFF99`. **+150 is the source reference; +158 is a selected alias, not a second retain.** Protect null publication and earlier mutation too. The continuation `00351970` queues old IDs for later retire; BVH/resource work below it is not a blanket CPU leaf.

`05C71CA0` writes S+3A3 at `05C71CCC` before any deferred choice. With pending bit1, it selects exactly one arm:

1. arg4/CL: embedded callable. Payload is the aligned address `(S+317)&~F`, containing three qwords `{S,entity,definition}`. S+358/+360/+368 are **invoke/copy/drop function fields**, not the payload. They hold `05C707A0 / 01E77230 / 000012D0`. Replacement/teardown may drop without invoke. The drop is bare RET, so an overwritten pending writer releases nothing; do not invent dependency retention or cancellation acknowledgement from that call.
2. arg5/R8D: queue `05C707A0` through `0071BC30@05C724ED`. Copier copies24 bytes, retains none of the three pointees.
3. otherwise: invoke body inline at `05C72501`.

All rejoin at `05C72506`, **not** a safe CPU continuation boundary; further `05C63A80`/resource work remains. Embedded invokes in `05C44070/05C444B0` are `05C44152 / 05C44313 / 05C44408 / 05C445AE / 05C44685 / 05C44759 / 05C44810`; invoke/drop/clear ordering must survive. `08ABE6B0` invokes queued work before dependency/wrapper count retirement. Submit return is not retirement. Separate submit at `063752EF` is `063745E0`, not another invocation of this child.

`05C707A0` forwards `{S,entity,definition}` to `05C707C0`. The latter writes three effect records at S+120[]/count+148; resource results S+220..240; lookup keys/IDs+2E0..2EC. For entity+30==3 it reads definition+98/+A0's 40-byte rows and grows/copies/frees/appends S arrays `(capacity,count,ptr) +248/24C/250` and `+258/25C/260`. It reads `E76F230`; it does not publish that table. `05C71940` also changes a shared lookup-node byte before the effect append. Deferred type8 teardown in `00C87C80` can free these arrays and return S. A writer transaction must include actual embedded/queued invocation or cancellation/overwrite and completion, plus parent publication/refdrop; a mutex around `05C71CA0` return does not cover it.

## 6. Post-drain +50 is real work

Installed owner+50 resolves to `03F66D10`, **not RET** (+48 is RET). After the queue drain, `08BD49AA` invokes it. `RenderJobQueue+8 !=3` and `E7996F8!=0` gate `03F66DD0 -> 02F38C10 / 02F39910`. Keep the repeated exchanges (including CD80644), the **two** `002A5430` calls when C02BFFC==1, `03F66E00`, and final counters.

`02F38C10` conditionally runs `08D46630`, `00E4BFD0(XMM0=float[CDC6AFC])`, clears CDC6B00, and always tails `01A96E20`. `081F9707..9735` duplicates that sequence. These reach effect-instance creation and asset/streaming callbacks, not merely table zeroing. `02F39910(RDI=PtFx state)` conditionally waits `[state+2B790]-1`, merges masks, rotates/compacts112-byte records and calls A/B/A at `02F39A05/15/2C`; its batch release body `08D2C1B0` drops dependencies and invokes deleting+8. No PtFx-to-world referent alias is established merely from this call chain. Do not put its semaphore wait under an assumed world writer lock.

`002A5430` is not only post-drain: scheduler callback0626DBD0 calls it at0626DBD4, registered042DA553 under key830D5D68. Both routes require the same retire ownership. `002A5430` directly recycles live-bit records before callbacks. The 24 callback qwords BF8F970..BF8FA28 start zero and have no static relocation. The decoded constructor clears and four non-null stores identify:

| Slot / store | Target and concrete backing |
|---|---|
| BF8F988 / 0652B736 | `002A5920`, three-bank retire list, pool C032188 published037C92F7 |
| BF8F9A0 / 0652B73D | `002A5880`, scratch-bank BF8F578; cursors BF71BE8/BF71C00 written by014435C0 |
| BF8F9C0 / 0652B752 | `002A5360`, distinct three-bank list, pool BF71B98 published037C9547 |
| BF8FA00 / 0652B759 | `00A6B540`, pools C02EF88 and 192-byte-stride C02F008 published037C9857/038D7809 |

Remaining20 slots have no nonzero producer in the executable RIP-reference census; this does not prove absence of arbitrary indirect stores. `06371200 -> 0653C490@063720DA` queues reserve IDs used by the final callback; `00351970` queues BF8F640 and sibling typed retire IDs before these callbacks. This is a real source retirement edge, not proof that all those backings equal S or its child arrays. Equal28-byte strides are not pointer identity. The exact admitted-read/retire alias join still needs closure before excluding these operations from the domain.

### Type30 registry and map writers joined from the sibling source receipt

The completed source receipt `ecda5f54487479ff33ba51c188281cc2fa7e8438:docs/engine/native-world-resource-contract/README.md:122–131` supplies additional shared-domain writers; it does not supply the production CPU borrow. These are joined into this authoritative contracts.tsv, not merely mentioned as an external addendum:

- Registry publication must enter before00CCDFC0's00CCE9C9 store, retaining writer ownership through00CCB2C0 factories and06738BD0 plain assignment. Full clear00CCFAC0/00CD1A60 and selective00CD16D0/00CD4D90 enter before unlink/destruction.
- Parameter-buffer maps:03828380 default+semantic+keyed initialization,064D9FF0 whole insert/rehash/seed/publication,0699D430 teardown. A resource-owner acquire must coherently clone its actual immutable storage-buffer generation and initialized range.
- Image maps:064D9620 including semantic064D978B,04090E10 complete default/keyed publication, nested064D9830. Its occupancy/count064D9AD9/ADD precede key064D9B57 and null root064D9B5C; caller04090F87 later publishes the actual created image. The lock interval must include caller assignments, not just insertion. Image shutdown064E8860(stage1) drops default064E8880 and keyed064E8B76 before clearing; it retains table storage, not a free/null of the whole allocation. Do not mix siblingCC65B30 with the selected image mapCC65B38/40.
- Bootstrap06486730 clears both headers/defaults/semantics and must be proved earlier than readers or enter the domain. Native lock order is world source admission → misc OR texfamily owner lock → short coherent lease capture. Avoid simultaneous owner locks and callbacks into the world domain while an owner mutex is held. Broader callbacks may allocate/upload/wait; never run them inside a render read borrow or a dependent-job join.

The sibling also closes the heterogeneous factory/getter source set and defines owned structured/image pair acquisition, dual primary/optional-secondary buffer sinks, tight initialized image prefix and actual upload receipt requirements. Its implementation prerequisite t_f5999ba5 is already linked into the constructor card; do not duplicate that worker or its files here. This source-domain gate must nevertheless cover the original map writers before claiming source capture safe. The extractor pins their available exports and selected original publication/decrement instructions locally; complete field recipes stay in the cited sibling contract. No sibling report is imported as runtime code or claimed installed.

## 7. Deadlock-safe integration obligations — no fake issuer

Chosen architecture remains **one** native world publication/capture/writer domain, not per-bank, per-type, per-registration or per-callsite locks. There is currently **no truthful production issuer** of `TitleProducerBorrow` on this source/runtime. The required interval begins before the first source/slot reads in publication and ends after the final raw CPU read of both traversals, child/outer replay, callback and abort. It is not bounded by a GPU fence, list-vector copy, node pool lock, graph callback return or queue kick.

The following are finished negative diagnoses, not optional advice:

1. A writer wrapping `011BC160/7B0` can take E639F70. A drain already holds E639F70 while invoking deleting+78. Therefore adding a blocking domain lock only to deleting entries creates `domain→bank` versus `bank→domain` inversion. Admission must be outside those drains; inherited writer scopes cover converging nested bodies. Acquire order is domain admission → bank/object locks; release original locks in original order. Do not reacquire or upgrade on nested teardown.
2. A raw publication lease held until a future worker runs can block a same-thread writer **before that worker's kick**. Waiting at such a writer stalls the producer that must reach the kick. A lock around worker rereads, or a new unconditional CPU/GPU wait, cannot solve this cycle. Writer deferral is not authorized by merely copying its arguments: many callers use return/status and continuation synchronously, and embedded children carry unretained dependencies.
3. A domain scope held over `05C71CA0` parent and queued child cannot be a normal thread-affine mutex handed across threads. Conversely dropping at submit leaves S arrays writable during capture. Need explicit transaction/ticket inheritance through queued/embedded invocation, drop and actual counted retirement, and prohibit a blocking join under an admission needed by the child.
4. Snapshotting both lists early into one Vec is not semantic equivalence to two fresh traversals with a barrier. Native synchronous source capture can avoid the pre-kick deadlock **only after** its data prerequisites/ordering and source-to-owned conversion are proved. No report here authorizes changing the second traversal's source observation.
5. Retain the proven A previous-batch receipt and B counted shards from `../native-world-list-contract/scheduler-closure.md`. B kind1 ingress may precede the later receipt; previous state-dependent wait is not a dominator. Queue kick, scheduler retirement, render CPU receipt and GPU completion remain distinct.

### Concrete proposed seam, explicitly not implemented/authorized yet

The lifetime owner should own non-public constructors and make `world_job/native_world_state` consume opaque tokens, not manufacture them:

```text
begin_source_read_or_publish(source_identity) -> PublicationBuilder
seal_and_capture(builder, completed_ingress, stage) -> OwnedCapture
attach_to_accepted_record(exact_record_identity, capture) -> PublicationTicket
take_or_discard(exact_record_identity) -> OwnedCapture | DiscardReceipt
writer_enter(source_operation) -> inherited-or-exclusive WriterTransaction
writer_child(transaction, actual_callable_identity) -> ChildWriterTicket
writer_child_invoke_or_drop(ticket); retire_after_actual_cpu_ack(ticket)
```

`OwnedCapture` must own every required CPU byte/selected child/material input and coherently acquired native root/view generation/range lease. It must not be a wrapper around raw guest pointers or guessed allocation IDs. Stage-local capture and actual renderer profile/barrier ordering belong to `world_job`; source read admission, invalidation and identity transfer belong to `sched/native_world_state`; source conversions use existing primitive/effect/material services. Do not add a second resource catalogue. Publication failure/discard must preserve original scheduling, abort state and previously recorded GPU leases.

The source-family census is intentionally not called exhaustive:01EB3210 has22 direct sites in17 owners,064C2BF0 has13 direct caller owners, and renderer-source families other than type35 need their own inclusion/exclusion derivation. This API still needs two engineering prerequisites: (A) an exact ingress seal/capture scheduling contract that cannot wait on an un-kicked record and preserves stage observation; (B) complete CPU/native-resource splits plus retirement/alias closure for the now identified source writer graph and retire banks. These are source/architecture work, not human decisions or a reason to run the title for discovery. Concrete cards `t_44a1cac6` (ingress seal/pre-kick capture scheduling) and `t_e2274ffd` (mixed writer/resource-retire recipes and alias closure) are created and dependency-linked **into this card**, without waiting on this incomplete card or its constructor child. Each has a fresh private worktree, exact0eacbdde source receipt, explicit specialist role and disjoint output directory. This card auto-resumes after their finished source handoffs; it is not marked complete to release production jobs. We do not label a proposed method a complete deadlock proof.

## 8. Version, bytes and reproduction

Run in this worktree:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-world-lifetime-contract/reproduce.py --source-root D:/SkylineVice
```

This hash-checks the original image, verifies GNU-EH search entries against FDE starts, decodes requested spans from their containing original entries, emits whole-instruction entry windows, verifies the listed vtable relocation cells, hashes available exports, and includes raw original functions for absent exports. Requested CAS addresses one byte after LOCK are explicitly aligned back in evidence, never disassembled as independent starts. Span ends are instruction ends. Code bytes, pseudocode hashes and canonical-Git extractor hash are separate scopes. Windows checkout line endings do not alter the extractor's Git-byte hash.

Use the existing named eboot/version resolver for every entry/global. Original1.0 VA/bytes cannot be copied into1.002 on mismatch. Parent must check original bytes at resolved addresses, replay **only separately certified CPU windows**, preserve SysV nonvolatile/argument/return registers, stack alignment and guest TLS, and respect installed-prologue ordering. Entry fingerprints in `hook-plan.tsv` deliberately do not license original mixed bodies or constructor bypasses. Entry windows06210F50/0390ACE0/03F66DD0 include RIP-relative or rel32 instructions and must be relocated, not copied verbatim. Exact tail alias06389180 may resolve to the same owner but is not arbitrary jump normalization. Shared entry owners serve all callers; the maps' instruction sites are evidence, not a request for per-callsite adapters.

Executed verification is static extraction plus Git whitespace/content checks only. Independent Reviewer-Claude verified the first121 spans,47 entry windows,20 relocation cells and18 missing-source function hashes against the original ELF, and identified the extra queue, TLS, rebind, scheduled-retire and ABI corrections now joined here and into the authoritative TSV generator. The reviewer's own zero-gate branch wording was corrected against019175EF..75FA:06454820 returns then01917610 still runs. Additional evidence was locally extracted again; no second full review is claimed. The generated count receipt is in `evidence.json:counts`; runtime/installed/nonempty draw acceptance remains false. Canonical name application/save/reopen belongs to the single writer and is not claimed by this queue.
