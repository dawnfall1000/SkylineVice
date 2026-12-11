# A3E9C98 / sub_0: original-byte closure

## Observation, not pseudo-C signature inference

Original C90601 bytes `48833d8f96750900` compare **qword[A3E9C98],0**.
C90609 `7431` skips the gated arm when zero. C90613
`e8e8f936ff` is **direct CALL rel32 to VA00000000**. No register or memory
contains a callback target at this instruction. Original VA0..0F is sixteen
`CC` INT3 padding bytes (file offset4000), not a CPU callback body. Treating IDA's `sub_0(args...)`
as a meaningful indirect callback signature invented a prerequisite.

The other C90510 direct VA0 holes are C906C3, C91BF6, C92B71, C92C27,
C92C68 and C93145. All are reachable only through nonzero-A3E9C98 diagnostic
arms; resource2's second such call is nested under the same gate. They spill
and restore live SIMD around a hole. Neither their apparent argument lists nor
pseudo-C double returns constitute a recovered callback ABI/effect contract.

A3E9C98 is a file-backed8-byte zero within both RW PT_LOAD9ECC000..A3ED9E0
and **PT_GNU_RELRO9ECC000..A3ED9E0** (memory extent extends toA3F0000).
`callback-relocations.json` parses BOTH actual original RELA tables, DT_RELA at
E7D14C8 sizeE3A4C8 and DT_JMPREL atE7CD058 size4470. Neither cell nor C90510
instructions receive a relocation, and no relocation publishes the marker
address as an addend. `global-refs.json` records the full executable RIP scan:
no writer to or LEA/address-publication of A3E9C98 was found. Its numerous
references are compares guarding direct VA0 holes across unrelated subsystems.
This is corroborating structural evidence of non-installed diagnostic hooks,
not an assertion that the qword is a light resource pointer.

## Source publication and actual target set

For this pinned unmodified retail ELF:

* Initial publication is **zero**; dynamic loader makes no target publication.
* There is no recovered source writer/address escape to install a target.
* Actual installed target set is **empty**; encoded gated call destination is
  **VA0**, not a callable title function. Do not resolve it as a valid null-named
  function or call address0 to discover behavior.
* Reachability of the alleged callback in the selected original program is
  therefore false, regardless of flags124bit200. The **numerical** bit200 arm
  remains reachable: it selects timecycle scales from L78 and CPU bank flags,
  and the entire arm is retained in the native numerical recipe.

The executable scan is conservative (candidate instruction starts can duplicate
prefixless decodes); no writer result depends on resolving those duplicate
reads. This is static original-image evidence, not an observed runtime capture.
An external debugger/instrumentation system could patch code or RELRO; that is
a different image/environment requiring its own contract and is not a hidden
retail light callback. Nothing here changes the title's qword or source flag.

## CPU input/write/lifetime/effect contract and replacement seam

There is **no installed callback**, hence no callback input consumption, output
writes, resource lifetime or renderer-dependent operation to preserve. Native
code removes the uninstalled diagnostic arms at their immutable-build proof;
it does not force off a dynamic resource gate or add an always-null callback.
If a future build actually installs diagnostics, identify that producer and
its real target before admitting it; don't silently reuse this proof.

The live operation behind flags124bit200 is ordinary CPU numeric code:

1. Load f32L78; XOR sign to form -x; choose sign row by ordered(-x)>x.
2. Load two actual floats from selected timecycle bank+3D0+8*row.
3. If bit0clear, use SSE_MAX(first,second); if bit1set, choose second.
4. SSE_MAX(-x,x) is the amplitude operand. Compute separately scale−1, then
   FMA(scale−1,amplitude,1). Preserve exceptional values/order exactly.
5. Combine that scale with the ordinary/classified radius scale by source MIN,
   multiply L40, and floor radius at0.01; continue actual shape/plane packing.

The exact seam is the **new native numeric function**. This branch's inputs
are `light`, `cpu_thread_flags`, two `TimecycleNumeric` banks and explicit
auxiliary scalar configuration. There is no original C90510 call, renderer TLS,
command buffer, descriptor construction or dummy resource at this seam.
