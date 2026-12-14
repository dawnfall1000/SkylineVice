# A3: which bounds planes the alternate model walk uses

Static map only. Sources: ELF `_decomp/ps5-retail/eboot.elf` (capstone disassembly, VA = file offset − 0x4000), Hex-Rays `target/pseudoc/00/*.c`, Zword. Nothing here was observed live. `TLS-n` means `[fs:0] - n` (decimal as in Hex-Rays; hex shown where the disassembly uses it).

## Answer

1. **The walk has no plane or matrix of its own.** 00316860 and 00309B60 take the transform pair as their own arguments and never read parent `+40h`, member `+58h` or child `+140h/+180h` directly. 003324B0 forwards the caller's pair unchanged. Those fields matter only because an upstream function writes them into the pair first (table below).
2. **Source of the planes.** Every `002EB080 UpdateDrawableTransformsAndLocalClipPlanes` call in the walk has the form `(camera = [TLS-0x20], cur-matrix, prev-matrix)`. It decodes the **current** matrix and composes it with the camera source planes `camera+5C0h..5F0h`. It writes `camera+510h..540h`, which is what the bounds callback reads. Five sites do the same through an inline copy that stores `camera+510h..540h` directly, using a different matrix (see "Matrix per site").
3. **Callback.** `TLS-0x4808` (`[fs:0]-0x12C8`) is the per-geometry bounds callback. The alternate chain (0638A060, 0638B780, 07D14890, 07D12840, 003324B0, 00316860, 00309B60, 0032AF00, 00330B90, 00331EB0) **never writes** `TLS-0x20` or `TLS-0x4808`. A grep of the disassembly of all of them finds no store to either slot. Both slots are whatever the enclosing job entry set. For cascade shadow jobs this is `ClassifyCascadeProxyBounds` 06347B00 (writers: 06345A20 `:389`/`:533`, 06354370 `:734`/`:779`, 0636E880 `:382`/`:434`). It is **not** `002E1F30` unless the job entry chose it. 06347B00 reads the same `[TLS-0x20]+510h..540h` (06347B4B..06347B62), then `TLS-0x11E0..-0x11B0`, then the optional BE86ED0 shadow groups.
4. **Bounds rows.** In 00316860 the callback gets `rdi = geometry+0x18` (callsites 0031A625/0031A642, 0031AB16, 0031B2B6, 0031B354, 0031B697, 0031CB99). Null `TLS-0x4808` or null `geometry+0x18` skips the test and draws. Result 0 skips the geometry, 2 skips the per-mesh checks, 1 keeps them. The callback is therefore consuming the `camera+510h` planes **as last written by 002EB080 for the current pair**.

## Route table (which matrix reaches 002EB080)

