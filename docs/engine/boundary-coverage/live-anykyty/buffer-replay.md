# Keyed transient buffer replay on PS5 1.00

## City169 water objects

The final computed buffer key is in the water view itself. The descending initializer loop at 45h reaches 0A3EBC40 without crossing a sentinel. Its entry 06486730 constructs 0BF68FF0 through 040D2DD0, which writes 00430042 at +F0. The direct store at 0648960C writes the same interval on 0BF69340. The two calls at 0650DA4B and 0650DA71 supply these objects. The load at 062C79ED preserves the key in R12 until 062C7AAC. The [paired-image test](../../../../tools/census/test_water_buffer_key.py) checks initialization and forwarding. This is static evidence for the pinned title, not a general claim for arbitrary object inputs or a GPU completion result.

## City168 stack keys

The [C08 graph test](../../../../tools/census/test_denoising_keys.py) checks initialization and use of the five stack columns on both images. RBX is the aligned stack base. The first loop advances R13 through 0, 8 and 16 bytes, using columns 200h, 100h, 1C0h and 120h for five calls. The second loop advances R15 through the same offsets in column 140h, with the key spilled at 063289F2 to RBX+20h and reloaded on the selected branches. Every indexed low dword is nonzero. The twelve additional direct sites include these eleven calls and the lighting key saved to RBX+10h at 041FE6E3 and reloaded at 041FE883 for 041FE8A3. Both paths preserve the spill, including the staged grid and raw view redirects. Water 062C7AAC remains open because its key resides in an object initialized separately.

## City167 forwarded keys

Five more calls have nonzero keys in the pinned direct call graph. Lifetime now covers 1,593 of 1,612 sites. The executable pair remains fixed and both caller windows and shared routes must match. These are static isolation results. They establish neither runtime selection nor successful Vulkan work.

* Water helper 0386E620 receives ESI equal to 0042003F or 00430042 at the three calls and tail jump from 0386E5A0. RSI reaches 0386E670. R14 preserves it for 0386E6C9 when the second count is nonzero.
* Hair helper 040B98F0 receives ECX equal to 003D or 0020 at 040B98D4, 0647E376 and 0647E963. Both installed extent wrappers preserve arguments on replay. The first key at 040B9A21 uses R8D shifted by 16 and ECX. The second uses saved R9D and saved ECX at 040B9AEF before reloading R13 for 040B9BD7. The zero flag arm returns before these calls. Neither helper had an additional RIP address reference or absolute pointer in the checked images.
* Tiled lighting at 041FE603 clears R15D and 041FE633 sets its low byte from equality. Both staged wrappers preserve R15. The LEA at 041FE6C5 selects 004F0046 or 004F004F for 041FE703. The later memory reload at 041FE883 remains open.

Thirteen dynamic keys still need proof or native coverage of the zero-key path. The other six lifetime edges are two Scaleform materialization calls, two legacy AA calls, camera and destruction. The 289 census tests include mutations of the forwarded-key arguments, replay thunks and shared owner.

## City164 static proof

**84 of the 102 previously open direct calls are covered.** This supersedes
the City19 assessment below. The [keyed buffer census](../../../../tools/census/keyed_buffer.py)
checks each call to `0386BC10` in the reachable direct control-flow graphs
of both the original converted image and the staged image. At each of the
84 sites, a unique straight-line predecessor chain carries a nonzero
literal in EDI from the key assignment to the call. These sites bypass
both the zero-key route through `025D58D0` and the exempt caller arms.
The six earlier redirects remain a separate group among the 108 calls.

The keyed entry now detours to PE RVA `100B5319`. For a new backing the
registry entry `01BCB3A0` detours to PE RVA `10003F54`. For a prior
backing with mask 4 set, `0386BC5A` now detours to PE RVA `1000998F`.
The thunk calls `skylinevice_prim_texfamily_free` at PE RVA `10009A6A`
with selector 12. It can skip release and rejoin at `0386BDA3`, replay
the displaced instructions and resume at `0386BC61`, or stop at `UD2`.
`KeyedBufferPrior` forces `native=false`, so a recognized guest bucket
can replay its allocator release. Pool storage or a missing allocator
causes refusal.

**18 dynamic-key sites remain open.** A zero key can still reach the
allocator virtual call at `025D5B71`. This proof covers static routing
only. It does not establish runtime selection, successful publication
or a Vulkan lease for any backing.

---

## City19 historical assessment

City19 installs the entry hook for `CreateKeyedTransientBuffer` at
`0386BC10`. **Keep the 102 remaining edges open.** The thunk still runs
the original body before publication. In particular, a prior record can
release legacy storage before Rust sees the result. The
[Run5 final dispatcher inventory](run5final-uncovered-entries.tsv) lists
zero observations of this entry. This is a static map.

## Installed paths

The original ELF and converted baseline agree throughout
`0386BC10..0386C051`. In City19 only the first eight bytes differ.
The [installer](../../../../tools/title-startup/installers/prim/attach_ps5_prim_keyedtarget.py)
replaces `554889e541574156` with `e92f6c830c909090`. At PE RVA
`100B2844` the thunk calls the host export through the IAT at instruction
`100B2926`. Result zero selects the replay ending at `100B2AB0`, one
restores spill RAX and returns at `100B29F1`, larger values reject.
The callable trampoline ends at `100B2ABD`. Both jumps resume at
PE RVA `0387BC18` (ELF `0386BC18`).

Of 108 inventoried direct calls, the six already redirected sites are
`0386EB9B/EC02/EC6B/ECDA` and `0387155E/159D`. Their return words
match all six `BUFFER_ARM_RETURNS` exemptions. The other 102 calls still
have their original five bytes. A linear scan from each caller to its site
found 84 nonzero immediate key setups and 18 register, memory or computed
setups. The last prior-argument setup used 86 RIP-relative pushes, 12
other memory pushes and four register pushes or stores. These counts
describe local instructions, without proving dominance or runtime values.

