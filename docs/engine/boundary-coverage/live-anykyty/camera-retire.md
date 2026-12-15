# Shared buffer retirement at 0330C590

The canonical name is `ReleaseCameraConstantResourceRecordBacking`. Typed grids,
structured buffers and seeded uniforms share this nondeleting cleanup. In
City19, 79 of its 81 direct boundary sites remained uncovered. Calls at
`0633A1FE` and `064DE7F4` already had individual cuts. The separate vtable
reference at `0A3DB2B0[0]` does not add a direct site.

## What executes in City19

The baseline and staged PE hashes start with `f0936493384d705d` and
`969d58cb582633a5` respectively. Read PE RVAs at ELF VA + `10000` hex.
The entry changed from `488d0519ed0c07` to `e92fa6d80c9090`. The branch at
`0330C5BA` and unwind at `0330C5EE` still match the ELF.

1. The arena enables `install_seeded_uniform`. Its RETIRE thunk calls
   `skylinevice_stage3_seeded_uniform(image, record, 1, spill, rbp)`.
   Success always returns STOCK. The host drops the seeded lease outside
   the lock. For an unknown record outside the seeded owner addresses it
   retires a grid lease, including a prior passed through `025D594E`.
   Errors reject. On success the thunk relocates the LEA and resumes at
   `0330C597`, storing vptr `0A3DB2B0`. The seeded kind builder clears
   ownership mask 4 and the seeded backing is null. Native grid creators
   also clear mask 4 before publishing the CPU pointer.
2. Null storage at record +18h (`0330C5A1`) or ownership mask 4 clear in
   the word at +10h (`0330C5AE`) jumps directly to `002F2630`.
3. Otherwise `0330C5BA` computes storage minus [0E3BED90]. An unsigned
   offset below [0E3BEDA8] goes to `0330C5F9`. The quotient by the dword
   [0E3BEDA4] indexes 80-byte records at [0E3BED98]. The decrement at
   `0330C61A` leaves a nonzero count alone after decrement. On zero,
   [slot+40h] supplies the context and is cleared. The slot is appended
   through [context+12180h], the new tail points to slot+38h, and the
   count at context+12188h increments. These are command-ring writes.
4. Outside that range, mask 2 set selects [0E7911B0], clear selects
   [0E7911C0]. The indirect allocator call at `0330C5E8` uses vtable
   offset 10h with storage in RSI. RBX saves the object only on this arm.
   The concrete allocator target depends on runtime state.
5. Both owned paths unwind at `0330C5EE` and tail-jump at `0330C5F4` to
   `002F2630`. Its staged entry `e98342d00f90` reaches the texfamily free
   hook, selector 1. `startup_lifetime::retire_object` removes count,
   post-shell grid and ambient registrations, purges pending first-init
   work for resolved backings, and retires the backing before stock
   continuation. This hook runs too late to prevent the ring writes.

## Storage split after City19

Selector 11 uses the existing texfamily console storage bridge at
`0330C5BA`, after the ownership gate. The thunk moves RDI to RCX
(`4889f9`) before loading the image. It replays `4889f0482b05cc270b0b`
with RIP relocation (6, 10) for stock bucket frees, refuses console pool
or missing allocator access, and skips native frees through `0330C5EE`
(`4883c4085b5de93760fefc`).
Jumping straight to the tail would strand the frame. The earlier lease
removal means a native probe here cannot replace the creator's flag contract.
Require both the storage cut and `002F2630`, plus the intact unwind.
Entry replay alone proves neither isolation nor GPU completion. Verify
the producer's last consumer, in-flight references and retirement separately.

Static evidence comes from PS5 retail ELF `8864ed044f9348e2…` at file
offset `03310590` through `03310647`, canonical comments and City19 PE
bytes. Zword revision 105 graph `9936f1b86b80689fd88ed20f69f9f36bc22afc6b6b2c4d58ea0d261c0ff9b286`
and decompilation `713696480c8f17789b7bf0ca658e0ebc8b85bf49628d044afa7754199a8ca3a4`
are partial. The branch map follows original instructions through the
tail jumps. No runtime execution of either owned arm is claimed.
