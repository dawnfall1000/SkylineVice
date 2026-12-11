# World SMH writer products, mode-7 payload, and synchronous drain admission

## Authority and gate

Read-only static continuation of `native-world-source-splits`, task `t_fd631219`, INTO `t_e2274ffd`. Required evidence revision **ad41f54bd6963b2787b418fe6395796be947c1e5**; executing-runtime reference **7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542**, evidence baseline **0eacbddec779c5933e3b7c9185d2f4f566b892d7**. The private worktree started at `47c2cad8f4d7f5a73a63eb4de8249c09a6532774` and merged the exact required evidence revision. This merge is not a request to merge its runtime ancestry into a different integration tree. Integrate only this directory's evidence commit if ancestry differs.

Original ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA-256 **8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a**. Hexadecimal addresses and offsets throughout. Counts identified as byte counts are decimal unless hex-prefixed. The original full FDEs—not a next-name approximation—are retained in `evidence.json` with raw bytes, decode, hashes, direct edges, and indirect sites. Contract intervals describe overlapping operations, not a disjoint CFG partition or installer windows. The extractor records boundary rounding explicitly; no mid-instruction request authorizes an installer.

**Gate remains closed.** This is a more concrete product/consumer and abort map, not a complete compileable translation of the large mixed writers or the mode-7 SIMD kernel. In particular:

* The primary packer's basis/quaternion candidate/interpolation block has not been reduced to a separately verified numerical-only implementation. An instruction listing is not that implementation.
* Mounted-source count/plane/index extents, the null comparison-stream exclusion, and metadata collection's finite scratch bound are not established by the packer itself.
* Synchronous stream drains can wait and execute unrelated queued IDs. Same-thread inherited admission does not prove wait-signaler progress, nor authorize those unrelated IDs under a caller-local transaction.
* Real sampled-view and range publication/content leases are not installed at these SMH source continuations. Existing APIs below are reuse candidates, not an installed owner.

There was no runtime observation, race observation, universal stock exclusion proof, build, test, title/GPU/window execution, runtime/installer edit or canonical IDA write. The new missing pseudo-C was read with the pooled read-only query; its local-variable-allocation warning was respected and disputed expressions checked against original instructions. Names are a queue for the single canonical writer, not already applied names.

## Identities: three different objects

`S` is the composite source referenced by outer `+150` (selected `+158` is an alias). `M/W` is its selected SMH/asset owner. The shared source handle resolves to **R = E63EF60+B8+B0*lo16(full_handle)** with full generation `u32 R+A0`, byte refs `+AA`, lane count `+A8`, and up to four range IDs `+90..9C`.

Do **not** equate the class-3 **218-byte instance I** allocated by `0423A150` with the **1D0-stride instance P** consumed by `0899F500`. `0423A150`'s class-2 rebind walks those P rows and updates `P+1C/+20`. The class-3 I uses `+180=D`, its selected asset slots `+168[]`, and different meanings at many identical offsets. A typed native recipe must distinguish them.

Dependency rows at `[E63EF68]` are 14-byte records: live tag dword, refs dword, begin/end dwords, pending/moved bytes. Begin/end and capacity are **16-byte units**, not descriptor IDs. Source-handle recycle, pending-fit hints and range-tag recycle are three distinct rings. CPU refzero or notification is never native GPU content completion.

## 1. 05C63A80 entry and CPU metadata product

The first source write is **05C63AB4 XCHG byte [S+3AE],1**; its old byte is unused. Resolve `04D3E50(u32[entity+9C])`, then `+30`. At `+18+6*u8[E67CFA0]`, select the first of six bytes not equal to 1E, then `[table+A0+8*selector] = M`. Null/miss returns with the latch still set and without the final notification.

For every `u32[M+64]` stride-38 row at `[M+68]`, clear row+28 bit0 first. If old bits2/3 are clear and row+8 is null or its pointee byte+18 is zero: clear row+30:q only under old bit4, then `01CAC1F0(M,row,1)`. Follow with `00C933C0(M)` even for an empty row list. Earlier mutations are not rolled back by later failure.

### Arrays and cold growth

Size from `u32[S+1C]`:

* E0: stride10, count/cap u16 E8/EA. Move only qword+0 and dword+8, zero those moved-from/fresh fields. Free remaining old nested children only under u16 row+A; free old backing afterward.
* F8: stride10 `{capacity:u32,count:u32,pointer:q}`, capacity/count F0/F4. Shrink clears count, frees child, then clears capacity/pointer. Growth zeros new rows and transfers owned children. Preserve the cold `capacity==0 && count!=0` arm at 05C63D53..DCE, including temporary allocation/copy/free before original-pointer movement; null allocation diagnoses INT41 at DFA.
* 110: u32 full handles, u16 count/cap 118/11A. Growth copies logical prefix and initializes the rest FFFFFFFF. Do not invent shrink-time handle drops.

### Classification precedence and list collection

