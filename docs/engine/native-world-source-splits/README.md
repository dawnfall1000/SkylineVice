# World source writers: CPU splits and resource retirement

## Authority and release gate

Static source/ownership checkpoint for `t_e2274ffd`, into `t_37f7eab5`. Baseline **`0eacbddec779c5933e3b7c9185d2f4f566b892d7`**, including runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; no legacy `ed3e0a2b` tree. ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA-256 **`8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`**. Addresses and offsets below are hexadecimal unless explicitly identified as decimal/byte counts. `S` is the record referenced by `outer+150`; `outer+158` is a selected **alias**, not a second strong ref. `R` below is the *different* shared source-handle record, not S.

**No production lifetime issuer or complete installable mixed-writer continuation is claimed.** This closes the concrete source alias, derived-delete and terminal-retire branches described below and supplies their operation interfaces. A complete instruction footprint is retained in `evidence.json`, including functions too large for bulk pseudo-C. It is not a claim that every mixed material/SMH numerical body has been translated or that an owner publication receipt already exists. The still-closed gates are explicit in section 9 and the machine evidence. No race or universal stock exclusion was observed/proved. No runtime, installer, main tree or canonical IDA edits, tests, builds, GPU/window fixtures or boots were performed.

Authoritative `contracts.tsv` and `hook-plan.tsv` use the lifetime contract's ten-column schema. `reproduce.py` owns their rows; corrections go there, not only into this narrative. All hook windows are original-FDE whole-instruction **fingerprints/requests**, not authorization to replay a mixed original body. Name rows are proposed role aliases for the canonical single writer, preserving meaningful existing names. The sibling capture/seal task owns operation scheduling and stage equivalence, not this writer API. Its newer findings supersede the baseline lifetime report's incomplete queue-family census: the filler is decimal35/raw23hex, normal queue has 19 arms, and optional queue executes A then B, not an A/B choice.

## 1. Independent source handles really alias admitted readers

### One shared source-record family, three distinct rings

`032E6050(RDI=proxy, ESI=new_handle:u32)`:

1. If `lo16(new)<=4FF`, resolve `R=E63EF60+B8+B0*lo16(new)`; require nonzero `u32[R+A0]==new`; LOCK INC **byte** `R+AA`.
2. Exchange **u32** `proxy+E4` at `032E6090`, even when the new value cannot be retained.
3. Validate the old full handle in the same way, LOCK DEC byte `R+AA`, then separately reload it. Zero calls `011BD2B0(R)` and attempts the bounded `E676018` full-handle ring; payload precedes sequence. A full ring skips publication, not the exchange/reset.
4. Preserve actual return registers; pseudo-C's `char` is not a newly invented boolean ABI.

Six direct calls are verified at `006A786B/0507557E/058EAF77/058EF3B5/059665EB/06048836`. Five lie outside `06047E50`. `006A75B0` resolves the tagged entity pointer and passes `entity+28`; the component setters use `[component+8]&~F`, then `+28`. `058EF040 -> 066F9400 -> 0423A150` produces the handle stored in entity/component `+1F4`; `08051110` publishes entity `+290`, which `05075550` passes to the same setter. `003E85D0.c:3446–3475` resolves the actual proxy `+E4` back to this R. These are possible aliases, not different classes that can be excluded by name.

`00D58750` selects a nonzero asset-row `+78` handle, retains the same R at `00D588F3`, exchanges **child+50** at `00D588FA`, then drops the old at `00D5893A`. Constructor-matched `A2603C8` has `+10=00D598C0 ->00D58750`, `+0=003AA240` (exchange that same field to zero), and admitted `+108=07D09830`. The other admitted derived tables also connect collector and setter. This proves an actual reader/release join, not just equal offsets.

The full-release ingresses already found by the parent remain mandatory:011BC160/011BC7B0/033CAC80/03962800 exchange+E4 and drop its source before queue/delete;011BCBE0 also independently exchanges+E4 at011BCC53, drops/reset/recycles and continues base cleanup.011AC310 tails into this base; direct00C93600/00C95BA0/063DFxxx users bypass any composite-only scope. Include all16 direct011BD2B0 call sites, not just the setters below.

Additional independent ingresses must enter the same domain **before** their own mutation/retain/decrement:

| Entry | Source join and earlier operation |
|---|---|
| `011BB690` | Walks 56-byte asset rows at owner `+64/+68`, drops full handle `row+30`; later clears row flags/+30/+34, exchanges SMH `+20`, and can drain stream `+24`. |
| `01CAC1F0` | Validates full handle, R+58 owner and R+60+8*lane identity; source drop `01CAC49C`; separate branch clears R+AB and invalidates active ranges at `01CAC657..74E` **without full reset**. Its row-state writes precede those drops. |
| `0423A150` | Retains/initializes before reset, publishes output+4 at `0423A985`, asset row+30/+34, and lane identities/counts at `0423B482..B513`. Three old-source drops at `A6E5/AA9B/BCB8`; allocation-failure range invalidation at `B53D..B641`. |
| `08B9CE30` | Same generation/owner/lane join; inline source drop `08B9E99B`, separate R+AB/range invalidation `08B9EA6D..EB54`; do not certify its huge mixed body CPU-only. |
| `05C63A80` | **Publish indexed S+110[i] first** at `05C67CFD`, then only if changed retain new at `05C67DE3`, drop old at `05C67E30`. Different operation order from `032E6050`; do not homogenize it. |

