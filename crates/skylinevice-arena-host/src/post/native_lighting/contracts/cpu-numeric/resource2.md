# Resource2: selected scene-slot identity, not sampled-image shorthand

## Exact source selection (original C913F8–C914D9, C92CBC–C92DB1)

The pure native `select_resource2_slot` in api.rs implements this order:

```
if !(BE77800 & 1) OR BE779F8 == null:
    absent
P = BE779F8->qword[+8]                 // published slot-array
if P[0] == null:
    absent                           // authoritative even if another slot exists
selected = P[0]                      // slot Base
if C167119 != 0 OR (C16711A & 1) != 0:
    switch (L.flags124 & 0x180):
        0x100: selected = P[1]        // Profile100
        0x080: selected = P[2]        // Profile80
        otherwise: keep P[0]
if signed(BE779F0) > 0:
    scheduler_field = ((cpu_flags & 6) != 0 OR (cpu_flags & 0x20) != 0) ? +5C : +58
    b = i32[E6B6F90 + scheduler_field]
    for i in [0,BE779F0):
        if u64[BE77810+16*i+8] == L.u64@340
           AND u32[BE77810+16*i+4*b] != 0:
            selected = P[3+i]        // LightOverride(i)
            // DO NOT BREAK: last match wins
```

This describes CPU *selection*, not native resources synthesized from heap
indices. `api.rs` takes coherent scene/base-present facts, the two real scheduler
buffer indices, complete override rows, CPU flags and profile bytes. Its rows
are 16bytes `{active[2]:u32, key:u64}`. A noncanonical buffer index is a native
bounds/source error, not permission to change banks. In the actual title the
indices select the two buffering lanes. The override loop runs independently
of the profile1/2 choice and can replace it. A selected missing profile/override
slot is **not absent**; the original would dereference it and native preparation
must report the missing owner/readiness rather than silently choose base.

The numeric kernel only needs the original XMM1.y which is copied by
MOVSHDUP at C913FF, and the XMM11 spill C91418. `make_recipe.py` preserves those
at the new native seam and skips only source descriptor extraction. The full
selection above is performed separately and its result is retained in the
LightResources sidecar. +60's scalar uses its own float comparisons at C914DE,
C914F0 and cold C92A38; no resource presence bit affects it.

## Domain classification and why the actual producer is not a texture

After selecting each auxiliary record, original C90510 reads its qword+18 and
classifies the address:

* T32 when `baseT32 <= descriptor <= baseT32 + u32(countT32<<5)` **inclusive**;
  use unsigned `(descriptor-baseT32)>>5`.
* Otherwise16-byte domain; use unsigned `(descriptor-base16)>>4`.
* Finally mask the resulting console ordinal to24bits before mixing scalar.

That classification is **not** evidence that the resource is an image, nor a
native descriptor-table ordinal. It must not be copied into native API data.
For source diagnostics, preserve the original inclusive comparison and u32
shift overflow; native identity resolution uses the owner publication instead.
A native sampled/T32 resource must carry an actual sampled-view owner/range;
a16-byte resource must carry its actual typed buffer/acceleration owner. They
are not interchangeable just because bounded shader readers don't read +60.

The only actual BE779F8 publisher in the original executable scan is C642F410:

1. `0642EF70`, original C642F400/C642F410: calls AllocateRtSceneRecord and
   publishes the returned scene record to BE779F8. Slot count is
   `32*u8(C167119)+1`; its per-slot counts are populated by original CPU source
   bitfields. `03D318E0 -> 03D319C0` allocates/zeros the qword slot vector and
   per-slot size arrays (scene+8 points at the vector).
2. `014A2AA0`, **ProvisionAccelerationBucketStorage**, runs from C6439380
   after source scene/build records are collected. It computes per-slot storage
   sizes, allocates aligned backing, then C14A2C8E calls `0148C4D0` and stores
   the returned auxiliary into `[scene.slot_array+8*i]`. Source assembly is
   `014A2AA0-014A2D1C.asm`.
3. `0148C4D0`, source bytes in `0148C4D0-0148C52F.asm`, allocates32bytes,
   writes record flag0x2C4 and its historical vtable, calls `0011FFF0` to pop a
   **legacy16-byte** slot, stores that slot pointer at aux+18, then writes
   **the acceleration backing pointer** into its first qword and0 into its
   second. This is not a sampled-image descriptor. `0011FFF0` addresses the
  16-byte buffer pool E3BEC80, not T32.
4. Thus the original producer closed here publishes16-byte **acceleration-
   pointer** auxiliaries for base, profile and override slots. The T32 branch
   in this generic reader is kept as a distinct owner/type possibility; it does
   not justify inventing a sampled BE779F8 producer. With this actual pinned
   producer, `AccelerationPointer16` is the appropriate native variant.

Native resolution is `(scene identity, scene publication, semantic slot)` ->
retained native AS/bucket generation (or a separately source-proven T32 view),
never `(descriptor-base)>>shift`. If an existing native scene API has named
Base/Profile100/Profile80/LightOverride rows, use them; don't create another
registry keyed by console indices. The CPU worker does not reimplement or
invoke the console provisioner, AGC sizes, encoded BVH or pointer descriptors.
Native RT remains owned by the integration/RT service.

## Override publication and lifetime

* `01990E00` resets current-buffer active dwords/key rows each producer phase;
  C19922A0 establishes override capacity30 when the corresponding source mode
  requests it. `063E65E4` resets the count on lifecycle teardown/rebuild.
* `06438B50` builds selected per-light rows from source collection and keyL340
  (the update-side light array), then C6438FE3 onward publishes the active dword
  for the selected buffer and key qword into16-byte BE77810 rows. Attached
  `06438F90-06439030.asm` proves distinct u32 and u64 stores and16-byte stepping;
  don't memcpy a pseudo-C stack size or use sorted ordinal as row identity.
* `064DAA70` teardown clears BE779F8 at C64E3544 after its resource teardown
  work. The original source scan finds no other writer than publication and
  clear. This card does not execute teardown or retain a pointer after it.
* Snapshot rows/count and scene/base identity in the existing producer interval.
  Resolve and retain the actual selected generation before releasing that
  interval; copying the CPU vector alone doesn't retain the original array or
  native backing. Keep native AS build readiness/completion plus resource leases
  through every selected or escaped GPU reader, including later frame consumers.
  CPU history commit and override-bank flip are not GPU retirement.

`resource2` is allowed to be None only on the original presence gate. A selected
native owner that is not yet built/ready is a preparation error/dependency,
never a changed source gate. This is fully specified input plumbing for the CPU
worker/integrator, not a request for them to investigate BE779F8.