For each S stride110 row, search definition D's +98/+A0 chunked links, in order: entry `[D+A0+8*(j/3)] + 28*(j%3)`. First match of `u32([entry]+50)` to source row+10 wins. Null links on that first match do not retry another match.

Classification follows entry+18, dereference, u16+1C into the catalogue at `[[E5553F0]+58]`. FFFF/null skips classification, **not** independent collection. A catalogue entry is 10 bytes `(pointer:q,count:u16@8)`. Property rows are stride18, unsigned lower-bound by dword hash; first exact row supplies dword count+C and pointer+10.

Primary class: only if property E3DA9C8B contains 864B03AE or 44D2709F. Then choose the first present value AC574D8C, EBC6436D, 6B4D24E6, 8CD98028 in property179C8D5C; only if none is present, try those four in E3DA9C8B. Translate through E67CFE0 (count+4, packed hash/i32 pairs+8); first exact, miss -1. **Presence ends precedence before translation**; a map miss does not fall through. Fold signed max with seed -1. Initializer08981D1C/31 gives 0/1/2/3.

Independent secondary class: first present 93AD0C36,610557F4,literal0 in E3DA9C8B, translate via E52AC80, signed-max seed-1. Initializer08981D23/39 has count2, mapping first two to1/2; literal0 can be a selector hit but initialized map miss. Independently OR presence A1C55FCC. Secondary negative-to-zero normalization occurs on a later type/flag arm; do not normalize it unconditionally at the classifier.

Collection05C64BD8 independently repeats definition lookup. `B=[[D+90]+8*u8(entry+10)]`; null skips. `0042DEB0` receives a **u32 key in ESI**, table `[E55FB00]+30*u8(B+184)`. Require table+28 byte1. For each returned stride58 record append first exact property2C9C1F84 (pointer+30,count u16+38). If dword+4==0 stop after this append. Otherwise visit **all** strideB8 children at pointer+10/count+C matching source row+18; append first matching property from child+A8/count u16+B0. Requery the same table with root dword+4 as next key. Preserve root-before-children, every matching child, source-row and chain order. **No filtering, dedupe, cycle check or bounds check** at the memcpy sites05C64D0E/05C64DD4. Scratch is 80 bytes; the external finite bound is not established. An out-of-range source row can leave the child comparison pointer null; this is not a fallback recipe.

Publish M+1E4 signed primary. Only unsigned primary<=3 and nonnull M+D8 permits byte `[E676120+primary] → [M+D8]+295`; otherwise leave295 unchanged. The four table bytes are initialized at08984EE1/EF1/EF7/F2F, not necessarily ordinal values. Consumers include05C67873→M+124,0480E18A reverse map, and08B84FBD..8503F mask reads after08B88024's owner selection.

M+70/+74/+78 are u32 capacity/count and pointer to u32s. Clear count. Preallocate exactly4N if required; preserve reread-count copy/free arms. Append every scratch element with **incremented count store before element store**05C64F98/9C. Equality growth is `count+(count>=3 ? count>>1 : 1)`. Zero collection retains pointer/capacity. With nonpositive S rowcount leave classifiers -1, clear count, retain pointer/capacity/295, free/clear old M+F8. An external exact M+70 reader is not established; separate later temporary-list dedupe is not this producer.

### Average numeric island

05C65184..65344 accumulates keyed E63ED90/98 matches. Use float32 instruction order, FMA, original reciprocal/rsqrt estimates and x86 MIN/MAX second-source behavior. Angles: multiply by float-bits3BB60B60; CVTT_i32 after signed-half rounding; reduced `r=fma(n,-7.549790126404332e-8,fma(n,-1.570796251296997,t*0.008726646192371845))`. Cos/sin polynomial coefficients are original constants at09C7B52C/B0B4/A098 and09C7AE70/CE18/E008, sign/quadrant by n. Preserve the two quaternion multiply chains05C6528E..52ED. First finite quaternion anchors hemisphere; ordered negative dot negates. Traverse sums in original order.

05C6598B..65A06 refines RCP(count) and RSQRT(quaternion norm), averages vector, divides scalar, then03CF9240 writes **36 initialized bytes** into a 30-byte allocation M+F8. Old M+F8 is freed even if no matches. Full numerical-only implementation of the multiply/normalization island is not provided here; complete original bytes are retained. External M+F8 reader remains an explicit consumer frontier.

## 2. Three distinct 0423A150 call arms

Offsets below in stack scratch are relative to05C63A80's saved RBX; these are not title ABI object fields.

