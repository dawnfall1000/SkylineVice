# Runtime producer map and numerical ABI

`api.rs` fixes names/layouts; this is where each value comes from. Addresses are
original ELF VAs, not installed 1.002 addresses. Integrator uses the existing
per-build symbol mapping. All copies occur under the same title producer borrow
as gather/sort, with publication identities retained; zero-filled native defaults
are not replacements for missing live values.

## NumericArgs at original argument offsets

Original caller `062F76E3–062F799E`, especially its stack record at owner+6240,
provides the exact map below. The native recipe keeps the numerical offsets but
has no resource inputs at0C/10. Associated original spans are attached here.

| Offset | Input / exact source |
|---|---|
|00 i32|E414F0 result from sorted row+4; default -1. This is the engine/cache slot, NOT the current history slot |
|04 i32|Provisional current slot: with `v = override_p OR NOT(lookup_slot==-1 AND (L80&200000)==0) OR ((L80>>1)&1)`, set to the current accepted-slot counter if v, otherwise -1; increment counter by lowbit(v) after preparation. Keep the existing worklist transaction's exact implementation |
|08 u32|Raw L30C |
|0C..13|Unused native holes. Original had two console indices here; native recipe never reads them |
|14,18 u32|Actual source dimensions from selected resource1 object u16+38/+3A, expanded; defaults1/1 from original source branch. CVTDQ2PS interprets these bits as signed dwords (u16-expanded title dimensions are nonnegative) |
|1C u32|Actual object byte42, expanded, default1. Output+10 uses `(mode+15)&15` shifted18, not a native descriptor category |
|20 i32|Previous-history map lookup by keyL340, default -1; duplicate keys last-win original traversal |
|24 i32|Signed BE77100[384*buffer+sourceIndex] if override_p, else -1 |
|28 u8|override_p: BE77800 **equals1** and bitBE77700[buffer,sourceIndex], not merely BE77800bit0 |
|29 u8|Depth-bin flag lowbyte: flags7Cbit12 AND ordered L338>0; source C62F75E7–C62F7602 uses SETA after VUCOMISS. Do not copy the full temporary dword (its upper bytes are not a canonical bool) |
|2A u8|Caller selector choosing L384 instead of L338 in output+10; deferred caller explicitly initializes0 |
|2B u8|Deferred caller-owned0 |
|2C u8|(L80>>1)&1 |
|2D u8|BE77760 bit set OR BE77700 bit clear, using the original SHIDWORD-buffer/source-index namespace, not sorted ordinal |
|2E u8|If L7Cbit3: `(L3CB&0C)==0 && !(L80&800000)`; else if L7Cbit10: L368bit0; otherwise L7Cbit4 |
|2F u8|Frame-half index selecting raw u16 at L3BC+2*index. Deferred caller initializes0; API takes actual caller value, not hardcoded loading0. Preserve 0/1 temporal banks when a selected caller supplies them; reject out-of-record range as native bounds error before entry |
|30 u8|Only value1 bypasses initial timecycle radius scaling. Deferred caller initializes0; don't apply that default to all C90510 callers |

`prepare_batch` must use `transaction.outputs().slots[i]` (or its existing
accessor) BEFORE committing. Its current call to emit_numeric(light) discards
all slots/dimensions/environment; this is the exact API expansion required.
No circular dependency is needed: args are CPU transaction outputs, not GPU
results. Use the same light snapshot ordinal after original sort permutes rows.

## NumericEnvironment fields

| Native offset | Original value / selected operation |
|---|---|
|00..0F|Camera origin vector passed in original XMM0 at C62F797C; per-light relative position is calculated internally |
|10 u32|Actual ordinary CPU thread flags at `[fs:0]-F0`. These choose main/worker timecycle and colour banks with mask6; resource2 uses mask26. Never allocate a dummy FS/renderer context |
|14 u8|A90E4B0, original class/tail gate |
|15 u8|B3F073C, compare exactly to1 |
|16 u8|B3F073D, compare exactly to1 |
|17 u8|B4237F0, compare exactly to1 |
|18 u8|C167119 (nonzero/Boolean profiles used at source) |
|19 u8|C16711A, preserve full byte; source sometimes checks lowbit |
|1A u8|Actual CPU auxiliary publication CC360C0 byte18D |
|1B u8|Same publication byte160 |
|1C u8|Same publication byte16D; testbit0 |
|20 f32|Same publication f32+15C |
|24 f32|A912620 runtime fallback scalar; initial file value1024 is not runtime authority |
|30 float4|C15F300+740 (main CPU colour scale) |
|40 float4|D6FF4F0+740 (worker CPU colour scale) |
|50 float4|BE4CC40 source colour fallback; original VBLENDVPS semantics preserved |
|60 raw16|D8269A0 packed world-origin block; PSHUFB9AAAED0 extracts signed halfwords12/14, I32 conversion, then FMA with9AABB80=(32,32,0,0). Never replace with camera origin or only lowtwo floats |
|70..AF|Main TimecycleNumeric bank, described below |
|B0..EF|Worker TimecycleNumeric bank; exact main addresses+16C0 |

