# Shader-group instance publication, row replacement and resource retirement

## 1. Authority, result and limits

Static prerequisite for **t_e2274ffd**, task **t_1bd4bc59**. Source base is exactly
`ad41f54bd6963b2787b418fe6395796be947c1e5`; native API comparison is separately pinned to
`7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. The private worktree was reset to the required
source base before the evidence-only change; the initially inherited main/merge is not part of
this deliverable. Integrate the final **documentation commit only**, not an unrelated runtime
ancestry. No dependency on unfinished implementation cards is assumed.

Original ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA-256
`8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
Addresses/offsets below are hexadecimal. Sizes described as byte counts are explicitly identified.
`I` is the 0x38-byte group instance, `P` a 0x40-byte parameter/pass row, `E=[P]`, `D=[E]`.
These are not a native PassHandle or a texture backing. Their pointer identities must not be
substituted for native publication generations.

**Result:** the missing later `P+28` producer is concrete: placement `0854A590`, through
`01404490 -> 01BCA490`, accumulates newly created auxiliary views, then publishes its exact
owned list. Its pending request producer, refresh/materialization and cancellation paths are
joined below. Both same-vptr constructor modes, row copies, replacement, parameter mutations,
prebuilt-range refresh/consume/retire, owned dictionary/list disposal and native service gaps
are specified in `contracts.tsv`. Original full-FDE bytes, instruction-aligned operation spans,
constructor call census and exact runtime-source hashes are in `evidence.json`.

**This is a required receipt CONTRACT, not an installed receipt.** Native instance/row
publication integration and a production CPU lifetime issuer do not exist merely because these
interfaces are specified. The parent must keep those engineering/scheduling gates closed. No
race, runtime-selected callback, universal source exclusion, GPU content readiness, working
native instance replacement or title integration was observed here. No runtime/installers,
shared caches, main tree or canonical IDA were edited. No tests, builds, GPU/window fixtures or
boots were run. Running the extractor is static evidence reproduction, not a title test.

## 2. Mode and table identity: the same class has different owners

Both constructors install `0A295B20`; its actual `+8` relocation cell `0A295B28` resolves to
`00C88D30`. **Slot0 resolves to `02C28560`, the independent nondeleting destructor.** It
tears down/free rows and the same mode-controlled dictionary/list/remap/table tails, but does
not free I. There need not be a direct CALL to an indirectly reached slot. The class/vptr alone
says nothing about borrowed ownership. The executable RIP-address scan finds the three
constructor/publication LEAs (`00AA7DCD,00C7CAF1,00C7D75B`) and the two destructor LEAs
(`00C88D52,02C2856A`); their original containing FDEs are retained.

### Borrowed-copy constructor `00C7CAE0`

* Copy `source I+8` to new `I+8`, **without dictionary increment**.
* Allocate/copy the `I+20` remap records: count/capacity are u16 at `I+28/+2A`; rows are
  0x18 bytes. Copy row key at +0 and the owned u16 vector at row+8 through `084E41D0`.
  Vector count/capacity are u16 at row+10/+12. Allocation capacity is not initialized count.
* Copy the packed pointer/flags word `source I+30` verbatim, then OR byte `I+30` with 4 at
  **`00C7CC8C`**. This marks dictionary and null-terminated backing list as borrowed.
* Allocate the `I+10` qword row array, capacity u16 `I+1A`, publish count u16 `I+18`, and
  allocate/copy each 0x40-byte row through `00C819C0` (`00C7CC57`).

The executable-segment/FDE-validated direct census finds nine constructor calls:
`00C78331,00C7C588,00C8A106,03D35309,062733A0,06273616,0636E5BA,063710D1,07D13972`.
A common primitive must serve these, not just the detached-child map caller.

### Owned-variant constructor/cache `00C7D030`

RDI is the variant cache, ESI the policy, RDX the source group. It hashes the selected per-effect
policy, checks the cache under the reader gate, releases it, takes the exclusive gate, and checks
again. A hit returns an **existing publication**; it must not mint another generation. A fresh
instance initializes `I+8`, row/remap state and `I+30` to zero (`00C7D76A..77F`), so bit2 is
clear. Selected effects produce initialized rows through `03948E30 -> 03949320`. The hash-table
publication can contain the completed instance or a null negative result. Duplicate/partial
construction is deleted before exclusive-gate release. Preserve null/miss and per-effect
policy selection; do not reduce the function to “allocate an owned clone.”