1. **05C657D9**: `(M,row40.q0,&row40.q18,&stack1F0,1,0,&out188,0,3FFFFF,0)`. Gate row.q8==0 plus no matching nonzero q18 in temporary keys. Initialize out188:q0; only result+4 dword0 and+8 word00FF here. Success sets last appended M row bit3 then08B60FF0. Nonnull q8 instead classifies hash, inserts via02BA56F0, conditionally writes q8 into the returned grouped slot; it is not an attach call.
2. **05C6606F**: `(M,assets[selector],&key188,&result190,0,0,&out170,0,full[selector],0)`. D+2D8 keys/count2D4 join S row+90/+10; +2E8 records contain key,start/count and explicit selector. +2F8 entries admit upper nibble20, low-nibble slot; full ID from+298. Any live-slot mask admits the record, then explicit selector indexes it: **not first live slot**. Zero asset scratch, sentinel3FFFFF full IDs; result q00000000FFFFFFFF, byte8 FF, byte9 lowtwo cleared before loop. On success append **input key**, not returned handle.
3. **05C681C8**, late work from0191DC90: `(M,asset,&key1A0,&result210,0,0,&out168,work.q8,3FFFFF,0)`, ignores AL. N=u32[work.q10], skipN<8; traversal starts work.q10+4+8*(N&7), lengthN&~7 bytes. Resolve nonzero keys through E63EF30/38/E63EF20 and E63EF00 occupancy; reject sentinels/null assets and `(asset[1A]&FE)==2`. Initialize result as arm2. This is separate late attachment, not retry.

## 3. 0423A150 exact CPU/source/SMH split

SysV registers `(W,D,&K,O,skip_match:u8,rowtag:u32)`; stack entry+8 `&control`,+10 attachment A,+18 source-index u32,+20 rowflag u8. No incoming FP value contributes. O+0=-1, O+9 lowtwo clear; nullD/zeroK returns false; O+4/+8 are not generally initialized. Return guarantees AL1 on success, not canonical EAX1; sole RET0423BE27 copies R14D. Stack-cookie failure is terminal.

Sentinel source index low22==3FFFFF triggers key bucket lookup E63EF30/38 and 16-byte E63EF20 chains, first exact qword; FFFFFFFF keeps sentinel. Unlike the six-bounded scan in 05C63A80, the scan at 0423A248..262 is **unbounded**: its signed byte index starts at -1 and advances through the selector bytes until one differs from 1E. The selected catalogue entry is dereferenced at 0423A27A without a null check. Class1 may call 00CDEA30 when selected object's +71==1, then **reread class**. Known constructors resolve two +68 virtual targets 0849F8D0/018FE940; a generic selected class remains dynamic, not falsely closed.

Class2 numerical update before any later attach failure: signed `s=i8[D+1B]`, `scale=fma(abs(s),1/128,1)`, reciprocal only if s<0. `r=D2B4.f32 / table09EA5F6C[W+D4]`. Store `MAXSS(oldW1B0,(ordered(r<.5)? .5 : MINSS(2,r))*scale)` and signed max byte W+1C6. Preserve unordered/equal second-source behavior, not a generic clamp.

### Existing-row path

Unless skipped, walk W+64/+68 stride38, reloading original count. First key match whose state+29!=5 kept. State5 and subsequent matches: clear row+30 qword only under bit4 then01CAC1F0(W,row,1). Kept pointer-form row: changed nonzero A is set-inserted before row+30=A; zero/equal still stores. 08B60FF0 updates state/counters, can refresh other typed-owner tables; not a no-op. Copy prior activebit to O9bit0, set active, O9bit1. Class3 copies row+20 to O0 and conditionally rebinds source ref/lane. No class3 allocation on this match path.

08B60FF0 state4→2; state0→1 with class mask/count; state3 selects actual type22 owner via08B60DB0, joins class1 stride140 by definition+80 and calls0898F010, or class5 stride70 by definition+50 and clears+68 word. A hit makes state2. 0898F010 updates half+132 and clears+134bit6; with bit6 clear, preserve ordered-positive current else copy definition+234; with bit6 set and ordered-positive current use half_RZ((1-current/half(Dprime+236))*half(Dprime+234)), else copy+234.

### Class2 source acquisition and lane layout

Expected owner is `[[[W+8]]+20]→+60`, zero if intermediate pointer absent. Retain O4 only with lo16<=4FF, nonzero full generation match and matching owner. Otherwise pop E676018 full-handle ring; increment upper generation10000, wrap FFFFxxxx to0001xxxx; accept only R+A0==0 and +A8==0. Rejected popped handles are discarded, not returned to the ring, before retrying. **0423A985 publishes O4 before R generation/initialization.** Init R+A0,owner58,AB0,A4dword0,byte exchangesA9/AA/A8=0/1/0;00..0F FF,10..47zero,48 float1,60..8Fzero,90..9F FF. Leave50 untouched.

Ring miss clears O4, sets O8FF, deactivates the kept row if any and calls **01CAC1F0(W,row,0)** at 0423A973, then returns0. Capacity test is equality R+A8==4, not>=4: undo acquired ref, lastreset/recycle, same failure tail but O4 is not generally cleared.

