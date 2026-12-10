# CPU producer brief — t_cd58d72d

Implement in `native_lighting/worklists.rs`, `light_numeric.rs`, `light_resources.rs`
and your own test files. Do not edit the GPU/shadow worker's files or installers.
The shared type definitions are `contracts/interface.rs`; the integrator imports
that module once. These are native types, not guest objects or descriptor tables.

## Finished cut and source ownership

Own the **whole inline producer of 062F6D30**, not just 062FBA30 or C90510.
Gather/filter/bin/flag/history/proxy details in the upstream authoritative
`lighting-worklist-cut.md:13–24` remain the recipe. Source P:`062F6D30:667–886`
and fresh ELF `gather` region in `evidence.json` establish:

1. Read buffered list selection from **SHIDWORD** update-thread buffer index;
   reverse-walk the u16 indices, limit accepted rows to 384, resolve original
   `A918C50 + 976*index`. Keep the u32 flag-table gate at +4, qword pointer at +8,
   exact type/filter predicates and the two independent source bitsets.
2. Preserve exact reverse-walk/filter insertion order before sorting (ties are
   not stable). Retain the original title light identity and a native snapshot ordinal. Acquire
   resource identities while `L` and selected view objects still exist; retain
   those backing/view publications. Do **not** copy heap-relative indices into
   either a sort row or native GPU data.
3. Keep `E414F0` as the **engine-slot/cache decision**, including its dirty
   comparisons and `a2` source bit. It is not a descriptor index. An implementation
   can preserve the original CPU-only helper or translate its documented fields;
   do not simplify it to a key-only map.
4. Snapshot source values once for post-sort arithmetic and resource leases. Run
   original sort inside the **same title producer scheduling interval**, while
   its global light-array root/content remain the borrowed generation. Neither a
   copied list nor an `Arc` on a Vulkan view makes title objects immutable. Parent
   supplies that CPU borrow; do not temporarily replace A918C50 with a native
   array or invent a TLS renderer context.

### Exact optional resources before heap extraction

P:`062F6D30:724–808`, ELF `062F702A–7173`:

* With `(L.u32@0x7C & 0x20)==0`, both gathered resources are absent; numeric
  dimensions are `(1,1)` and resource-mode byte is 1.
* Otherwise resource0 starts at qword `L+0x2A8` (680), gated by
  `L.qword@0x298 != 0 || L.u32@0x2B8 != 0`. Its view chain is `[[object+40]+24]`
  **only for stock descriptor arithmetic**; the native owner resolves the engine
  view/backing from the object **before** that arithmetic.
* Resource1 is the qword at `L+0x2B0` (688), conditional on `L+0x2A0` (672) and
  the nonzero CPU lookup `00697B90(L.u32@0x2C0, L.qword@0x2A0)`. That lookup is
  CPU tree/residency state, not a graphics dispatch (P:`00697B90:64–126`). On
  success use its actual associated engine view, expand the two u16 at object
  `+0x38/+0x3A` to u32 dimensions, and keep object byte `+0x42`. The lookup return
  is a gate, **not** the texture handle. Default dimensions remain `(1,1)`.
* Packer-local resource2 is selected by the original BE779F8 / BE77810 light-key
  override branches (P:`00C90510:2011–2296`). Carry that selected semantic
  resource/override identity separately even though the three bounded consumers
  below do not load its word. Do not silently force its gate off.

`Option<R>` reflects the **source selection/presence branch**, not whether a
native descriptor allocation happened to return ordinal zero. The scalar byte is independent of resource presence: preserve the original
float-compare/clamp/FMA quantization, including exceptional inputs.
A selected-but-unavailable native view is a preparation error, not absent light.
Resource2 can originate from the32-byte T32 heap **or** the16-byte heap
(`00C91465–00C914D9`, `00C92CA7`); retain actual owner/type, not a sampled-image
assumption. The source also reads game TLS flags at -0xF0 in this branch; preserve
those as explicit CPU selection inputs, never a renderer TLS object.

## Tie/NaN equivalence — settled implementation decision

**Retain the original CPU sort, not Rust sort/total_cmp.** This closes exact
permutation and max-fold equivalence by running the same original primitive;
there is no proof obligation that two different sorting algorithms happen to
produce the same order. No native renderer/console continuation is retained.