Its nine direct calls are `00C7828D,00C7C5D6,0636E4C9,06370803,06375648,06375744,
06375865,0637B7DD,063AA77B`. The three `06375450` arms and `0637B150` therefore cannot be
excluded by the borrowed-child diagnosis. `00C7C470` may select the variant and then **copy it**
with the borrowed constructor. The selected cache result and returned clone are distinct receipts.

### Placed group and owned links

The fresh variant's zero dictionary/list does not prove that all owned-mode instances have empty
links. `00AA7C90` places the actual drawable group and its dictionary, row array and backing list
from the DAT map. It places each mounted dictionary texture and each null-terminated group-list
backing, establishes the original dictionary/texture lookup scopes, and calls `0854A590` for each
row. It also clears the group remap header and recomputes row summary flags without turning the
group into borrowed mode. Native inputs are the real **mounted dictionary/resource-map
publication and texture-list receipts**, not copied guest TLS state. CPU placement fields and
scope ordering still matter even though console view creation is replaced.

Required identity:

```text
InstancePublication {
  existing-owner issued identity + generation,
  mode: CopyBorrowed | OwnedVariant | PlacedOwned,
  source/mount/variant-cache publication where applicable,
  dictionary ownership disposition,
  packed-list ownership disposition,
  ordered RowPublications and owned remap bytes
}
```

CopyBorrowed suppresses the title refdrops on dictionary/list, **not** native lease retention for
resources read by the copy. Never infer mode from an address, class name or vptr after reuse.

## 3. Row initialization and copying: initialized bytes are not a ready texture

`03949320` creates an initialized P for E. `u16[D+6]` is the CPU-block byte count. It allocates
and zeroes that block, installs the prefix of `u8[D]` constant pointers, then advances each by
`u16[ qword(D+18) + 2*i ]`. The texture-qword region follows the constants if `u8[D+1] != 0`.
Metadata defaults copy only their proved typed sizes/offsets. P+18/P+28 are reset; P+38/+39 flags,
u16 P+3A owned byte count and P+3C metadata are populated. Depending on the defer-prebuild
argument it calls `00C7DE90`, then performs `00C7E6E0` named texture binding. E/D are borrowed
mounted effect metadata, so their readiness/mount lifetime is part of the row receipt.

`00C819C0(RDI=source P, RSI=new P)` copies exactly u16 source P+3A CPU bytes. It rebases each
constant pointer relative to old/new block and, when source P+10 is nonnull, the texture-array
interior pointer P+10. Only that nonnull-source-array arm visits tags. Every negative texture word
with nonzero low63 bits in that arm acquires **0x20** weighted reference
through `00C81BD0`. Positive views, zero and signbit-only values are not that retain operation.
It clears P+18 and the P+28/P+30 pair, preserves metadata/flags, then constructs new prebuilt
ranges. P+10 is an interior pointer: it is **never separately freed**.

**Important source-lifetime join:** a positive texture pointer in the copied CPU block may be an
auxiliary owned by the **source row's P+28 list**. The clone's empty P+28 neither owns nor retains
that CPU auxiliary. Acquire its coherent native view/backing/content lease while source admission
still covers the source row. Retaining a copied pointer vector or the clone shell does not keep
that source auxiliary alive. This is a required lifetime contract, not evidence that a race ran.

`RowPublication` must contain the selected E/D readiness identity, initialized constant byte
spans in original order, typed semantic texture choices (positive view/tagged reservation/default
or absent), owned auxiliary publications and prebuilt content versions. The CPU block's pointer
prefix, pointers and console descriptor-index suffix are not native GPU constant bytes.

## 4. Replacement and every shared mutation primitive

`07D13BD0` is an **instruction inside FDE `07D13480`**, not a callable producer entry. Its
exact path is:

1. `07D13972 -> 00C7CAE0` builds the group copy.
2. For a selected row, `07D13ADE -> 03948E30` builds a replacement initialized row.
3. Match members by **hash and kind**, then `07D13B5C -> 00C78390` copies selected values
   from the **original SOURCE group row** loaded at `07D1399C..9B1`.
4. `07D13AB7..AC9` selects the **new clone’s own copied row** for replacement.
   `07D13BA9 -> 02C286B0` tears down that copied row; `07D13BB6` frees its 0x40-byte shell.
   The source row used in step3 is NOT retired.