With n=u16[D+30],m=u16[D+590]: byte XADD A8 returns i; publish O8, R60[i]=K, R30[i]=n|(m<<16). Define `U=((n+7)&FFF8)+((m+7)&FFF8)`; each FFF8 mask deliberately discards all bits above 15, so n or m in FFF9..FFFF rounds to **zero**, not 10000. Subsequent U/range arithmetic is dword arithmetic. R20[i]=U, R80[i]=U+((((U+15)>>4)+1)&~1). Both R20/R80 are **units** for the selected mode7 contract, not memcpy byte sizes. If AB==1, allocate via025DC340 and publishID90[i]. Clear A4 **dword** on both outcomes. Allocation failure with AB still nonzero clearsAB, then decrements all active IDs and invalidates each. Original loop has **no sentinel/live guard even for just-stored FFFFFFFF**. It is not safe to reproduce that as an unchecked native decrement or call it clean rollback. If stock continues, A9 lane OR and ordinary attachment/success still follow. A source-correct native failure outcome must be explicit.

Three distinct olddrop branches A6E5/AA9B/BCB8 are not a common suffix after append. Replaced-row branches use literal `(handle&FF00)<=4FF`, full generation/owner,1<=count<=4,refs nonzero,lane<count,exactK identity; acquisition unwind uses lo16 gate. LOCK DEC byte then **separate reload**, reset011BD2B0 then optional full-handle recycle.

Kept class2 changed handle: dropoldBCB8, walk catalogue selectors+1A/+1C/+1D under E67C968, nested+18/+8/+6F8 linked list, type22 item+40 owner count/base9C/A0 stride1D0. Match D,oldhandle,lane; write P1C/P20 **before** row30/34, clear rowbit4. Pointer-form/equal source has distinct success without replacement.

### Class3 I creation and row append

I size218 from0394761E→03C80130. Pop E676388 tagged pool; sentinel1FFFE. Only phase E67D849==3 enables alternate E676558 slab/bitmap. Zero `[0,158)`, stampE4..F7 FF; zero158..17F and188..1F7;180:q=D;20A:wFFFF;20C/20D retain uppernibble;20E:d0;213:w=(old&FF80)|3F. Allocate `2+2*u16[D+9C]`,alignment10 at160. Allocation null reports underE0EDBF0 thenINT41 andUD2, not rollback.

Remap keysD+A0: scan signed-countB+14 blocksB+18; prefixsum block+6C u16; first match produces prefix+local low16, miss0. FFFFFFFF requires nonhash singleton explicit key; zero accepts first nonempty dense or hash probe from0; ordinary hash linear probing vs dense index/singleton check retain their own paths.

Numeric initialization atAEC5..B6D4: I1D0=[B1B8]. `lo=D30.float4-broadcast(half(D+EA))`, `width=(broadcast(half(D+EA))+D40.float4)-lo`. I60 six halfwords interleave lo.x,width.x,lo.y,width.y,lo.z,width.z with **F16C imm3 toward zero**. I5E/I90 half(1/MAXSS(half(D E8/EA),floatbits38D1B717)); copy EC/EE→11C/11E,F4/F6→A4/A6 andF6→150/152,F8..10F→C8..DF. Quantization uses ordered x<0?.5:FMA(MINSS(1,x),255,.5), CVTT_i32 then lowbyte. Preserve byte conversion constants3B808081,3989119B,3B808080 and the original high-half preservation. I118=half1,I11A=half65504; AC..C0 six00003C00. Map D24 flags into I50 precisely (bits2→0,11..14→3..6,15→8,10→9), selected TLS serial-255 into1F8/1FC, `(0,1)` into200;148/212FF;188..1B7zero;213 selected flags clear. I1B8 payload from first DCC key hit E63EB60 else **address E67673C**. No compilechecked complete transcription is claimed.

Separate SMH ring: pointerE6765F8 first, stateE6765C8 thenO0. State `80000000|lo16(raw)|((raw+10000)&FF0000)`. RetainvalidO4 beforeappend. SMH-ring exhaustion INT41 then rawFFFFFFFF normal publication if resumed; instance-pool exhaustion INT41 thenfalse if resumed. Preserve diagnostics distinctly.

Append W row: A kept only rawclasses1/4/5. Capacity equality grows through011B8850 (moves controls/stream cells; can drain), then W64++ **before row fill**. Zero8..17,18q,30q;stream24d0FFFFFFF. WriteD,rowtag,K,O0;flags28=(prior&F0)|(rowflag<<2)|3;state29=(A==0). Capturedclass2/3 storesO4/O8 at30/34 and clears18bits; otherwise pointerA andbit4. Source stream attach011B5490 precedes control reread/retain/drop01253970/publish. Hash normalization and buckets: A021D6A2→1,CB1B5FDE→4,default7D8F3DB3/ACB35E2B/E8A2A53C→3;unknown default;class2/3 forceCB. Counter buckets preserve class/normalized-hash mapping. PointerA may unwrap via byte8=1/2 anddword14=1; grouped set insertion02BA56F0 writes key only when insertion receipt byte10==1, not duplicate.