`0604882C ->01CAC1F0` may invalidate the asset row **before** `06048836 ->032E6050` clears the proxy. The entry-level entity writer scope remains necessary. The earlier parent report's rebuild/release scopes remain in force; these are additional paths, not replacements.

### Exact last-source reset footprint

Original `011BD2B0` stores, in order (see complete FDE and selected spans):

```text
R+58:q=0; +AB:b=0; +A0:q=0;
XCHG +A9:b=0; XCHG +AA:b=0; XCHG +A8:b=0;
R+00..0F=FF; R+10..3F=0; +40:q=0; +48:d=3F800000; +60:q=0;
for lane i=0..3, in order:
  old = u32[R+90+4*i]
  if old != FFFFFFFF and D[old].live != 0:
    LOCK DEC D[old].refs
    if zero: D.pending=1; attempt E63EFA0 pending-fit ring publication
  R+90+4*i=FFFFFFFF; R+80+4*i=0
  for i=0..2: R+68+8*i=0
```

Leave `R+4C..57` (including +50) and `+AC..AF` untouched. R+A0 is invalidated before the range drops. The three rings have different identities: `E676018` recycles **full source handles**; `E63EFA0` carries **bare range indices** as pending-fit hints; `E63EF70` recycles free range indices/tags. Their receipts are not interchangeable. No new object generation may be inferred from any ring slot/address.

## 2. Dependency IDs terminate in actual mode-7 byte ranges

`025CED50` constructs 1,280 × 20-byte rows at `[E63EF68]` and the rotating owner `E63EFC8`, mode7, 163,840 units of 16 bytes. A dependency row is `{live_tag:u32@0, refs:u32@4, begin:u32@8, end:u32@C, pending:u8@10, moved:u8@11}`. It is **not** a descriptor ID. `025DC340` first reuses a fitting pending range (`refs=1`, word+10=0, same tag/interval), otherwise reserves capacity, takes the free-index ring and publishes a new interval. Last ref sets pending even if the hint ring is absent/full.

`08B48560` sets R+AB, allocates IDs from R+80[] sizes, publishes R+90[] before filling. `08B48B09..B70` reads `[begin,end)`, writes R+4*i=begin, and calls `0899F500(mapped_E63EFD0+16*begin, end-begin, R+20+4*i,...)`; that body writes/copies the payload. Separate failure/inactive sweeps clear +AB and release valid active-lane IDs. `06221210/08B7F8F0` update R+A4/A6 and exchange dependency moved bytes. `01353AE0` selects the rotating child by the full handle/lane mask; `026044D0` declares/binds its actual view. A retained CPU R does not independently retain that range's native contents.

The mapped-base lifecycle is mutable source state too:06221210 and08B7F8F0 clearE63EFD0 before reclaim;06221210 and06AAD150 remap it through0133E600;08B48560 skips filling while it is null.0625AA20, registered042D0F3C, calls08B7F8F0 and three other pool reclaims, clears **R+50 for all500hex rows at0625AA82**, and for each live+AB row reserves80 frame bytes with E639E68 cursorCAS, publishes its snapshot pointer atR+50 at0625ABEF **before copying** R+00..4F. This is a new earliest writer/capture interval, not covered by011BD2B0 (which intentionally leaves+50 untouched). Its later011B89F0 drain is not certified safe under blocking world admission.

`08740000` is a **shared four-pool primitive**; this section describes only its RDI=E63EF60 source-pool invocation. It is **pressure-gated**, not a universal frame-end grace period. It drains hints through `08739BE0`, scans pending rows, credits spans, returns tags, then clears refs/tag/pending+moved/interval. It repacks live **metadata**, marks movement and changes offsets; it does not itself copy payload bytes. Backing teardown is separate at `064DE825/83A/850` (child roots), then `064DE860/86D/882` (wrapper).

Native operation: `acquire_source_range(actual_source_publication, lane, expected_full_handle) -> OwnedRange{backing_publication, rotating_lane, begin, bytes, access, lease}` must acquire the interval and root from one owner publication under CPU source admission. `invalidate_ranges` only clears AB/active IDs and the evidenced A4/A6 fields; it is not full reset. `refresh_ranges` publishes content and readiness through the existing root/upload owner. `retire_or_move_range` closes new acquisition of the old interval and keeps old **contents** unreusable while any recording/completion lease can read it. No GPU wait under source admission; pending/refzero/ring/CPU unlock is not GPU completion. Exact remaining source-to-native range publication integration is a prerequisite, not supplied by this proposed interface.

## 3. Composite refdrops, controls, and final S reclamation

`011ABD60` first stores the vptr at011ABD8B, exchanges outer+150 at011ABD8E and performs its last-source-reference work. **Later**,011AC0D7 clears `[outer+AA0]+35` under `C38C630`, clears outer+AA0, then calls the two callable **drop** slots `outer+A98` and `outer+A30` at `011AC2E1/2EF` with `(outer+A47)&~F` and `outer+9D0`. Mapped producer `06374D10` installs invokes `063745E0` or `06375440->06375450`, copy `0047CBA0` (32 bytes, no retain), drop `000012D0` (**RET**). Replacement and invoke/drop/clear in `05C437A0/05C449E0` are distinct writer ingresses. No-op drop does not acknowledge queued invocation. Continue the CPU arrays and tail `011AC310`; deleting wrapper pool return occurs later.