The [Rust entry bridge](../../../../crates/sv-prim/src/startup_prim_keyedtarget.rs)
replays host, exempt and zero-key calls. Every other title buffer call
invokes the trampoline with the original key, count, stride, format,
usage, override and stack prior. It then tries to publish a non-null
backing. Publication errors are reported and the guest receives the
original backing anyway. Entry detour presence cannot establish that the
backing has a Vulkan lease.

## Branches and outstanding storage work

* **Zero key.** `0386BC34` jumps to `0386BC9A`. The call at
  `0386BCBD` passes count, stride, kind 1, null source, usage, mode 0,
  override, format and prior to `025D58D0`. It returns at `0386BCC2`
  and jumps to the epilogue at `0386BFD5`. City19 detours both
  `025D58D0` and `025D5B20`. The
  [grid owner](../../../../crates/skylinevice-arena-host/src/prim/startup_prim_grid_roots.rs)
  admits by arguments, including prior retirement. Its native extent is
  1 byte through 64 MiB, computed as count times the low 12 stride
  bits. Zero, wrapped and over-budget extents can replay. The post-shell
  store has no dedicated rule for `0386BCC2`. A zero 32-bit product
  follows the stock null path at `025D5BB0`, while a nonzero replay
  can reach the unchanged allocator virtual call at `025D5B71`. The
  success path sets mask 4 at root +0x10. The null source skips the copy.
* **New keyed backing.** `0386BC43` jumps to `0386BCCB` for null
  prior. `0386BCEB` calls the TLS allocator for 0x40 bytes, or 0x60
  with usage mask 8. The latter embeds an auxiliary view at +0x40.
  `0386BD64` calls `01BCB3A0(backing,1,1,usage|0x80,0)`. This entry
  is detoured, but [the state owner](../../../../crates/sv-prim/src/startup_prim_texfamily.rs)
  returns stock for null backing or a published freelist at `0E3B51E0`.
  Otherwise it supplies the native state block. Preserve the title's
  registry and state initialization on replay.
* **Existing keyed backing.** `0386BC51` tests prior +0x10 mask 4.
  Clear goes straight to `0386BDA3`. Set loads the storage pointer at
  +0x18. If unsigned pointer minus `0E3BED90` is below `0E3BEDA8`,
  `0386BFF6` divides by segment size `0E3BEDA4`, indexes 80-byte
  entries at `0E3BED98` and decrements +0x20. At zero it clears +0x40,
  links the segment to the owner's list through +0x12180 and increments
  +0x12188. Outside that range, null skips release. Mask 2 selects
  `0E7911B0` when set and `0E7911C0` otherwise. `0386BD8F` calls
  allocator vtable +0x10. Neither release branch is cut.

The narrow storage handoff is `0386BC5A` (`498b73184889f0`), after
the title's mask check. Rejoin `0386BDA3` (`b800f0ffff23430c`) with
RBX and R11 holding prior, R8D count, R12D augmented usage, R13D stride,
R14D key and CL/R9B format choices. Prove the old allocation's owner
and preserve its last use before replacing release. A non-null prior
alone cannot distinguish native placement from legacy storage. In
particular, skipping release for unrecognized prior storage would lose
the segment reference or the allocator callback.

## Publication, placement and consumers

At `0386BDA3` stock writes count +8, masked stride +0x0C, augmented
usage +0x0E and the selected six-bit format at +0x10 bits 7–12.
Override 0xFF selects CL. The tag-2 link at +0x30 is updated on reuse
or inserted from `0E3D1F00` on first creation. The key halves give
first and last pass. `0386BED6` checks the optional view at +0x28 and
updates or inserts its range in `0E3D1F08`. Keep both list operations.

`publish_buffer` validates the planner node and fields, checks 32-bit
byte size and stores a generation plus a shared lease under (image,
backing). A prior absent from this registry cannot be republished here.
City19 redirects `0852FEF2` to PE RVA `10040F90`. The
[row 252 placement owner](../../../../crates/skylinevice-arena-host/src/sched/startup_row252_placement.rs)
chooses `PreboundBuffer` when the lease exists, checks ID, first and last
pass, stride, format, byte count and absence of trailing metadata, then
retains the same buffer and lease. Otherwise the guest row enters the
ordinary placement path. Successful placement rejoins `08530BC3`.

For water, `0386C8DF` calls this factory with key `00670067`, and
`0386C911` calls the detoured raw-view entry `0135DB40`. The
[patch texel consumer](../../../../crates/skylinevice-arena-host/src/sched/native_mainview/water_patch_texels.rs)
checks interval, root, handle, size, stride, format, texel usages and
alias generation against the lease. The
[unlink callback](../../../../crates/skylinevice-arena-host/src/post/startup_transient_transition.rs)
removes the registry owner. Other lease holders can still retain the
allocation. Actual submission, completion and final release need live
evidence.

## Reproduction pins

* PS5 ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`
* City19 staged SHA-256 `969d58cb582633a51c286642e9ffda438bcf215149542bb60f24e9fef617f9b3`, PE bias `10000`
* Zword revision 105, graph `901a9593451b5a054a2aa9d22fc62c756d7c3a18ca1c1e3b7c5da9ce3dd8665b`,
  decompilation `8da8b6d444dc31e6d16e11adf38e4c085e8909285c19c9108a22965f64418e61`.
  Partial analysis. Checked the five unmodeled vector operations in the
  ELF directly. `0386BCFF/BD03/BD08` zero the record body and
  `0386BF75/BF9F` copy 16 bytes from `09AB0C60` to the new view node +0x18.