Only indirect instructions inside0423A150 are allocator+0 atAC85 and+30 atC023. Main fallback constructor vptrA3D90C8 resolves0078B340/044960C0; an already bound guest TLS allocator class remains actual dynamic input. No renderer-context mirror is needed for a native numeric product; title allocator disposition must still be preserved.

## 4. Per-kind SMH products and real resource boundary

05C66295..67651 is not an opaque renderer primitive. Properties A/B/C/D are86A7E2F6/3938F375/2F9AFE84/FB1D65C5. Source row+10 key and+1C candidate (only83A664E7,A228CC57,44D2709F,7C50AD43 accepted). Group2 when owner8Ccount0, else u8[[owner90]+184];group1 forcescandidate3A0EB4FD and bankoffset11B18 vs11B00. Definitiontype3/4 resolves00585520/003DBED0 and first matching chunked item; required owner container is not optional-null fallback.

A/B search every dword of container78 arrays2BC/2C0 and2AC/2B0 for item+54; first match takes following dword only if present. Stillzero A/B use08B06B80 independently;C/D use it directly in matched-item arm;AD17D668 via02C30930 supplies separate attachment key. Parent-chain first exact property with nonzero count can return valuezero; it still wins that helper lookup. Stillzero A–D then use source row58 catalogue property. **After fallback**, validateB viaE63EA10/18 andA viaE63EA60/68, clear missing nonzero keys without retry. C resolves first source row1C match to lowbyte index/FF;D resolves modebankC37AAF0 to byte/default5, including keyzero. Their actual consumers are05C67D0F..55 unaligned row+A bit updates.

Four texture lanes startzero. Iterate group rows in original order, tag0..3, **last successful row wins**; misses leave lane. Direct path uses source index atdefinitionOwner298 intoE7923E8/E7923F0 then first texture atentry30. Packed dictionary path uses key2B8,root00C37330,one-based18bit tree nodesE556F80,30stride,child packed indices and inclusive key scan;one-based10strideE556F78 entry withbit7live rejection;bankE5607F0 andE76F230 metadata requires `min(byteC,byteE)!=0` plus nonnull texture. At05C6731A stock subtracts descriptor baseE7911F8 andshifts5: **cut before that console encoding**. Resolve selected engine texture/view through actual native owner. Lane1 substitution requires override lowdwordnonzero andT24bit0;lane2 separatelynonzero;no0/3 substitution. P1D8/P1E0 store two lane pairs;P1F0/P1F4 storeB/Akeys.

`startup_default_cells::{resolve_default,resolve_heap_index}` and `startup_txd_views::acquire_startup_sampled_2d` can serve already-published resources. They are **not wired here**, and no complete shader-leaf liveness proof permits omitting any lane. Do not copy console indices into a native upload; capture selected sampled view plus actual generation/content/access lease.

Payloads: P1B8 fromTCC orcandidate viaE63EB60 (default **address E67673C**),float+54 feedsP117; Amap payloaddefaultaddressE63EA78 supplies8D,97,88,50. P1C8/208 select numericasset armT25bit1 vsECFCA49200000000|payloadkey/default metadata; frame consumers08B8C65C/CB93/CDE4 join hairbanks150/128/320.

P1C0 cleared every invocation;AD17D668 groupedmapE676320/328,nestedrawbytegroup map,thenE676350/358 yields **final slot address+8**, not contents. S394 marksnonnull;08B8BE37/C9A4 also requiresE67637C==1;frameconsumer08B8C079 andcopy08B8C61A use selected payload. Actual ownership must follow map publication, not pointerVec.

TC8 selects E63ED28/30 payload(defaultaddressE63ED40): copybyte212,149..14B;exactly sixP188[] slots fromkeylistmin(count,6),each E63EC08/10 hitnode+8 ordefaultaddressE63EC20. Those are CPU parameter pointers, not image descriptors. Immediate05C67651 plus08B8AF6C/B015/B240/C75E consume them. Numerical tail uses halfRZ sixC fields,P152 FMA and quantizedC6/C7 while preserving C4low16. Direct CALL0 at05C677CB guarded byzeroRELROA3E9C98 is a diagnostic hole, not unresolved callback.

SMH retain/append05C67881 onward validates generation via E6765C8, CAS packedcount, appends dword handleE0[i] and qword keyF8[i],OR384,set3AC,conditional394. These refs differ fromR's byteAA refs. Bounds reduce half-origin/extents to radius,halfRZ,zero unless ordered squarednorm>=FLT_MIN. **05C67CFD stores sourcehandle110[i] before67DE3newretain before67E30olddrop/reset/recycle**. Equal old/new skips both refcount changes at 05C67D01. An invalid new handle is still stored but not retained. Preserve this in-place variant. Later write row+A bits24..29 from(u8(Cindex+1)&3F),bits16..18 onlyD<=5.

M tail updates1EC/1F0 dirty/presencebits andfallingbit21 callback08B869D0. E676724 increment iff3AC. Final change notification05C6821B reserves8 via XADD16; overbudget retains charge without publication. Success writes **0004FFFB at slot+4**, old link at slot+0, then CAS-publishes M+D0.