`011AC310` passes nested header `[outer+870]+18`, then `+8`, to `011AC500`, then frees the 0x28 parent. `011AC500` walks count+4/base+8, row stride20; each row first drops controls in its stride10 child array (count+14/base+18), clears/frees it, then drops row+8 control. Each drop: LOCK DEC dword ctrl+8; **only when that strong count reaches zero**, invoke +10 and then LOCK DEC ctrl+C; only on that weak zero **reload vptr** and invoke +18. A surviving strong count skips the weak decrement. Constructor/cache joins resolve `A1BA560/590/5C0/5F0`: +10=`063E37D0/063E3800/033054C0/063E3830` clears the corresponding workspace bitmap unless offset is FFFFFFFF; +18=`003A4C50->003A4CA0` returns the CPU control shell. This is not buffer destruction. Existing `startup_skin_flush.rs` stages CPU bytes before these drops; bitmap release still does not license overwriting native slices used by earlier draws.

`011ABD60`, `011BBFD0`, `0637B0F0` exchange outer+150 before decrementing S's dword ref. On last ref: exchange S+3AC to0; if old bit0, walk S+E0/E8 stride10 and release its SMH handles, decrement E676724; set word S+3A0=0 and byte+3A3=3. They do **not** free S or clear selected outer+158. Preserve wrapper-specific returns: composite pool B3F5C48, alternate clear path B3F5C50, or `0637B0F0` +8F8 free/clear and tail. Shutdown has independent inline +150 exchanges at `06038A64/06038B6E`.

Positive retire alias: `003EC3C4/D4/DC` reads `[[outer+158]+270+10*selector][row]`; type8 `00C87C80` frees **those same S+270 fields**, plus producer-grown S+250/+260. `05C745A0` queues the actual S pointer/tag8 at `05C7477A/7E`; `05C74A00` dispatches the actual 16-byte row. Shutdown drains all three lanes under B10C980. Type8 drop at `00C88A42` calls S+368 on the aligned triple (mapped drop RET), frees CPU arrays/nested wrappers, returns S to B9C2720 at `00C88275`, then clears record tag/pointer. It does not recheck refs. Protect before first cleanup and maintain CPU drain identity; stock lane age is not a native GPU fence.

## 4. Derived children and detached map: not one synchronous destructor

Factory rows `A34CF88..A34D1C8` (stride40) are joined to actual constructor vptr stores and +8 relocation cells:

| Constructor → vptr | Deleting +8 | Derived CPU order; object slab-return size |
|---|---|---|
| `063E0F90 ->A2603C8` | `003AA0A0` | common only; 2A0 |
| `063E10B0/1C40 ->A38AA80/B520` | `003AA3F0` | set AA80; clear arrays F0,A0; 120 |
| `063E11A0/14E0 ->A38B0A0/B6A0` | `003AA4A0` | clear128; setAA80; clearF0,A0;198 |
| `063E12A0/15F0 ->A38B220/B820` | `003A9E90` | same sequence;190 |
| `063E13A0 ->A38AF20` | `003A9CE0` | clear200,190; setAC00; clear128; setAA80; clearF0,A0;218 |
| `063E16F0 ->A38AD80` | `003AA5A0 ->003AA5D0` | packed+388 release; qword+368=6; clear1A0; then128,F0,A0;390 |
| `063E1870 ->A38B3A0` | `003A9970 ->003A99A0` | selector9 resource/string sequence below;1F8 |

Array clear order is count=0; free nonnull/noninline backing; capacity=4; backing=0. For A0/F0/128/190/200 capacity/count are -8/-4 and inline+8; 1A0 uses -10/-C/+10. `003AA0D0([child+10],child,size)` clears ceil(size/64) slab bits, and returns only an empty slab, distinct from the caller's separate return of the enclosing C0 record. **ELF correction:** in `003A9F90`, `003A9FAD` loads child, `003A9FBA` is the **+8 CALL**, and `003A9FC6` is the first own store. A previous diagnostic request `003A9FB1` is inside the load; evidence records alignment explicitly. Do not copy the intermediate-byte request into an installer.

Nondeleting slot+0 bodies are also real ingress:07D14F80,07D19E50,07D1AFC0->07D16730,003A99A0 and003AA5D0 perform derived cleanup then tail003AA240 **without child slab return**. They need inherited writer protection and actual detached-map retirement, but must not be forced into the deleting wrapper's slab return.

Selector9 order: set B3A0; packed+150 release; stream+1A0 then+1A4; set embedded+148=A260260; destroy string+1D8; set+148=A260230; release stream+1A4 then+1A0 **again**; reread/release packed+150 again; destroy string+128; then base arrays. Packed release uses one-based low29 index/high3 type delta from 9C88E00, excludes type4, and writes80000000. Stream release XADDs80000000, preserves negative diagnostics, bit28 and low28-sentinel rollback, conditionally invokes `011B89F0([E5565A8],id)`, then exchanges0FFFFFFF. This can recurse, wait and drain unrelated streaming operations; it is not safe to place an assumed blocking admission across it without the callback-order proof.

Common `003AA240`: vptr A260290; exchange child+50; shared source-handle drop/reset/ring; take child+8 map and clear it; submit one-qword `{map}` via0071BC30 at003AA3A1 with owner[E758048], invoke07D118E0, copy0047CB90, drop000012D0. The drop is RET; copied payload retains nothing. Child slab return can precede detached CPU retirement.