| Route | Pair when it reaches 003324B0 / 00309B60 | Evidence |
|---|---|---|
| **A. 07D12840 → 003324B0 → 00316860 / 00309B60** (07D14890 forwards both pointers) | Stack args `[rbp+18h]` (cur) and `[rbp+20h]` (prev) of 07D12840 are copied to locals `rbp-70h` (cur, `v277`) and `rbp-B0h` (prev, `v275`) at 07D1297D..07D129A1. If `child+29Ch & 1` (07D129A9), both locals are **rebuilt from the child**: cur from `child+140h/150h/160h/170h`, prev from `child+180h/190h/1A0h/1B0h` (07D129B7..07D12A9D). The rebuild zeroes W of rows 0..2, wraps the translation X and Y with the retail reciprocal-refine, round and truncate into 32-unit sectors, and packs the sector words into W. Otherwise the parent pair is kept unchanged. | 07D12840 disasm; the call sites at `07D12840` Hex-Rays `:483` and `:592` pass `&v277` (r9) and `&v275` (stack arg15) |
| **B. 003324B0 → 00316860** (packed indices, shifts 0, 3, 6) | 00316860 gets `r8 = cur` (003324B0 `r9`), `r9 = prev` (`[rbp+10h]`): 00332BDE, 00332BE4, 00332C32, 00332C2B, 00332C72, 00332C6B. Calls at 00332C09, 00332C49, 00332C83. | 003324B0 disasm |
| **C. 003324B0 → 00309B60** (bit 15, call at 00332CB8) | 00309B60 gets `rcx = cur`, `r8 = prev` (00332CA1, 00332CA5). 00309B60's `a4`/`a5` are cur/prev. | 003324B0 disasm; 00309B60 Hex-Rays `:769` |
| **D. 003324B0 → 07D11C10 or 0032ACB0** (taken before B/C when `(model+0Ch & 60h) != 0` and TLS-0xE8 nonnull, or the 0032ACB0 case) | Not 00316860. Calls at 003326DB, 00332720, 00332767 and 00332D4B. Not in scope here, but the native code must not treat these as walks. | 003324B0 disasm |
| **E. 0032AF00 → 00330B90 (vtable +130h) → 003324B0** | 00330B90 copies its incoming pair to locals `v107` (cur) and `v105` (prev), then calls `BuildAlternateMemberTransformPair` 00330780 (call at 00330F65), then `DispatchAlternateChildModels(.., &v107, &v105)` at Hex-Rays `:489` | 00330B90 Hex-Rays `:436..:496` |
| **F. 0032AF00 → 00331EB0 → 003324B0** | 0032AF00 builds the pair first (`BuildAlternateMemberTransformPair` call at 0032CA1C with `rsi/r12 = rbp-80h` (cur) and `rdx = rbp-C0h` (prev)), then calls 00331EB0 at 0032CA65. 00331EB0 forwards its pair arguments at Hex-Rays `:240`. | 0032AF00 disasm |
| **G. 0032AF00 → 00309B60 direct** | Calls at 0032D931 (`rcx = rbp-80h`, `r8 = rbp-C0h`), 0032DE82, 0032F55F. The pair is the same `rbp-80h`/`rbp-C0h` locals. | 0032AF00 disasm |

### What fills the 0032AF00 locals

`rbp-80h` (cur, `v794`) and `rbp-C0h` (prev, `v792`) start as copies of 0032AF00's own incoming pair (`[rbp-120h]` cur, `[rbp-F0h]` prev; copies at 0032B5DD..0032B608, 0032BF19..0032BF44, 0032C45B..0032C476, 0032C9C3..0032C9DE). That is the parent pair from 0638B780. 00330780 then replaces it at 0032BF7B, 0032C4AD, 0032CA1C. 00330780 behaviour (r54wide note and Hex-Rays):

- `item+5D` bit 3 set **and** `member+38h == -1`: the incoming pair stays (parent pair).
- Bit 1 set: separate special route (not mapped here).
- Otherwise: current and previous come from `member+58h` as two 48-byte records. A null pointer gives identities. Sector conversion is the known reciprocal-refine, truncate, residual and signed-saturate.

0032CD10..0032CD89 also write these locals inline (the member-at-`+3Ch/4Ch/5Ch` special path). That inline pair is what 00309B60 then sees on the G route.

## Matrix per 002EB080 site (all use `camera = [TLS-0x20]`)

| Site | Matrix passed | Taken when |
|---|---|---|
| 00316860 `0031716A` (Hex-Rays `:2830`/`:4737`) and `0031C78B` | **The pair as received** (`[rsp+68h]`, `[rsp+70h]`), unchanged | Geometry has `+14h != 0` or `+35h & 1` (flagged geometry), or its instance index `+33h` is `>=` the TLS-0xA28 instance count |
| 00316860 `003170B8` (`:4996`) | A **local pair**: the received pair composed with the per-instance matrix `[TLS-0xA38] + index*0x30` (`[rsp+240h]` cur, `[rsp+1E0h]` prev) | Single-geometry walk (`TLS-0x12D4` = geometry index ≠ −1), plain geometry with instance index below the TLS-0xA28 count (`00316CC9`) |
| 00316860 inline stores at `00318738..00318767` and `00318D32` (`camera+510h..540h` written without a call) | Same composite (received pair × instance matrix), recomputed in place, also rewriting `camera+0..30h`, `+100h..130h`, `+240h..270h`, `+340h..370h`, `+470h`, `+480h` | All-geometry walk (`TLS-0x12D4` = −1), plain geometry in range |
| 00309B60 `0030A5AE` (local `[rsp+280h]`, `[rsp+220h]`), `0030A65F` and `00312293` (received `[rsp+90h]`, `[rsp+98h]`), inline stores at `0030BD73`, `0030CF99`, `0030D58B` | Same split as 00316860 | Same conditions |