### Notification is a CPU map reset, not a refresh request

011BAB50 exchanges M+D0 to -1 at 011BAB90. It follows slot+0 as the link at011BADBB and sets R10=slot+4 at011BADD7. **Raw type4→011BAF85 copies the four-byte packet header, not the link**; checksumFFFB,type04,byte3zero, no trailing payload. Accepted packets are staged backwards while visiting newest-first links, then applied oldest-first at011BAC17→0119FF40. Teardown011BB87C passes `(M,1,null)` and discards/reclaims without applying type4, then clearsM+1D0.

0119FF40 rawtype4 selects011A0BBC. Inputs come from M: select child through E67C968+1D, follow+18/+8/+6F8 linked nodes, type22 object+40. Clear its grouped keyed-float-map controls to80, zero livecount and attempt seed E4DF46D5=1.0. At011A4569 read property833288FB3FD1F6F8 from the E67D198-selected child; set selected6D47D456 orCC8E5BFC to1.0 and remove the other (or both if selection absent). At011A46EB walk M+64/+68 stride38, resolve type2 rows by row+14/fallback7D8F3DB3 and restore M+74/+78 keys plus conditional339CD373 to1.0 on matching type22 objects. No type4 refresh, packer, submission or wait edge exists in this handler.

Actual scheduling: vptrA2B54F8+20 relocationA2B5518→03287620. Callback004C2EB0 invokes selector8; signed subselectors3/4 reach apply drains03288A47/0328AA3C before their 08B9CE30 continuations. Callback004C56A0 invokes selector10/subselector4→032887FC→08B48560. Its optional0328BEB8 packet is **raw25,0019FFE6**, applied before refresh, not ringtype4. The scheduler branch admitting both sweeps builds a drain prelude (0895E0B0,callback004C2EB0) before child0895FF50 invoking004C56A0 at0896001C. 084817B8/17FB calls parent and releases child only after successful return and zero dependency count. This dependency establishes conditional drain-before-refresh **when both sweeps admit the same receiver**. It does not prove which batch captures a racing publication; parent ingress/seal owns that remaining proof.

Other refresh entries01FA5DD7,058EEFCF are globalmode2 pending-bit paths; tails05A0E109 and08B48427 depend on selected child flags. None is a type4 dispatch. Finite tables09D58EDC and09D58BB4 have31 entries each; raw4→011BAF85/011A0BBC; size table09EA5EF0[4]=4. Selector table09D58F58 has18 entries, subtable09D58FA0 five. The extractor retains their exact raw entries and original containing FDEs. **Notification is CPU map mutation; range/content readiness still comes from the actual packer/native publication.**

## 5. Actual 0899F500 mode-7 payload contract

Only direct call found:08B48B70. **ABI is RDI=P(1D0 instance),RSI=&request**, not destination/length scalar arguments. Request `{dest:q@0,capacity_units:u32@8,byte_stream_offset_units:u32@C,success:u8@10,fullhandle:u32@14,lane:u32@18}`. Caller supplies **value R20[i]**, not address. WritesRbegin beforetestmapped;u32(begin<<4) pointer addition;nullbase skips packer. Packer does not checkcapacity8. Caller successbit/A4 can still publish on nullmap and is insufficient contentproof.

D=[P],A=[P1B0],n=u16D30,m=u16D590,K=u32D284,L=u32D744.

* primaryrows8*floor(K/72),16bytes each fromunit0;
* secondaryrows8*floor(L/56),ifA,fromunitprimaryrows;
* primary bytestream exactlyn atbyte16*requestC;
* secondary ADC bytes fromAE0 atbyte16*requestC+((n+7)&FFF8).

Both memcpys089A0303..0359 run **before** packedloops. No paddingclear/rollback. Rowcounts/streamlimits fitting allocation are upstream invariants, not checks here.

PrebuiltP1C0bit1&&P74!=0&&P78 selectsfloat4 rowsP78;secondaryafter16*n;identitytransforms andclearedrecompute/delta state. Otherwise C=P80,T=[[C2F8]+8],J=[[C108]+8*u16(T+8*u16P8A+2)],base=C150+(u32J30<<4). V fromC230/T/u16P152;comparisonV28 onlyvalidclassvptrslot+10==02FA4B60 orvptr[-14]dword9,elsezero. ForJ1C entries,comparisonstride40 andbasestride10:subtractfloat4,square,zeroW,VHADDtwice,ordered JA against(D2B4*4)². **Nonnull-count plus nullcomparison stilldereferences.** Mountedproducer exclusion unproved.