5. **`07D13BD0` stores replacement into the copied qword row table.** Later texture setters in
   the same parent may still modify it. This store is not a final immutable-material receipt.

If no row qualified, `07D13C01` deletes the unpublished clone. This is draft cancellation, not
retirement of a map-published instance. The shared mutation boundaries must all update the
same native row publication:

| Primitive | Exact distinction |
|---|---|
| `00C78390` | Equal kind only. Kind3 copies the metadata-sized numeric member and, if prebuilt, copies the full corresponding constant range. This path does **not** first perform an epoch-COW test. Kind0 retains the new negative tag before releasing the old one, then copies the source lane and updates its semantic suffix. |
| `00C7C950` | One-based member. Size from type table × `(count or 1)`, clipped by available input bytes. CPU member write precedes prebuilt update. Nonzero epoch retires/reallocates/copies the entire constant range; zero epoch patches the selected bytes in place. |
| `00C7EF10` | For kind0, publishes input lane **before** lookup/retain and old-tag drop; differs from member-copy order. Converts a resolved reservation to a negative tag. Updates the selected semantic suffix; stamped suffix takes COW. |
| `00C7E6E0` | Named member lookup has its own misses/FF/kind skips, source lane publication, tag refchange and suffix COW. It is called by initialization and placement, not only explicit setters. |
| `00C800B0 -> 00C802A0` | Bulk typed/hash-selected texture updates use the same tag/suffix resources and must join the row version. The original full mixed-body footprint is included; this report does not authorize replaying its console half. |
| `0854A0C0` | Rebuilds the whole semantic suffix in zeroed scratch from current texture selections. With saved epoch nonzero, `0854A224` CASes that exact epoch to zero. A **failed CAS exits without copy**. The winning arm retires old range, allocates a new range, stores address/zero epoch, then copies scratch. Epoch-zero arm copies the existing range. |

A native immutable content version must survive **all** these writes, including the numeric copy
path that lacks stock COW. Allocation `Arc` lifetime alone does not protect bytes from overwrite.
Copy the initialized numeric ranges into owner-managed immutable upload slices or retain an
actual content version; do not manufacture a title CPU completion/epoch stamp. Mutable metadata
or shader-constant samplers require their own semantic descriptor leases; texture reservation
references are not sampler references.

In the suffix COW paths of `00C78390` and `00C7EF10`, stock retires old before allocating/copying
from old (`00C78689 ->691 ->6BB`, `00C7F0C2 ->0CA ->0F0`). Old units may already be bitmap-free.
The native adapter must retain/capture the old initialized bytes **before** its retire/reuse
decision; neither the later memcpy nor a copied old address is a content lease. Preserve the
CPU-visible operation order while keeping native source bytes alive independently.

### Standalone rows are not instance ordinals

The constructor census also finds real row owners outside I: `00C819C0` has five direct calls,
one in the group copier, one at `02C27C8B` (`02C26D90` publishes obj+380), and three at
`089F5B7C/5C36/5CE9` (`089F5920`, embedded row at selected record+20). The task producer
selects its source through the actual owner callback, then may copy matched members. Its row
last-use/cleanup is `089F6660`: invoke owner callback first, clear/update record state and drop
record+60 resource dependency, decrement livecount, **then** `089F673D ->02C286B0(record+20)`.
`089F6260` walks the actual selected chains. This row's shell belongs to the record, not heap P.

Dedicated obj+380 cleanup joins `02C27DEF/02C27E7C` and `02C284CE`, followed by row shell free
and cell clear; `02C28670` independently handles obj+60. Initialization `03949320` has three
direct callers, including `03508477`: billboard row published to `0BF20EB0`, retired by
`0699E79E ->02C286B0`, shell free and cell0. Task source tables are separately destroyed by
`03C53C50` (the two entries per `E540248` row); global `D65BF50` is also consumed by
`02C26D90` and independently retired by `057147D0`. The complete twenty direct `02C286B0`
calls and original containing FDEs are in evidence, including shutdown, dedicated and task users.

Therefore use `RowOwner = Instance(publication,ordinal) | Dedicated(publication,cell) |
TaskRecord(actual record publication) | Global(actual owner publication)`. Its generation must
come from that producer, never an invented enclosing I. Parent source-domain/record callback
admission remains required; this map does not manufacture its scheduler issuer. The semantic
row primitive covers these owner forms without creating callsite-specific renderer arms.