`07D13480` publishes that map and creates A295B20 clones via00C7CAE0 at07D13972, then stores `{key,instance}`. Admitted derived+40=0032AF00 reads those same map values; type0 instead has07D14890 and is not an alias by normalization. `0310D940` also destroys the map **inline** before rebuild (release0310E2D1 and resets), bypassing the detached callable. `07D118E0` visits occupied control bytes in ascending lane order over110-byte blocks:16 controls +16 `{key,value}` entries, delete each nonnull value; no key drop or row-value scrub. Preserve u32(count<<4) iterator width and count&0FFFFFFF end. Then03D35790(map) resets controls/count/backing; reload payload/repeat conditional reset, conditional backing free, free16-byte header. Native child ticket retires after actual invoke and the08ABE6B0 wrapper dependency/count protocol, not submit or noop drop. Failed append/overwrite/cancellation must have distinct outcomes.

## 5. Exact instance-delete resource split

`delete_detached_clone(ClonePublication, ExclusiveDetachedOwnership)` is a **proposed** native operation, not an installed API. Constructor00C7CAE0 allocates38 bytes, installsA295B20; +8=00C88D30. It sets instance+30 bit2 at00C7CC8C, marking copied dictionary/list links borrowed. Producer07D13BD0 can replace a copied pass row after02C286B0/free; the owner must track replacement, not only initial construction. Delete callers07D119B1/07D13C01/07D13D47 consume no return value.

Exact order/footprint for this clone:

1. Store vptr at00C88D59. Visit u16 instance+18 qword pointers at+10, ascending. Each nonnull pass row P is40 bytes; E=[P], D=[E].
2. If E and u16 P+3A nonzero, visit u8 D+1 qwords at[P+10]. Drop only negative words whose low63 bits are nonzero. After each full resource operation clear that exact lane at00C89781. Leave positive, zero and signbit-only values unchanged. P+10 aliases the CPU block, not separately freed storage.
3. If P+30 exists, retire16-byte `{address,last_use_epoch}` records in order: u8 D+0 constant ranges sized by u16[D+18+2*i], then one trailing record **only** if u8 E+CFD nonzero, size4*E[CFD]. Free that records array and clear P+30. If P+3A nonzero, free nonnull P+8, clear only u16 P+3A; do not invent pointer-zero stores to P+8/+10.
4. If P+28 header exists (`capacity+0,count+4,rows+8`), visit every nonnull aux in order, retire it, then count0/free rows/clear pointer+capacity/free header. Preserve stock repeated reset after reread. Clear P+28, free P.
5. Borrowed bit2 suppresses both dictionary decrement at instance+8 and null-terminated backing list at(instance+30)&~7. This exclusion is constructor-proved for the00C7CAE0 borrowed mode only, not the whole A295B20 class. `02F10310([instance+20],u16 instance+2A)` walks24-byte records, frees row+8 iff u16 row+12 nonzero, then storage. Free instance+10 iff u16+1A and pointer nonnull; free instance last. CPU frees must retain the title allocator/AMPR disposition, not host free.

Resource operations (in that order):

- **Tagged texture/reservation:** `00C89747..81` locks E376350+4*(word&1F8), indexes16-byte[E76F230] by u16[tag+6], subtracts20 from entry+8, finalizes only if new value and u16 entry+A are zero. `00C89822 ->00C7B100` is `(RDI=untagged_object, RSI=&entry)`, returning detached backing. Whole reservation: round backing+18 down64KiB, round u32[+8]*(u16[+C]&FFF) up64KiB, title buddy release002ED3C0, clear+18. Suballocation:38-byte descriptor row E75A810 indexed low12 tag, entry+C and9E7FDF0 size classes;002EED70 returns a slab slot, unmaps buddy range only when slab empties. AdjustE55D3A0 by actually released bytes. Clear/recycle table entry viaE381C30, clear tag+6, decrementE381C38; **unlock before00C87990 backing drop**, then clear pass lane. This is not a Vulkan sampler delete. The resource lane factory and owner vtables resolve through083FA640->08480C50->002ED3A0 AMPR unmap; the native AMPR PLT implements I/O/mapping, not a joined tag publication lease.
- **Prebuilt ranges:** compare qword epoch against zero-extended u32(frame_epoch-3). Old/equal releases ceil(bytes/16) bitmap units at[E3F52E8] (zero bytes does nothing); newer appends `{address,epoch,bytes,16}` underE3F5300 to `(head+min(u32(epoch-threshold),2))%bucket_count`, including zero bytes on that arm. Original0198943F drain is not a native completion receipt. Native retire unpublishes the exact range publication and preserves actual contents through recording/completion leases. Its descriptor-index suffix becomes native **semantic bindings**, not copied console indices.
- **Auxiliary views:** classify from aux+8 backing tag2 metadata, not aux token alone. Pending0852E140 removes **all** matching64-byte request nodes in the exact slot, unlocks,01BCBAB0, then32-byte aux free. Ordinary path zeroes and returns aux+18 descriptor to its exact alias/aggregate slab, clears+18, writes base vptr and CPU-frees. Existing `release_guard` can deliberately replay a stock token push; it is not a native-only retire API. Native operation consumes `(AuxPublication,BackingPublication,PendingRequest|PlacedImageView|PlacedBufferView)`; unlink/cancel or unpublish once, leave recorded leases alive.
- **Backing final drop:**00C879B1 decrements u16 backing+46; only old1 finalizes. Transient tag2 takes03E934C0->03E93650 CPU unlink, physical-slot retirement,002F2490. Ordinary storage may be nonowned, command-segment or bucket-owned; do not replay context+12180 bookkeeping.002F2630 unpublishes registration+12, retires aux+28, processes metadata tags5/6 free,2 conditional embedded free,0/1/3/4 nofree,7 diagnostic. Existing txd/texfamily/rawview/placement retirement pieces serve these identities, not an entire clone delete.