Original bytestream and P+E8 delta are retained if P+8 differs from the **address D+2C8** (LEA, not the value stored there), or D+24 bit4 is set. Else recompute: byte selectorsC8..CD intoP C0stride28 rows,FFnull,qworddata8. Fouru16indexstreamsD410/420/430/440;edge `(baseB-(baseA+deltaA))+deltaB`,crossfusedsubtracts,normMULthenFMAs,RSQRTestimateplusrefinement;exactzero retains priornormalplanes. Positionplanes gatherbase,no delta. RemapD57C stride20 rowsweights0/4/8,indices10/14/18;position/normalweighted MUL thenFMAthenFMA;normalHADDtwice,unrefinedRSQRT onlyorderednorm>floatbits3727C5AC elsefirstnormal. BytesCVTTSS2SI_i64 thenunsignedlow32clamp255. This replaces scratchinputs andclearsindependentdelta.

PrimaryplanesD288 stridefloor(K/9),indicesD170/180/190/1A0. Remappednormalbypasses cross;otherwisecross/zero fallback/priorplane write. **Basis-to-quaternion candidate,signalignment,halfinterpolation,renormalization089A0FB0..14AE remains untranscribed.** Preserve CMP/blendpairs andFMAorder,not an arbitrary quaternionlibrary. OptionalP154!=-1 matrixP160/170/180 andtranslation190/194/198,exceptprebuilt bypass.

Secondary h=floor(L/7),D748 planes **restY,restX,restZ,dirX,dirY,dirZ,seventh**;indicesD6D0/6E0;anchor min(i,m-1). A0A root lookup,A40delta,A80transform sentinel,A90/A0/B0matrix,AC0/C4/C8translation. Edge-delta testuses**primary**delta state089A1FB2,anchor-delta usessecondarypointer089A23C4. Do not merge. Direction/edgecross anddotFMA;normorderX²,FMA Y²,FMA Z²;RSQRTrefinement `p=(r*r)*s; r'=fma(fma(p,-.5,.5),r,r)`;ordered s>FLT_MIN gate. Exactzero quaternion norm selectsf32bits358637BD **allfourlanes**. WritebackselectorsA20..22 intoA18stride20 rows.

All eight lanes of final position axes require ordered abs(p)<Inf. The distance-bound JA at 0899F6B0 reaches failure 089A1D25 **before either memcpy or packed-row write**. Later nonfinite checks 089A17C6/17DB/17F0/2536/254A/255E reach that same exit **after** earlier memcpys, groups and side-plane writes, which remain. Do not combine the two abort footprints. With K<48 and A==null, 089A04BA/04C9 permits success after the primary byte copy and no packed rows. Rest-point correction and dual part follow exact MUL/FMA/sign spans17F6..1952/2564..2679. **F16C imm3** emits interleaved LE halfwords `qx,dx,qy,dy,qz,dz,qw,dw` in a 16-byte row, four 32-byte stores per eight rows. Success byte request10 is set only at the successful tail. A standalone output slice does not prove CPU source lifetime or native content readiness.

Consumer026044D0 validatesfullhandle,ABbit0,A6/A9currentlane;revalidatesR50snapshot. Declarecurrentand01353AE0selectedviewaccess;bindsampledviewsE67604A/C,thensnapshotconstantE676048orfallback. Nullsnapshotfallback is**afterviewbinds**. 01353AE0 onlychoosesrotatingview,notreads packedrows. Preservecurrent/previous policyandfullhandle A6maskfallback. R A4/A6 stores areCPUvalidity,notnativecompletion.

0625AA20 visits **500hex rows one at a time**: clear that row's R+50 at 0625AA82; test nonzero generation R+A0 and AB bit0; reserve 80 frame bytes, publish R+50 at 0625ABEF **before loading/copying** R00..4F; then advance. There is no global clear-all barrier before reservation/copy. Stores30,20,00 overlap in that order. Budget overflow at 0625AB05/08 takes INT41 at 0625AB39 and retries with the same saved locals: no progressing fallback is established. Need coherent CPU capture and frame-storage admission; pointer publication is not a lease. Clear/remap E63EFD0 and range metadata moves are additional ingresses already mapped in parent, not a repeated census.

## 6. Stream drain: inheritance is necessary, blanket locking is invalid

Original source proves **enqueue-and-return OR synchronous reentrant work with waits**, not a universal synchronous refdrop.

Ingress calls:selector9 003A9BF4/9C13/9C32/9C51 withstream1A0,1A4,1A4,1A0;asset011BB810/011BBA8B row24;composite011AC49C array148. Allpass[E5565A8]andoldlow28ID afterbit28/sentinel gates. Additionalbase011BCEA7 remainsunderfullrelease. Constructors019038F4→A2B54F8 resolve+0/+8 to011BB690/011BB5F0;selector9A38B3A0/+8 resolve003A99A0/003A9970.

Eligible **u32 owner+10 nonzero** (not a pointer test), guest TLS[-438]==1 and available queue: 011B8FF0..8FFA write ID and negative marker+0C; 011B9014 publishes owner16938 and returns without refdrop. Otherwise 011B8A77..80 tests inherited TLS[-434] mode (mask1 or10). Inherited mode reaches lock DEC word row+C at 011B8AF9; a lookup miss sets row pointer zero at 011B8AF7 and still dereferences [0+C]. Fresh mode acquires E5565B0 and can spin or WaitSema with null timeout at 011B95AB/96FF/998B/9ADF (PLT08F675F0, GOT A3EA8B0). CreateSema08F675D0 inside guard initialization is not one of those waits.