Fresh original ELF call tree of `062FBA30..062FCD7A` is only self recursion,
`062FD320..062FD7F6`, `062FD800..062FDBA8`, base `memmove` and stack-check failure.
No `fs`/`gs` access, graphics import, renderer context, GPU allocation or command
encoding exists in those bodies. The meaningful data reads are original light
fields reached by **row dword0**; the other 28 row bytes are copied/moved with the
row, never interpreted. Therefore `SortRow {title_light_index, snapshot_ordinal,
carried}` keeps the exact original ordering while resource identities stay in
native CPU vectors. The old descriptor fields need not exist in those rows.

Exact ABI at ELF `062F727F–72D7`:

```text
RDI = begin pointer; RSI = begin + 32*count; RDX = count (initial ideal budget)
callee stack +8..+55 = by-value 48-byte MEMORY-class SortClosure
  +0x00 axis float4; +0x10 origin float4; +0x20 &M; +0x28 copied tail
```

`StockCpuSort` and `SortClosure` in `interface.rs` encode this as `extern
"sysv64"`. Do not pass an MS-x64 callback, pass a pointer in RCX instead of the
aggregate, pass log2(count) as the budget, or accidentally call the renderer
062F6D30 itself. Resolve the original sort symbol per build; the ELF VA in this
document is original-build evidence, not an installer offset for 1.002.
The copied tail has no numeric role in these bodies; initialize it deterministically
in the native closure. Preserve caller FP state; do not enable fast math, change
rounding/DAZ/FTZ or canonicalize NaNs before the call.

The original algorithm is an introsort: <=32 rows uses insertion; >32 uses a
median/median-of-three-samples pivot, equal partition, recursion on the smaller
side, budget `(ideal>>1)+(ideal>>2)`, with heap fallback when it expires. It is
**not stable** for larger equal runs. The 15 recovered `vucomiss` branches are
in `sort-branches.tsv`: all immediately feed `ja` (ordered >) or `jbe` (<= **or
unordered**). The pseudo-C's `if(type>4)` after these comparisons is an eflags
recovery error. Signed zeros compare equal; unordered keys enter the equality/
unordered side, **not** a synthetic total-order bucket. Do not introduce an ID
tie-breaker or select stable-sort for a seemingly harmless optimization.

For each comparison visit the primitive also folds `z+r` into M, while its
ordering key is `z-r`. The fold order must remain original for NaNs: x86 MAX
returns its second operand on unordered/equal cases. Do not precompute M with a
Rust reduction. Caller seeds `M=1.0`; for **one** accepted light it first executes
the singleton `max_sse(1.0,z+r)` at P:`062F6D30:820–855`, then calls the sort (which
has no comparisons for count<2). For zero lights retain seed 1.0. This singleton
pre-fold is part of the producer and was missing from an arbitrary sorted-input
API. FMA type4 radius, horizontal-add order and `max_sse(r0,r0*scale)` stay exact.

A future fully native translation may replace this primitive only by reproducing
its **whole CFG and comparison/fold visitation**, with offline differential
fixtures against the pinned original. It is not required for this implementation
wave. The present card authors the private static thunk/call contract and tests;
parent owns any test execution. No test or original routine is executed here.

## Descriptor-free numeric ABI N1

Use `NumericLightN1` (512 bytes) plus `LightResources<R>` and upload-time
`LightResourceRemap`. **N1 is not stock C90510's ABI.** It preserves numeric offsets
but replaces the three mixed resource words with an unshifted u32 scalar field:

| Offset | Stock meaning | N1 |
|---|---|---|
| `+0x30` | low24 gather resource0 index; high8 independently quantized scalar | `scalar_30_u8` plus separate `resources.texture0` |
| `+0x34` | packed half/previous-slot/scalar numeric lanes | unchanged numeric word; **not a resource index** |
| `+0x4C` | low24 gather resource1 index; high8 scalar | `scalar_4c_u8` plus `resources.texture1` |
| `+0x60` | low24 BE779F8/override index; high8 scalar | `scalar_60_u8` plus typed `resources.resource2` |