The **same A295B20 class** has a second producer00C7D030, reached by06375450,0637B150, composite+198=00C7C470 and others. It initializes+30=0 and does not set borrowedbit2, so those instances own their dictionary/list links and take the corresponding00C88D30 tail.00C7CAE0 also has callers other than07D13480. The operation must select its tail by an actual constructor/publication-mode receipt, not vptr equality or the word 'clone'.

Owned-dictionary00C90030 was traced, not ignored: owned parent refdrop, backing list, owned arrays, base vptr and003A2900 encoded-page-group disposal, then shell return. Apply borrowed-clone exclusion only with its producer receipt. Source-only discrimination of a vptr/address is not that receipt on address reuse.

## 6. Typed resources and reserve IDs: five distinct backings

These pools are **not S**, selected+158, or the deferred child object. That is a backing-identity exclusion, not permission to ignore their shared input/output lifetimes: the48-byte instance row is consumed by admitted draw code and its IDs refer to these resources; type18 reserve rows are copied by06371200 before return.

| Type / callback | Producer, units and CPU operation |
|---|---|
| 3 /002A5920 | C032188,256-byte slots; constructor0653C840/A1BD1A8+20=065426C0. Refresh dirty+24/non-null source+28 queues old `u32[ext+1C]>>4`, invalidates, pops, publishes new<<4, packs256bytes, clearsdirty.00925250 binds16-byte elements. Deleting065425C0/06542640 instead queues **raw ext+1C**, not shifted, then queues the distinct typed live ID `(ext+14<<8)|u8(ext+10)` toBF8FBB0. Do not normalize the raw resource ID;002A5920 uses it without a bounds check, and its nonzero reachability invariant remains a source question. |
| 6 /002A5880 | Two scratch banks BF8F578;014435C0 first invalidates ext+1C/+20, then reserves/copies u16 indices from+40/count+3C, then28-byte records from+30/count+2C. Strict `<capacity`; failed reservations still increment cursor.009252F0 binds both. Rotate b=(~b)&1; record base aligned relative to legacy base fromB+b*W; index base fromp=B+2*W+b*I thenp+((p-legacybase)&1); zero cursors. Initial0652BE80 has differentB+2*I expression. CPU arrays freed separately by01EF43F0. |
| 10 /002A5360 | BF71B98,300-byte slots;A1BCB88+20=065358F0. Dirty1F8-byte source rows: retire old/3, publish3*new, copy100bytes each from0/A0/140 into0/64/C8, clear+1F0dirty.00925280 binds100-byte elements. Reset/delete use normalized IDs too. |
| 18 /00A6B540 first half | C02EF88,1,280-byte slots;A1BCF08+20=0653C3A0. Dirty ext+228bit1 queuesold+BC, pops/publishesnew, unlocks, copies1,280bytes from+22C, clearsbit1.00925400 binds same. |
| 18 /00A6B540 second half | **Separate** C02F008,192-byte reserve pool. Four groups ext+1DC+10*g={ids:i32[3],count:i32}.06371200 selects type12hex from outer+20/+1C; calls014A8070(ext,outer+880) at063720CB to copy frame packets **before**0653C490 at063720DA queues IDs. Global/entity/selected-model policy and ext+228bit0 preserved; skipped policy can still clearbit0. Deleting023F9F60 drains same groups. Callback releases first pool lock, takesC02EFD0, snapshots pendingC02F004->C02F000, resets pending and returns that prefix in order. **No bank rotation or ID-cell scrub in this half.** |

Only type3/type10/first-type18 share3bank retire: under corresponding lock, count[old]=pending; pending0; bank=(old+1)%3; visit selected signed IDs in order, return slot via pool+10 base/pool+30 head/pool+20 freecount, scrub each ID=-1 even if backing absent. No per-slot object destructor/refdrop. Pool identity and actual field reads justify different byte sizes; equal stride would not.

`00351970` rebuilds instance48 overE639E18/BF8F640. Outer+28bit63 queues nondefault oldlow22 ID, pops/marks newlive, publishes new ID, refreshes dirty typed extensions by+20, queues old `(ext+14<<8)|u8(ext+10)`, copies +30 payload and packs selected IDs; clears dirtybit and publishes outer+C0. Factory09ED2CF0 and0117F2F0 attach the types above. `003E85D0@003E86F9` reads outer+C0 for draw constants;00924760 binds that backing. Deletion011BCBE0 also queues it.002A5430 snapshots both pending counts, zeros, flips two-bank selector; retires **typed IDs before instance48 IDs**, then callbacks. It clears live bit and CAS-returns storage with original tag arithmetic; no wait/destructor. Both postdrain and scheduled0626DBD0 require the same source/resource owner contract. PtFx02F39910's waits remain outside any assumed blanket world lock.

Native capture must own selected instance/typed bytes plus exact native range generations; copy all four reserve packets before allowing reserve reuse. Actual shader/pass-read liveness of each typed range is not proven merely by a common binding site. Unknown selected reads retain conservative leases; they cannot be silently omitted.

## 7. Parent and three child writer cases; resource cohort retirement