## 5. Actual P+28 producer and callbacks

The later nonzero writer is not hypothetical:

```text
00AA7C90 row loop
 ->0854A590 placement
   -> callback [0AB20B60] at0854AE97 and0854B75D
   ->01404490 at0854B067,0854B0B4,0854B7A8
     ->01BCA490 at0140455B (derived sampled auxiliary)
     ->u8 tempcount++ at0140456A
     ->scratch[oldcount]=return, INCLUDING null, at0140456D
   ->00C7E6E0 at0854BB01
   ->P+28=0 at0854BB06
   ->if count: zero16-byte header; P+28=header at0854BB3E
     rows pointer at0854BB78;capacity at0854BB7C
     ordered qword copies at0854BB9A;count at0854BBA9
   ->00C7DE90 at0854BBAF
```

Before those texture/aux arms, placement resolves serialized P+0's effect hash through the effect
table (miss selects the actual default effect), checks the P+4 `atem` tag and compares the
serialized P+20 layout with D. Layout mismatch calls `03949320(P,E,defer=1)` at `0854A9E7`,
replaces the CPU block and migrates values via the shared constant/texture setters; it restores
the saved P+38 **word** and P+3C dword at `0854A9D6..9F1`. Layout match (`0854B1CF`) keeps
the DAT-interior P+8 block and writes selected views directly into its texture lanes, including
`0854B7BC`. P+20 is serialized placement metadata: runtime initialize/copy does not initialize
it. Do not copy it as proved initialized runtime payload or force placement's matched arm through
an invented heap allocation. CPU free disposition is still the title allocator/AMPR owns logic,
not an unconditional host free of an interior DAT address. `003A4CA0` first asks the current
allocator Owns(+D0), otherwise tests the enabled AMPR window, otherwise walks registered
allocators and diagnoses no owner. An in-window address skips a heap free; an actual heap
allocation uses its owning allocator +10 free. Runtime placement addresses are not witnessed
here, so do not assert which dynamic disposition a matched DAT block takes.

`01404490` begins with the backing's existing sampled view `[texture+28]`. Metadata returned by
`01404590` must have bit0x40 before a derived view is even considered. A high dimension nibble
in the literal bitset `0xAC8` (with nibble <=0xB) is already acceptable. Otherwise it compares
against the low-kind-specific byte of `0x010B090603`, with lowkind>=5 selecting zero. Equal
means reuse. The special optional-context image selects the default white-array backing's
sampled view and **does not append**. A real new view request uses the original seed at
`09AB0C60`, u32+10=0xFFF, qword+14=0 and byte+19=desired dimension. Only this creation arm
increments the u8 temporary count and appends the return. Native list publication must preserve
ordered holes and byte count; it must not compact nulls or claim every selected view is owned.

The callback cell is **not unresolved**. Original RELATIVE addend at `0AB20B60` is `08545C10`.
A full executable RIP-reference scan, filtered against instruction boundaries decoded from
original FDE starts, has one writer: `06F56EBA` in `06F56E80`. Its actual LEA at `06F56E9B`
selects **`08549C10`**, then the two calls above read that cell. A decode starting one byte later
invents a false 32-bit writer; the reproducer rejects it.

`08549C10` can return an existing placed-texture map hit, a dictionary-chain hash hit, or a
streaming-table result with an out-tag. The streaming arm stores the actual tag via RCX at
`08549EC5` **before** resolving/checking its readiness/backing. Failed readiness falls through
to dictionary/resolver arms without clearing the out-tag. Placement can therefore receive a
nonnull fallback backing AND that earlier out-tag; do not assume both came from the same arm
or silently replace the callback's output-pair semantics. Capture/validate actual selected
reservation ownership with both outputs, preserving source fallback order. It also has active/source dictionary scopes and
an optional resolver callback; neither a zero out-tag nor a positive backing proves independent
lifetime. `08545C10` is the original fallback and can create/cache a backing from a texture load.
Both original FDEs are retained even where the pseudo-C export is absent. These are **texture
selection semantic inputs to the existing mounted/streamed texture owners**, not a second native
texture catalogue and not a recreated guest renderer TLS mirror. The parent scheduler must
capture the selected dictionary/stream publication under the actual producer scope. No runtime
selection between the initial/default and startup override is claimed.

## 6. Aux request lifecycle: append, refresh, materialize, cancel