Translate C90510's original arithmetic and branch conditions; do not call it with
invented descriptors and then clear its indices. The old pseudoc (and upstream
worklist note) incorrectly tied the high-byte clamp to descriptor presence. ELF
`00C9108E/92`, `00C9109C/A0`, `00C92845–76`, `00C932E8/F2` proves float comparisons:
for +0x30, scalar is L.f32@0x324; ordered >1 yields255, ordered <0 yields0,
otherwise FMA(255,x,0.5), trunc-to-signed and low-byte extraction. A NaN takes
the conversion path (integer-indefinite low byte0), not a resource-presence arm.
The other two resource words use their own original float inputs/branches
(+0x4C at `00C912CA–00C9131E`, +0x60 at `00C914DE–00C91544`). Do not force255
for a valid resource. Keep every other initialized numeric word and optional
block; do not rename unknown packed lanes color/radius. Initial stock 512-byte
zero-initialization establishes defined **numeric defaults**, not permission to
clear resource identities. Source P:`00C90510:128–146,1495–1632,1910–2006,2230–2301`;
ELF store evidence above. Eight 32-byte plane blocks start at +0x90; original
stores at `00C908CF`, `00C91D0F`, `00C91DAB`, `00C91F6F`, `00C9238C`, `00C9246D`,
`00C92694`, `00C92744` establish their numeric footprint. Preserve the active
plane-count byte and numeric/plane contents; bounds are native correctness, not
an excuse to skip selected planes.

The GPU worker's exact CS124 transform consumes `LightResourceRemap` at the
record load, leaving +0x34 and other numeric fields unchanged. PS344/CS273's
bounded loads touch no changed mixed resource word, so N1 needs no index clearing
or resource substitution for those programs. New material programs outside the
selected census require their own checked N1 field-load transform; never infer
that declaration-only means globally dead.

## Publication, ranges and history transaction

* Sorted numerical buffer range: `[0,512*n)` associated with current D6FF2F0
  native child, after the **whole bound-consumer set** has passed N1 compatibility
  admission. Without that proof use only a recorder-private checked N1 binding,
  not replacement of the shared root publication.
  Capacity384×512. Keep child/alias/slice publication coherent. Do not use D6FF310
  (the different 248×512 root), and do not upload these bytes to D6FF2E8.
* Depth bins/footer: exact `[0,0x1002)` transfer to D6FF2E8. The untouched last
  halfword of a 1025×4 allocation is **not part of this producer**. Empty input
  still publishes bins with earliest=384/latest=0 and f16(1.0) footer.
* Flags: independent `[0,0x30)` transfers to B9AAB20/B9AAB28; predicates and
  sorted namespace from the authority, never the source-index bitsets. Proxy
  type buckets remain type1/4/32/2 with variations1/5/7/3, index roots36/36/36/42,
  136-byte records and source-derived high-bit predicate.
* History is a prepare/commit/abort transaction over the two maps. Missing is -1;
  store -1 too; duplicate keys last-win in original traversal; empty flips/resets.
  Commit once after the complete selected producer is admitted, not after sort
  alone and not after a failed resource acquisition. Return the transaction in
  `PreparedLightBatch`, not a cloneable object that can flip twice.
* Acquire/retain upload/native views through all selected proxy/classifier/
  deferred consumers and any escaped temporal readers. CPU map-bank flip is not
  GPU completion. Reuse existing ring/page and owner completion leases.

## Worker verification contract (author only; parent executes)

Compile private library/tests. Author cases for count0/1/32/33/41/42/384,
equal-key rows with distinct snapshot ordinals, +0/-0, NaNs in each side of a
comparison and max-fold input, budget fallback, singleton pre-fold, descriptor
independent scalar >1/<0/NaN/-0 quantization with both resource-presence states,
original helper call convention,
source dimensions(1,1)/u16 expansion, exact transfer ranges, sorted flags,
last-wins -1 history and abort/no-flip. A test using `total_cmp` as its oracle is
invalid. Keep the static original helper as the oracle/implementation, not a
fabricated expected total-order permutation.

Existing coherent checkpoint `84bd15ae` has useful bins/flags/history kernels;
selectively reuse those **files**, not its docs as proof that gather/sort/N1/
proxies were already implemented. Deliver public prepare/publish hooks and no
GPU recorder installation from this card.