`05C71CA0` first writes S+3A3=3 even on early return. Classification of definition+238 bytes produces wantedmask F/7/3/1; pending=wanted&~S[3A2]. Bit0 calls05C6A210 before parent row reads. Per80-byte destination row atS+30, class selection resolves source272-byte row+2C/+28/+30 into+0/+18/+30, sometimes deliberately zeroing lanes.008D4370 classification order is+30,+18,+0. Preserve row+4A and S+3C/3D flags; the override at05C72063..2097 includes an ordered `vucomiss;ja`, not just hash boolean.

Pendingbit1 first copies/retains packed dependencies D+240 into S+2B8/+2BC/+2C0 unless the arrays are identical. Then exactly one writer arm: embedded triple `{S,entity,definition}` at(S+317)&~F, invoke/copy/drop at+358/360/368; queued24-byte triple via0071BC30; or inline05C707C0. Copy retains nothing, drop000012D0 is RET. Embedded may overwrite/drop without invoke; queued last CPU use is actual08ABE6B0 invoke/dependency/count retirement. Parent return/submit05C724ED and rejoin05C72506 are not acknowledgement. No thread-affine mutex may be handed across these arms; children need inherited transaction tickets with explicit invoke/drop/ack states.

### Bit0 CPU product and startup slot

05C6A210 writes S+374 entity/store generation; sets+3A5/+3A9 from definition flags;05C5B6D0(S,D,scratchA,scratchB) builds36-byte S+60 and168-byte S+78 source tables. It builds owned16-byte,272-byte and80-byte row arrays atS+08/18/28 headers; growth moves owned children and rebases inline storage before freeing old arrays. Borrowed asset/pass metadata resolves E792508 store handles; property merge preserves firsthash, typed overrides resolve constructor-proved type getters, config wrapper1D8 owns a borrowed B9AFEA0 row, and metadata interior pointers intoE5612F0 need publication lifetime.

Four prioritized08B04270 keys select actual streamed assets forS+150[]/count170; type3 remaps publish allocated u16 listsS+178[] only under the original count-change gate. Numeric05C6F540 writes S+2C8/2CC/2D0/2D4/2F0/2F4; colour arms update2C8+selector and39C. Entity+37bit7 andS+3D/+3A6..AA summaries remain CPU work.

**Correcting historical ps5-startup-slot-buffer.md:**05C6D4EF clears512 **stack** bytes,05C6E8E4 writes BE dwords,05C6E9CD/EA07/EA25 ordinal bytes in that row.05C6F068 unlocks claim mutex **before** S+370 slot store05C6F06D and512-byte copy05C6F08F toB10CAD0+(slot<<9). This is not a source memcpy from S+200. Startup-slot refresh05C74B0D/2A and release05C5B660/queuedtype7 require source-copy admission and native contents leases; the claim mutex alone does not cover the copy. Original descriptor lookup/metadata CPU products are retained, never invoke renderer packers with dummy pass objects.

### Bit1 child builds three effects and five materials

05C707C0 selects the first definition with+A0 count, fallback first; joins28-byte rows throughC37C148/C37C160.05C71940 selects up tofour38-byte template rows per category, copies companion16bytes and **mutates a shared hash-node byte+10 at05C71BD1**. S-only exclusion misses it.038631E0 category0/1/2 calls append **three returns including null** toS+120/count148; decoration reads fixed120/128/130, so do not compact holes or reset existing count. Each nonnull496-byte B10ED60 shell stores category,28-byte rows+168/count1D8 and packedcount1DC.

Material input lists in order use hashes37192355,AE947435,1C3B36D9,57385565. Matched numeric counts provide clamped signed weights, otherwise1; expand groups then lookup materials; at most29 entries per bucket preserving order. Five041C9100 calls store every return toS+220..240, including null. Nonempty recipe creates1F0-byte CPU shell,014C4B50 builds texture-index recipe and014C9990 structured root at+1E0; optional48-byte constant root+1D8; entity-derived+1E8 is borrowed. Texture indices require actual texfamily/default-view generation leases, never stock T32 arithmetic against null slots. Shell allocation failure has diagnostic/null continuation, not a clean rollback. Empty recipes legitimately return null.

Final child keysS+2E0/2E4 preserve miss semantics; IDs+2E8/+2EC resolve orFFFFFFFF. Type3 child arrays S+248/24C/250 and258/25C/260 append borrowed texture identities without clearing prior counts. **Both source key collections derive row+18** (05C714C4..150B corrects pseudo-C).0158AF50 hits requiremin(entry[C],entry[E]) nonzero and nonnull pointer. Native deferred consumers must retain real selected views, not these borrowed object pointers.

Parent continues dense definition links/flags, then05C63A80 **even if no dense row qualified**, then type3 wrapper/keys/pointer groups, then mask rotation/definition reverse refs and SMH notifications. Preserve last-complete-group wins and untouched fields on failed lookups. End region beginning at verified05C737BD (older05C737C0 request was mid-instruction) writes S+38 and3Dbit5 according to pendingbit0 and wantedmask1; pendingmask publication is not asynchronous child retirement.

### Exact cohort teardown, not an assumed type8 destructor

The shared00C87C80 entry is a tag dispatcher, not a tag8-only function. Tag4 at00C8843A is the undo of05C63A80: exchangeS+3AE, clearS+384, exchangeS+3AC; perform SMH/source-row work through011BBD90/01CAC1F0/00C933C0; free/resetS+E0 and nestedF8 arrays; iterateu16 S+118 fullhandles atS+110, drop bytes at00C885B4 and reset at00C885C5 on zero; free/clear110 header. This precedes finalS reclamation and needs admission at the outer dispatcher/drain. Tag2 calls00C88D30;tag6 calls00C95340;tag7 frees startup slot/remaps;tag8 is only finalS. A fingerprint at00C87C80 intercepts **all** tags; no tag8-only override is authorized.