`01BCA490(backing, request, optional_existing_aux)` normalizes the request and owns a 0x20-byte
auxiliary. Ordinary/immediate creation builds the view now. The transient arm requires backing
byte+10 bit0x4 clear and a **backing metadata tag2 entry T**, with T+11 != FF. **T is not the
0x40-byte request node:** T+11 is the slot index and T+10 the mode. On that arm:

* An existing aux is released first. If T+10==1, the normalized view is materialized now too.
  Immediate materialization failure destroys the aux through its deleting vtable slot and
  returns null, **including when the caller supplied that existing aux**.
* A new request takes the exact `TransientAuxiliaryViewSlots + 0x50*slot` lock and pops a
  0x40-byte node. Node+10 is the aux identity. The **0x1C-byte request** occupies +18..33;
  qword+34=`FFFFFFFF00000000`, dword+3C=0 initialize the separate buffer-range suffix. It links
  at the head (node+0 prev, +8 next); slot+38 is the free head and slot+20 the pool base.
  It increments slot+40 live count before unlock.
* Reuse does not append another node: it walks the **new backing’s selected slot** list and
  replaces the 0x1C-byte recipe for **every** matching aux in that slot. It does not globally
  search another old slot. Preserve all matches, not just first hit.
* Native request identity must be issued by the existing placement/view owner and include aux,
  backing and request generations. New acquisition/fulfillment must not survive cancellation of
  that exact generation, even when the CPU aux address is reused.

`0852FE10` first plans/maps the physical resources, then takes F08's slot lock and walks the
requests. For image-backed entries it derives exact normalized mip/layer/format ranges and
builds the selected view; buffer-backed entries use their separate byte/typed suffix. The list
**remains resident**; materialization is not an unlink or CPU acknowledgement. Setting transient
mode=1 at the end is not a receipt for initialized image contents. Implement fulfillment through
existing native resource owners, capturing their actual content/upload dependencies and generation.

`0852E140` selects the same slot from backing tag2 metadata. It saves next before recycling,
unlinks **all** nodes with node+10==aux, returns the exact 0x40-byte nodes to that slot free list,
decrements its live count, then unlocks. Its internal call takes the same original lock again:
retain that recursive-lock behavior or translate the list operation atomically, not a new
nonrecursive lock with nested acquisition. Only **after outer unlock** does it call `01BCBAB0`
and free the 0x20-byte aux (`0852E237`, `0852E252`). A pending request may already have a
materialized view; cancel must consume the request and unpublish its view exactly once while
recorded native leases remain alive.

Ordinary aux teardown follows the same final release/free without queue unlink. `01BCBAB0`
classifies aux+18 by the actual texture-alias or buffer-aggregate slab range, zeros the descriptor
bytes, pushes that exact slab index, decrements live count, unlocks and clears aux+18. Native
`release_guard` is **not** a substitute receipt: at the pinned runtime it deliberately returns
false for its own matching slot so stock performs the freelist push. A foreign-slot return true
only suppresses that push. Native unpublication and CPU token disposition are separate outcomes.

## 7. Prebuilt contents, consumption and retirement

`00C7DE90` is gated by byte `0E3F5360==1` and `u8[D] | u8[E+CFD] != 0`. Its record array is
16 × `(u8[D] + (u8[E+CFD]!=0))` bytes. Each record is `{address:qword, last_epoch:qword}`.
The producer publishes P+30 **before filling contents**. Readiness is after all copies/writes,
not after that pointer store.

* Constant i: allocate ceil(size/16) units, where size is
  `u16[qword(D+18)+2*i]`; store address/epoch0 and copy **exactly size** bytes from P+8's
  rebased constant pointer. Zero size reserves no units and copies no bytes, but stores the
  non-owned pool alias `base + hint*16`, not necessarily null. This alias is not a byte lease.
* Optional trailing record: allocate `4*u8[E+CFD]` bytes, epoch0, zero that initialized span,
  then use each texture's byte semantic selector from `qword(D+8)` unless FF. Tagged lanes
  resolve through their actual reservation table backing; positive lanes use their view;
  misses use the default selector table at `qword(D+10)`. Stock fills descriptor indices.
  Native fills **semantic bindings backed by leases**, never console T32 indices.