So there are only two matrix sources: the received current matrix, or received current × the per-instance matrix from `TLS-0xA38`. The latter exists only when `TLS-0xA28` (count) and `TLS-0xA38` (array) are populated. Whether they are populated for the alternate jobs is not shown statically.

## What the native caster must pass

The ordinary route builds the planes from `proxy+40h` (`depth_transform::model_planes(mem, camera, proxy)`, which decodes `proxy+40h` and calls `local_planes`). The alternate route does not use `proxy+40h` at all. Supplying proxy planes there would be wrong.

For every route above, compute the classifier planes once per selected range as `local_planes(mem, camera, decode(M))`, where `M` is the **64-byte current matrix at the point of 003324B0's entry**, and `camera` is the cascade camera (the same one the ordinary route passes, `[TLS-0x20]`, source planes `+5C0h..5F0h`). Do not write the shared `camera+510h`. `model_planes` currently takes a proxy address; it needs a variant that takes the matrix bytes (or an address) instead of reading `proxy+0x40`. `002EB080` itself re-decodes `M`, so pass the raw pair matrix, not an already-decoded one.

| Route | `M` (current matrix) |
|---|---|
| A, child `+29Ch & 1` clear | The incoming parent current matrix of 07D14890 (parent `+40h` / `+150h` / raw `+80h` / `0634FF60`-decoded, as already mapped in world62.md "Alternate transforms"). Unchanged by 07D12840. |
| A, child `+29Ch & 1` set | The matrix rebuilt from child `+140h..170h` (07D129B7..07D12A37), **not** the parent. The previous matrix is rebuilt from `+180h..1B0h`. |
| B and C (from A) | Same `M` as route A; 003324B0 does not change it. |
| E, F, G (0032AF00 member) | The pair after 00330780: `member+58h` current record (ordinary), the parent pair when `item+5D` bit 3 and `member+38h == -1`, or the special-route pair. Use the rebuilt local, not the parent, once 00330780 ran. |
| Any route with an instance array | Compose `M` with the `TLS-0xA38` matrix for that geometry's `+33h` index (use `carried_planes`-style composition, `carried_transform::composed`), only if `TLS-0xA28` > index and the geometry is plain (`+14h == 0`, `+35h & 1 == 0`). Otherwise keep `M`. |

The previous matrix does not affect the planes. It is only carried to the draw.

The bounds callback itself must be the one the job entry installed, which for cascade shadow work is `ClassifyCascadeProxyBounds` (06347B00), not `002E1F30`. Use the existing `caster_bounds::classify(m, obj, &planes, bounds)` shadow branch already used when `shadow` is true in `caster_ordinary.rs` (line ~414). The geometry bounds row is read from `geometry+0x18`, using the same `corners(m, base, i)` as the ordinary path. A null `+0x18` or a null callback means "draw without a test".

## Limits

- Static only. No live trace shows `TLS-0x4808` or `TLS-0x20` during an alternate proxy; the claim that they equal the job-entry values rests on there being no store to either slot in the whole alternate chain.
- The mapping of the three Hex-Rays `UpdateDrawableTransformsAndLocalClipPlanes` lines (`:2830`, `:4737`, `:4996`) to the addresses 0031716A, 0031C78B and 003170B8 is by operand shape (`[rsp+68h]/[rsp+70h]` direct versus `[rsp+240h]/[rsp+1E0h]` local), not by a verified address-to-line table. The 0031716A/0031C78B order is unproven.
- Contents of `TLS-0xA38` / `TLS-0xA28` for the alternate jobs, and the special route of 00330780 (`item+5D` bit 1), were not mapped.
- 07D11C10 and 0032ACB0 (route D) were not followed. If they reach a different walk, this document does not cover it.