Normal00C95C40 computes S[3A2]&~S[3A1]. Onbit1 enqueue tags3/4, call**00C95340 synchronously at00C95F80**, then tag5 and optionaltag1 forS+A8, clear activebit. Optionaltype6 also dispatches00C95340, but normal path does not enqueue6. Tag5 is separate row-cache teardown00C8B9E0. Finaltype8 frees S only after active-mask/countdown/ref conditions. Shutdown joins same lifecycle before final3lane drain.

After its material/array/key work,00C95340 queues each nonnull effect shell underB10ED40 inC37C560[C37C0BC], then S+148=0 **without clearing stale pointer cells**.0628CBF2->05C80460 rotates3lanes, frees nestedE+158/+162 andF8/+102 via020737C0, decrements livecount, advances actual pool generation and returnsB10ED60 slot. Shutdown drains all lanes before poolfree.014C2EE0 generates native-relevant16-byte count plus count*128 transient data,014C3220 packs rows,001470D0 binds E+1E0/+1E8; these are **arena slices**, not independent roots. Slice contents need completion leases.

**First**, for each five nonnull material slots,00C95340 takesB10EB90, releases **M+1D8 thenM+1E0** via00C95770, frees496-byte M, unlocks, zeroes slot. Structuredroot+8=002F0BE0; constantroot+8=0330C560->0330C590; both join002F2630 registration/view retire and owned backing disposal. After five materials,00C95340 also clears S+24C/+25C, performs key-hitB10E7B0 notifications then zeros qwordS+2E0, and only then queues the effects. Its **tail**00C955B1..5624 unregisters S from each owner inS+2B0[+2AC] underowner+50: find/remove the raw S, decrementowner+2C, invokeowner+10 **while holding that lock**, unlock. It does not clearS+2AC.00C95626..56A2 then releases packed dependenciesS+2C0[+2BC] with the same one-based/type-delta protocol and clears+2BC. These tail callbacks must inherit admission before owner lock; they are not safe omitted CPU bookkeeping. Native retire unpublishes this exact cohort, preserves original CPU frees/count/stale-cell writes, and retains both buffers and all sampled views through actual last native use. No child callback return, countzero or stock lane age proves that completion.

## 8. Proposed cooperative writer/retirement interface and lock order

These signatures specify required ownership, not new APIs already implemented:

```text
writer_enter(OperationIdentity, ActualSourceIdentity) -> inherited-or-exclusive WriterTxn
replace_source_field(txn, ProxyE4 | Child50, new_full_handle) -> OriginalReturnRegisters
publish_indexed_source_then_refchange(txn, S, index, new_handle) -> CPUReceipt
reset_last_source(txn, ActualR) -> CPUResetReceipt
invalidate_ranges(txn, ActualR, evidenced_lane_mask) -> RangeRetireRequests
publish_source_cpu_rows_and_slot(txn, S, entity, definition, catalogue_borrows) -> CPUProduct
publish_source_resource_cohort(txn, S, owned_material/effect_inputs) -> CohortPublication
child_attach(txn, ExactCallablePayloadIdentity, Embedded|Queued|Inline) -> WriterChild
child_invoke_or_drop(child) -> InvocationOrCancellation
child_ack_after_actual_cpu_retirement(child) -> CPUReceipt
retire_source_cohort(txn, ExactCohortPublication) -> UnpublishedResources
retire_source_record(txn, actual_tag8_record, ActualS) -> PoolReturnReceipt
retire_aux_generation(txn, ExactAuxPublication, ExactBackingPublication, request_kind)
delete_detached_clone(txn, ExactClonePublication, exclusive_detached_ownership)
retire_typed_slot_or_reserve(txn, pool_identity, original_raw_id, operation_kind)
```

Resource publication identities must originate in the existing native root/view/descriptor/upload services and carry their **actual generation, range, access and content readiness**. They are not native hashes of guest addresses, invented guest generations, copied Vec leases or another catalogue. CPU source capture uses the shared domain to acquire immutable bytes and coherent resource leases; deferred work dereferences no raw S/entity/child/material pointer after admission ends. Existing selected structured/image capture APIs may be reused at the separately pinned resource-service revision only after parent verifies API compatibility; this baseline has no automatic uplift.

The separately completed resource-pair source contract is **ecda5f54487479ff33ba51c188281cc2fa7e8438:docs/engine/native-world-resource-contract/README.md:122–131**, consumed as a pinned sibling receipt (canonical Git-byte hash in evidence). Do **not** remap/duplicate its owner work t_f5999ba5/dfef2785. Join these already solved writer scopes into this same domain: registry00CCDFC0 before00CCE9C9 through00CCB2C0/factory/assign; fullclear00CCFAC0/00CD1A60 and selective00CD16D0/00CD4D90 before unlink; buffer03828380/default+semantic,064D9FF0 wholeinsert/rehash,0699D430 teardown; image064D9620/semantic,04090E10 wholepublication and nested064D9830,064E8860 beforedefaultdrop; bootstrap06486730 bothheaders/defaults/semantics (scalarCC65B28=20.0f). Coherent owner APIs acquire_structured_read(image,aux,expected_root,initialized_bytes) and acquire_sampled_read(image,record,expected_backing) belong to the independently pinned primitive service, not automatically to this baseline. Both primary/secondary enabled buffer sinks and independent primary image sink must retain the exact leases; no secondary TLS mirror. All selected key0/nullhit/default/disabled states remain distinct.