Stock `002EBB00` consumes these rows and stamps zero-extended frame epochs, including the
trailing record at `002EBD7F` and selected constants at `002EBEA2`. Native material capture
must use mounted pass/readiness and the actual row publication, not opaque PassHandle-relative
stock layouts. The pinned `world_material.rs` copies bytes and writes attempted epoch stamps;
that alone is not the complete resource-publication or CPU retirement issuer requested here.

`0854A2A0(address,epoch,bytes)` compares unsigned qword epoch against **zero-extended
u32(frame_epoch-3)**. Old/equal returns ceil(bytes/16) bitmap units; zero bytes does no bitmap
work. Newer queues `{address,epoch,bytes,16}` under `E3F5300` into
`(head + min(u32(epoch-threshold),2)) % bucket_count`, even for zero bytes. Frame begin
`019889D0` drains a selected bucket and returns units; this is age-based stock policy, not native
completion. Native retire must close new acquisition of the exact old content publication and
retain its allocation **and contents** until all descriptors/recordings/submissions release it.
Do not wait for GPU completion while holding CPU source admission.

## 8. Exact delete, owning tail and AMPR disposition

`02C286B0` is nondeleting row-resource teardown. `00C88D30` inlines the same resource order and
then frees each P. Group slot0 `02C28560` calls `02C286B0` and frees each P, applies the same
owned/borrowed tail, but keeps I. Slot+8 also frees I. `ShellDisposition` must remain explicit.
For each nonnull group row, in ascending I+10 order:

1. With E and nonzero u16 P+3A, visit u8[D+1] texture words. Only negative, nonzero-low63
   tags drop weighted0x20 refs. Under `E376350 + 4*(tagword&1F8)`, resolve the exact table entry
   from u16[tag+6]. Finalize only when entry+8 and u16 entry+A are both zero. After the whole
   operation, clear that exact negative lane; leave positive/zero/signbit-only lanes untouched.
2. Retire each constant range in metadata order, then optional suffix; free P+30 record array;
   clear P+30. If P+3A nonzero, free nonnull P+8 and clear **only u16 P+3A**. Do not invent
   P+8/+10 zero stores or a separate P+10 free.
3. Walk P+28's `{capacity:u32,count:u32,rows:qword}` list in order. Retire each nonnull aux as
   above; count0/free rows/clear pointer+capacity/free header, preserving the repeated reset on
   reread; clear P+28. Free P only when the caller owns a separate row shell (both group
   destructors do); `02C286B0` itself and task-record embedded rows do not free that shell.
4. For I, bit2 **clear**: decrement dictionary I+8's dword+18 and on zero call `00C90030`, then
   `003A3D90`; separately release every backing in `(I+30)&~7` until null when the packed word
   is >=8, then free that list. Bit2 **set** skips BOTH tails.
5. Dispose remap row vectors through `02F10310(I+20,u16 I+2A)`, then owned I+10 table by
   capacity I+1A and finally, for `00C88D30` only, the I shell; slot0 keeps I. Preserve the
   original title allocator/AMPR disposition in either case.

### Reservation helper ABI and actual physical span

`00C7B100` is **RDI=untagged8-byte object, RSI=exact table entry**, not the pseudo-C's damaged
floating-point ABI. It returns a detached backing; it does not perform the caller's final drop.
For whole reservations it rounds backing+18 down64KiB and size
`u32[backing+8]*(u16[backing+C]&FFF)` up64KiB and calls title buddy release `002ED3C0`, then
clears backing+18. For suballocations, the low12 tag selects a 0x38-byte descriptor row at
`E75A810`; actual table+C and size-class/mip metadata determine the released slab interval.
`002EED70` releases a slot and unmaps the buddy range only when the slab becomes empty.
Accounting is branch-specific: the whole reservation jumps at `00C7B1F8` over the
`E55D3A0` update entirely. For suballocation, after `002EED70`, `00C7B27C` tests requested
size&F000: if nonzero it uses the signed output delta, otherwise it negates the requested size.
A zero delta skips accounting; otherwise negate/sign-extend and subtract under `E0EF0A0`.
Do not replace this with “always subtract actually unmapped bytes.” It clears/recycles the table
entry, clears tag+6 and decrements live count. Preserve exact original bytes/formulas from its
FDE; requested, accounted and physically unmapped bytes are three different quantities.

Caller order is nonnegotiable: **tag lock -> weighted decrement/final reservation release ->
unlock -> `00C87990` backing refdrop -> clear pass lane**. The native AMPR PLT mapping owner
already implements mapping/I/O; do not issue a second unmap or substitute a Vulkan sampler drop.
The reservation lease must join that existing owner and actual native texture publication.