FreshnonzeroTLS pump011B9EC6/9EDD drains**sharedqueue**. Advancehead011BA465 **before** signedmarkerdispatch011BA470:nonnegative011BA47D→011AB4F0;negative011BA48A→011B89F0recursive. LoopbeforeoriginalIDdecrement. 011AB4F0 canreenterpumpvia011AB5DC→011B7C70(mode4),whose011B858B/859Fcalls dispatchthesamefamilies. Queueidnotcalleridmustreceiveitsownactualsourceidentity/admission.

Onnewrow011AB688,011AB721 callsstore.vptr+60 selectedthroughE7C4278byrow16type. Constructor/registermatchedDwd,Drawable,Txd,FragmentcellsA2B8CD8/A2B8BA8/A2B9A68/A2B8F28 resolveRET000012D0. Registryisnotclosed:038D8B4Bregisterspassedobject,06F14580 tableobjects. Do notdeclareunknownslotsRET. DirectCALL0 diagnostic sitesguardedfilezeroRELROA3E9C40 are**not**semanticcallbacks(neitherRELAtablesuppliesguard).

E639F70isheldby011BC691/06274271before+78calls011BC6C8/062742A8. CompositecellA34D268→011ABCB0→011ABD60→011AC310 reaches011AC49C **beforebankunlock**;basetail011BCBE0alsohasdrain andchilddeletingdispatch. Thusouterdrainmustestablishinheritedadmissionbeforebanklock;blockingreacquirebeneathbankisinversion. Separateowner50 callback00C95612 runsbeforeunlock00C95618;noedgefromthatcallbacktodrainisclaimedwithoutproof.

**Scheduling conclusion:** a nonreentrant globalexclusiveworldlock heldacross011B89F0 isinvalid. Reentrancyinheritanceonlyfixessame-thread reacquire;itdoesnotproveWaitSemasignalerprogressorunrelatedqueueidentityinclusion. Preserve synchronousreturn semantics;donotdeferarbitraryrefdrops,waitonGPUfences,orunlockrawobjectswithoutownership. The exactCPUwait-signaler/queue-seal proof is an independent scheduling prerequisite. This report doesnotinventit.

## 7. Tag4 undo, abort, and native operation requirements

00C87C80isalltagsdispatcher. Tag4 at00C8843A exchangesS3AE,clears384,exchanges3AC;SMH/sourcework011BBD90/01CAC1F0/00C933C0;free/resetE0/F8;iterateu16S118fullhandles110,dropbyteAA/resetzero;free/clear110. Finaltag8isnotthisundo. Enteradmissionbeforeouterdispatch,notonlytag8orlastreset.

Replacementrequirements:

1. PureCPUproducts above preservewidths,FPorder,coldpaths,countsandnotificationorder. No calltowholemixedoriginalbody,nofakeCPUstamp,descriptorpaddingorTLSrenderercontextmirror.
2. Capture actual sampled identitiesbeforeT32encoding;acquirerealview/generation/content/accessleasesfromnativeowners. Preserveconditionalfallback/defaultbindingandallfourlanesuntilshaderlivenessproved.
3. Mode7rangeacquisitioncoherentlyjoinsfullsourcegeneration,lane,actualrotatingroot,interval,initializedpayloadandnativeuploadpublication. Do not infergenerationfromguestaddress,ringsequenceorCPUcount.
4. Admissionbeforefirstpublication/retain/drop;in-place110store-before-retain variantretained. Async/queuedCPUchildretirementhasactualinvoke/drop/ack,notnopdroporqueueappendasack.
5. Partialnumericfailuredoesnotrollbackalreadycopiedbytes,sideplanewrites,committedCPUstoresorpriorrecordings. Unpublishonlythisoperation'sincomplete nativepublication,retainpreviousrecordedleases,andpreserveoriginalCPUcleanup. Failure-loopinvalidIDdereferenceisnotnativecorrectness.
6. CPUdrainadmissionandnativeGPUcontentsretirementaredistinct. NoforcedGPUwaitunderdomain;nodeferredsyncsuccess;noGPUfenceasCPUlastuse.

## Reproduction

`unset PYTHONPATH PYTHONHOME; py -3.12 docs/engine/native-world-smh-source-recipe/reproduce.py`

This is a read-only ELF/document evidence extractor, not a test suite or runtime build. It checks original identity,FDEentry/ranges,wholeinstructioncoverage,relocationcells,guardcells,selectedcallsandcanonicalLF documenthashes. It records genuinelydynamic dispatch targets separately from staticresolvedcells. Complete numericaltranslation,producerextents,waitprogressandinstalledownerjoinsremainfalse in the machinegate. Do not promote this artifact's existence into final writer/source closure.