Each TimecycleNumeric is64bytes with the following52 live numerical bytes:

| Bank offset | Main ELF source |
|---|---|
|00..0F|D799950,54,58,5C = baseD799580+3D0,3D4,3D8,3DC. Ordered `(-L78)>L78` selects one of two pairs |
|10|D799948 |
|14|D79994C |
|18|D7999C0 |
|1C|D7999C4 |
|20|D7999BC |
|24|D7999B4 |
|28|D7999A0 |
|2C|D7999A4 |
|30|D7999A8 |
|34..3F|Native reserved, unread |

The native assembly rebases original LEAs onto these compact fields. The
negative LEA displacement for the first pair and colour vector is only address
arithmetic ending at an actual numerical input; there is no renderer-layout
object or scratch memory around them. Individual root-relative auxiliary reads
are replaced at C9073C/C91C4C/C91C59/C91C6A/C92021 by the four explicit fields.
The original CC360C0 object is not passed or padded into the native routine.

## CPU-only helper retention and ABI/effects

Original helper bytes were extracted and scanned as part of this diagnosis;
`helpers.json` records actual calls, TLS operations and non-stack writes.

* **062FBA30**: keep existing `StockCpuSort` SysV64 ABI and by-value48-byte
  closure. Its full original recursion/memmove/cmp visitation and singleton
  pre-fold are already authoritative in ../cpu.md. No redesign or new sort.
* **00E414F0**: safe retained CPU leaf `extern "sysv64" fn(light:*const u8,
  a2:u8)->i32`. Only RDI and lowESI are meaningful inputs; result lowEAX is slot
  or -1. It compares title key/flags/position/radius/type against original
  CPU light-cache records, reads BE4ADE0/BF6E898-selected banks and CC360C0
  configuration, and does no non-stack writes, calls, FS/GS, GPU work or
  descriptor extraction. Requires the actual light/cache generations under the
  producer interval, not a key-only replacement. Signed dirty/NaN comparisons
  remain original automatically when retained.
* **00697B90**: retained CPU residency-tree query
  `extern "sysv64" fn(key:u32,tree:u64)->u64`; zero/nonzero is only a gate for
  objectL2B0. Its fallback static initialization writes E556E98 through executing-
  base cxa_guard_acquire/release; otherwise reads CPU search/residency tables.
  No renderer TLS, GPU command, native descriptor allocation or image return
  contract. Keep its title CPU table lifetime; never mistake its return for the
  selected texture handle.
* **01FA93A0**: CPU radius helper for proxies, RDI=actual light, XMM0.low=result,
  ordinary game CPU TLS flags only, no command context or non-stack writes.
  Its CALL0 debug holes have the same proven non-installed marker. It can be
  retained only while those actual CPU config/root publications remain valid;
  otherwise translate its already closed radius prefix using this numerical
  environment (C905DA–C90810, with its documented proxy clamp applied by proxy
  code). Do not reconstruct a dummy root to call it. Resolve its build symbol,
  don't use a hardcoded original VA as a native function pointer.
* **Base sincosf**: retain the executing-base math provider with original SysV
  `fn(f32,*mut f32,*mut f32)` ABI (angleXMM0, sineRDI, cosineRSI); distinct32-bit
  output writes only, preserve angle and FP state. It is not a GPU callback.

C90510's native numerical kernel itself needs **none** of these helpers. The
only retained operations in the kernel are mathematical instructions and owned
native snapshot reads/output/stack writes. Do not retain ProvisionAcceleration-
BucketStorage or any descriptor constructor as a CPU-helper shortcut.