`00C87990` decrements u16 backing+46 and finalizes only for old1. Transient tag2 takes
`03E934C0 ->03E93650` unlink/physical-slot work, then ordinary backing destruction. Ordinary
nonowned/command/bucket disposal and `002F2630` registration, aux and metadata-tag cleanup are
distinct cases. Native equivalents use the existing backing owner, not stock renderer
`context+12180` bookkeeping or a dummy context.

### Owned dictionary and encoded page groups

`00C90030` sets the dictionary vptr, drops its parent at dictionary+10 (dword parent+18,
recursive delete only on zero), clears parent, drops the ordered dictionary backing list at
+30/count u16+38, frees owned arrays according to u16 capacities +3A/+2A, sets the paged-resource
base vptr, and calls `003A2900`. The caller returns its shell separately.

`003A2900` reads the real page-group header at object+8, counts bytes at header+8/+9, and
expands its encoded qwords into address/address/size triples. Negative encodings use address
mask `7FFFFFFFFFFF0000` and u32(lowword<<16) size; nonnegative use address mask
`0000FFFFFFFFFFF0` and `(word>>44)&FFF0` size. If `E555D60==0`, the first group is returned via
the system bucket allocator and the second via the other resource bucket, specifically `[0E7911B8]` and `[0E7911C8]`, using each original
allocator's +10 free slot and skipping null addresses. It does not host-free the dictionary shell. Its diagnostic/TLS
publication is not a native renderer-context ABI to replicate. The native page/AMPR owners must
preserve **this exact page-group disposition**, independently of GPU view retirement. Clones
borrow these links and skip their title refdrops, but still need selected native resource leases.

## 9. Finished engineering handoffs: one existing-owner join, not another catalogue

The following are **required API extensions/adapters**, not claims that these APIs already exist.
The exact six comparison source blobs and notable lines are retained under `runtime_files`.

| Owner/component at pinned runtime | Reuse | Missing join to implement |
|---|---|---|
| `sv-prim/startup_txd_views.rs` | `acquire_published(texture,aux,token)` validates an issued tuple; `retire(identity,token)` withdraws exact created view while existing leases survive. | Capture the tuple coherently with the row/tag/backing publication under source protection; include custom derived view requests and mount identity. Do not construct dictionary generation from a guest pointer. |
| `startup_prim_texfamily.rs` | Existing backing/view generations, upload observers and `retire_backing`/record retirement. | Return one coherent backing/view/content-readiness receipt for a selected positive/tagged/default semantic; exact expected-generation unpublish and explicit stock-token disposition. `release_guard` alone does not do this. |
| `startup_prim_rawview.rs` | `acquire`/root-resolution and leased native raw views. | For actual buffer-backed transient aux, use the matching coherent placement/root generation and initialized byte-range publication; never ask it to resolve an arbitrary texture token or reconstruct a mesh root from an aux address. |
| `startup_prim_textureview.rs` | Existing keyed view publication/retirement. | Route the actual normalized derived request through this/texture owner where applicable, with its backing lease; no duplicated global registry of the same view. |
| `startup_lifetime.rs` | Fan-out resource retirement/storage disposition. | Exact instance/row resource cohort receipt, matching publication generation and CPU footprint. A successful fan-out count is not actual CPU child acknowledgement. |
| `native_geometry/world_material.rs` | Material plan, owned constant copies, transaction rollback. | Require actual row publication and coherently acquired resources; preserve prior recorded leases on later failure, stop using attempted title epoch writes as a fake receipt. |

Required receipt API shape, to be implemented beside these owners:

```text
begin_instance_operation(parent_cpu_admission, exact operation identity) -> inherited Txn
capture_texture(txn, row_generation, semantic, actual selection) -> {
  existing-owner publication + generation,
  actual image/buffer/view and normalized subresource/range,
  initialized content version + upload/producer dependency,
  backing/view/content leases
}
prepare_row(txn, E/D readiness, initialized constants, ordered resource receipts) -> RowDraft
publish_row(txn, exact RowOwner publication, expected old row, RowDraft) -> RowPublication
publish_aux(txn, row, normalized request, actual existing owner) -> Pending | Created
fulfill_aux(txn, expected request/aux/backing generations) -> Created | Cancelled
retire_row(txn, exact RowPublication) -> CPUFootprintReceipt + NativeRetireRequests
retire_instance(txn, exact mode/publication, actual invocation ticket, Keep|Free shell) -> CPUReceipt
```