Acquire order: **world admission -> original bank/object/resource locks**. Deleting+78 underE639F70 inherits admission from an outer drain; it must not block reacquiring world. Likewise tag/backing, typed list, B10ED40/B10EB90 andB10C980 cleanup must not invert into world. Release tag lock before backing drop; release first type18 lock before reserve lock. Native owner acquire is short and must not call back into world. No new GPU wait under CPU borrow. Preserve original CPU streaming waits only after proving their callbacks cannot need a blocked admission:011B89F0's drain is a concrete reentrancy frontier, not no-op.

An operation may stage/validate native resources before first irreversible publication; once CPU stores/refdrops or successful GPU recordings occur, failure is not global rollback. Abort restores touched uncommitted native bindings/state, unpublishes only its own incomplete publications, preserves prior recorded leases, and retains original count/free/notification order. It may not partially delete natively then resume stock descriptor code. Failed child enqueue, overwrite-before-invoke, invoked failure and actual counted retirement are different receipts. Writer transactions cannot wait on a child/batch whose kick requires that same caller to continue; the sibling seal/capture schedule must satisfy this.

## 9. Remaining gates and autonomous continuation

Mapped source facts, with the limits below: source+E4/+50/asset aliases and reset ingresses; source-range terminal identity and frame snapshot; composite/control drops; mapped child derived deleting and nondeleting routes; detached CPU retirement; typed pool/backing distinction and positive instance/reserve joins; bit0 CPU/slot publication; bit1 actual material/effect/owner/dependency teardown. These no longer stop at their old indirect frontiers. This is not a claim of exhaustive source-domain closure.

Still **not** a complete installable writer plan:

1. The entire05C63A80/0423A150 SMH/material numerical and attachment recipes need a complete compileable source-domain product/consumer contract. Raw full-FDE decoding and the exact handle/field split above do not license a mixed-body gateway. In particular retain source publication-first order and join the final notification to the mode7 refresh. Preserve all branch-local numerical and attachment writes, not only S fields.
2. Clone producers copy and later replace pass rows. There is no joined native receipt for every tagged texture reservation, prebuilt range and later-populated aux list under those same clone/row generations.00C819C0 clearingP+28/P+30 initially does not prove a later nonempty aux absent. Concrete semantic delete operations are identified; publication/replace/retire receipt integration remains required. Do not treat00C890B5 release_guard or AMPR PLT support as that owner.
3. Type3 deleting rawID vs refresh shiftedID reachability/range must be resolved, or an exact operation-specific native contract must preserve the unusual raw operation with a proved source domain. Typed shader/pass selection and four reserve-packet consumers require actual read/access joins; shared bind alone is not shader liveness.
4. Selector9/asset stream-drain waits can recurse. Their callback/admission ordering must cooperate with the one source domain; no blanket lock over011B89F0/PtFx waits. Parent/sibling ingress scheduling proof remains independently gated.

These are autonomous source/engineering prerequisites, not user architecture questions and not permission to boot. They are routed without reverse dependencies into this card:

- `t_fd631219`: SMH numerical/source-frame products, tag4 inverse, final mode7 consumer join and streaming-drain inherited admission.
- `t_1bd4bc59`: same-class borrowed/owned instance publication receipts through every pass-row/tag/range/aux replacement and retire.
- `t_74fda396`: typed resource raw-ID domains and selected range/reserve-packet read/access footprints.

Their baseline is the committed checkpointad41f54b; later corrections/coordination remain in this exclusive output directory. This card waits for their actual evidence, integrates it and only then considers completion. Parentt_37f7eab5 remains a dependent child, not a prerequisite (no cycle). A partial checkpoint may be committed while this card waits for explicit linked prerequisites; **do not complete/release t_37f7eab5 merely because this document exists**. Final source gate must reflect their returned evidence and parent scheduling join. No universal object inclusion/exclusion beyond the mapped admitted constructor paths is asserted.

## 10. Reproduction and verification scope

```bash
cd "$HERMES_KANBAN_WORKSPACE"
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-world-source-splits/reproduce.py
```

The extractor hashes the original ELF, parses GNU-EH search entries and checks FDE starts, decodes spans from their containing entry, checks26 relocation cells, hashes available raw exports and retains original full-function bytes/decoded instructions for the selected bodies (including absent pseudo-C exports). Span alignment corrections are explicit, not installer starts. `original_functions` is linear decode, not observed CFG execution. Large missing05C63A80/05C5B6D0/05C6F540/07D13480 functions were read from original instructions; no nonexistent pseudo-C file is implied read. Exact generated counts are in evidence.json, not manually inferred here. After the independent original-ELF review, the extractor also asserts every requested source function is an actual FDE start; initially guessed interior source requests were replaced by verified041DA770/00149DD0/05B9B410. The canonical extractor digest is a SHA-256 of canonical text bytes, not a Git object ID.

Canonical text hash scope is LF-normalized Git bytes for the extractor; raw ELF and pseudo-C hashes are separate. A checkout CRLF change must not invalidate canonical text identity. Use the existing named per-eboot resolver and original operation bytes; mismatch is not repaired by adding10000 or carrying1.0 addresses into1.002. Fingerprints do not authorize overlapping detours or installed-original trampolines. Apply names through the single canonical writer with save/reopen/export; this task queues names only.