A `RowPublication` is a typed **cohort** over existing owners; it is not permission to build a
second texture/resource catalogue. Generations come from those owners' successful publication,
not guest-address hashes, frame epochs, table indices or refcounts. Initialization/decoded byte
visibility, native upload completion and title CPU last use are separate receipts. Unknown shader
read liveness conservatively retains selected leases; an unreflected texture is not absent.

### Lock order and failure/cancellation identities

Acquire parent CPU source admission **before** raw row/map/dictionary publication and before
cache/tag/slab/transient-slot locks. Nested teardown uses inherited admission; never block
reacquiring world from a deleting callback already under a bank/slot lock. Native owner acquire
must be short, callback-free with respect to world, and release internal locks before dropping
resources that can recurse. Tag-lock/backingdrop order and original recursive slot protocol are
specified above. Do not hold a source borrow waiting on a child/batch whose kick requires this
caller to return. The parent scheduling/stream callback contract owns that proof; no universal
mutex or epoch is introduced by this report.

Failure states are distinct:

* Draft creation/reflection/native allocation failure **before** irreversible CPU publication:
  discard only that draft and its newly created native resources. It has no published row receipt.
* Existing cache hit: use the hit's receipt; dispose a losing draft with original CPU cleanup.
  Null negative-result cache entry is not a valid native row.
* Row replacement after old CPU teardown: never roll back to the freed P; publish the prepared
  new receipt in source order. Failed native readiness is explicit, not “resume stock console.”
* Aux creation failure: original helper can append a null hole and advance count. Record that
  CPU footprint without minting a view receipt. Preserve original diagnostics/failure branch.
* Pending cancellation before fulfillment: consume exact request generation, remove all original
  nodes, prevent later publish. Fulfillment already recorded: withdraw exact current view but
  preserve recorded/completion leases. Reused CPU address must not cancel a newer generation.
* Material recording failure: restore only touched uncommitted binding state, invalidate that
  pending recipe and retain successful earlier recordings/uploads. Do not rewind their storage.
* Detached-map enqueue failure, overwrite/drop-before-invoke, invoked failure and actual counted
  CPU retirement are different parent tickets. No-op `000012D0` drop, return from an earlier
  parent, stock age buckets or GPU completion substitutes for the actual CPU acknowledgement.

## 10. Verification and handoff gate

Run in the private worktree:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-world-instance-publication/reproduce.py
py -3.12 docs/engine/native-world-instance-publication/reproduce.py --check
```

Requires the existing Python312 capstone/numpy environment and original ELF. Writes only
`contracts.tsv`, `names.tsv`, `evidence.json` beside the extractor. `--check` compares these
without writing. The collector hashes the original ELF, parses/validates FDE ranges, records
full original bytes/linear decode including missing exports, captures instruction-aligned
operation fingerprints, scans direct E8/E9 edges and the callback RIP cell, validates relocation
cells and hashes the six **exact Git blobs**, not potentially modified working files. The
extractor hash is LF-normalized; ELF and pseudo-C hashes are raw. Original operation fingerprints
are not authorization for overlapping detours or installed-original trampolines.

`names.tsv` is a proposed alias queue only. Two names are instruction sites, not new functions.
Canonical IDA application/save/reopen/export belongs to its single writer; this task did not
perform it. Independent Reviewer-Claude checked the original draft against original ELF; the
corrections (nondeleting slot, standalone owners, placement layout, tag-out fallback, accounting
and lifetime distinctions) were joined here and into the authoritative TSV generator. No second
complete independent pass is claimed. Full-FDE linear decode is not an assertion that embedded table bytes execute or that
all mixed-body numerical recipes have been translated.

**Parent gate:** source identities and the previously missing aux producer/callback/retire path
are now actionable. The native instance/row/tag/range/aux coherent publication adapters,
content-version retention and exact retire integration remain **known engineering work**, not
invented receipts or unknown-source excuses. The parent also still owes its independent
source-domain scheduling/reentrancy and complete mixed numerical recipes. This evidence does
not release those gates and does not authorize a boot. It does not certify every arbitrary game
texture-streaming algorithm or unenumerated constructor class.
