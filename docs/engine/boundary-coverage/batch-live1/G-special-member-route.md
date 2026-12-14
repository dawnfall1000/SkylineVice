# Brief G: 0032AF00 special member route (item+5Dh bit 1) and vtable +130h methods 037B1660 / 037B0A20

Static map only; no code changed. Sources: Hex-Rays `target/pseudoc/00/0032AF00.c` (special branch from line 1571), `03/037B1660.c`, `03/037B0A20.c`, `03/037492A0.c`, `00/00330780.c`, `00/003324B0.c`, `00/00309B60.c`, `00/00316860.c`, `00/003292E0.c`, `00/00300380.c`; live log `target/ps5-kyty-live1d.log.err` (`0032B052`, line 13999+); native port in worktree `G:/sv-wt/integ` (branch `integ/live1`). "Observed" = in the live1d log; everything else is static from the pseudo-C and not yet booted.

## 0. Result in four lines

1. **+90h is an instance count, not a member count.** `Selection::Special { count }` reads it correctly as a u32 but its meaning is "number of 128-byte instance records at item+88h". The same dword is passed as the final stack argument of 003324B0 (`a19`) and ends as the instance-count argument of `DrawModelGeometryRanges` / `DrawInstancedDrawableModels` / `DrawDrawableLodGeometryRanges`.
2. **The special route is the ordinary member route with the item as its own member.** Drawable, state and lane use the same primitives as the ordinary port (`caster_resident::select`, `caster_bias::adjusted`, predicate at vtable +120h, `Batch::select`). The transform pair is the incoming pair, unchanged. The one new data source is the item's instance buffer (item+88h/+90h, 128 B per instance) plus, for 037B1660, a list of per-entry 24-byte structured buffers at item+190h.
3. **037B1660** loops `item+18Ch` entries (24 B each at `*(item+190h)`), one draw per entry with that entry's count. **037B0A20** does exactly one draw with count = `item+90h`.
4. The draw callee is the same `DispatchAlternateChildModels` 003324B0 with lane FFFFh as for ordinary members. With `item+5D & 2` it reaches the instanced forms of 00309B60 (lane FFFFh path) instead of the ordinary model walk. Nothing in the existing `Draw`/`AlternateSpan` carries an instance count or an instance buffer, which is the main new piece.

## 1. The 0032AF00 split (0032B052)

Reached when `item+5D & 2 != 0` (`caster_members::selected`). Hex-Rays `0032AF00.c:1571`:

```
if (*(u32*)(item+0x90) == 0) {      // 0032B052
    // no predicate, no draw, no transform, no upload.
    // falls into the common epilogue (LABEL_189 / 200 / 201):
    //   if C62C178[TLS-1016 + TLS-324] != 0: TLS-2760 = 0
    //   if C62C150[...] != 0:               TLS-2640 = saved v697
    return;
}
m = *(void**)(*(u64*)item + 0x130);
if (m == 037B1660) { inline body, see 2 }       // 0032B073 compares, body inlined
else if (m == 037B0A20) { sub_37B0A20 body }    // 0032B091 compares
else if (m == 03890E20) { third known body }    // same shape, not seen live
else m(item, ctx, desc, pairA, pairB, 0);       // unknown: generic virtual call
```

Arguments in all bodies: `item` (a1), `ctx` (renderer parent = `obj`, ctx+0B07h is the byte `child_block`/`select` already read), `desc` (job descriptor; `*desc` is the job kind, `desc[6]` the view byte, `desc[9]` the -1 test), `pairA`, `pairB` (the 64-byte matrix pairs received from the caller, `v751`/`v768`), index = 0.

Native: the zero-count case should be a **named no-op** (the epilogue stores are already the common tail), not a `Step::Pending`. The `count` read stays; rename the field `instances`.

The inlined 037B1660 in 0032AF00 is a profile-guided specialisation. The out-of-line `037B1660.c` is the same logic and its only data ref is 0032B073, so 0032AF00 never calls it. Treat the inline copy as authoritative for observed behaviour and the out-of-line copy as a cross-check. Where they differ I note it (section 2.5).

## 2. 037B1660 (observed: item 114f166a90, `+90h = 1`, ptr18 10868ebd000, ptr70 10167c3768)

### 2.1 Gate and selection

1. `item+5D & 2 == 0` returns 0 (already false here: we came through the special split).
2. State/lane/drawable choice. Fields: `+3Ch` u8 (must be 1), `+40h` u8 lane, slots `+18h/+30h` (primary pointer / handle), `+20h/+34h` (secondary), `+28h/+38h` (tertiary). The result is `(drawable v17, lane v125, state v31)`. It is the same rule as `caster_resident::select`:
   - primary = `+18h` if `+3Ch == 1`, handle `+30h & 3FFFFFh != 3FFFFFh` and resident, else 0.
   - `primary == 0 || tertiary(+28h) == primary` -> state 3.
   - else `secondary(+20h) == primary` -> state `1 + (lane == 1)`.
   - else if `ctx+0B07 & 40h` -> drawable = secondary, state 1, lane 0.
   - else state 0.
   - Resident test: `idx = (dword_E7925A0 + handle) & FFFFFFFh`; idx == FFFFFFFh tests `*(*(owner+30344)+1067336) & 4000h`, otherwise bit `(idx/503)` of the dword array at `owner + 160*(idx%503) + 104`. `resident_type_one` in the port is this predicate; 037B11D0 is the same test as a function.
3. Bias (the `qword_C62C498` block, same as ordinary 0032B7E7). Run only when `C62C498 != 0`, kind gate holds and `ctx+82Ch != 0`. Then `adjusted = C62C498 + state` and: `<=0` -> `sub_22C39B0(item)` (primary if `+3Ch==1` and resident, else 0; lane 0); `1..2` -> `+20h/+34h`, lane `adjusted == 2`, resident via 037B11D0; `>=3` -> `+28h/+38h`, lane 0, no resident = return 0. This equals `caster_bias::adjusted`. **Domain differs from `child_block`:**
   - The kind gate is `kind-21 < 8` (21..28) or `kind in {48, 84, 85}`. Other kinds skip bias.
   - Threshold: kinds 22..28, 48, 85 read `CascadeShadowSceneState[3288*(bank parity ^ (TLS-F0 & 6 != 0)) + 5DF0h + 4*(clamp(kind, 23, 26) - 23)]` (what `child_block` reads for jobs 23..26). Kinds 21 and 84 take a different value: `xmm0 = f(ctx+820h .. , BED2240[TLS-324])` via `sub_330650`. Not mapped.
   - The comparison with `A919AF0 ? 9C7D078 : 0` and the result is the same as `child_block == 0xa8`.
   - Port: `child_block` asserts `23..=26` and would error on kinds 22, 27, 28, 48, 85 and 21, 84. A `bias_threshold(kind)` generalisation is needed. Observed live kinds: 23..26 only (item is drawn from slot=2 list d), so the live case is already covered.
4. `drawable == 0` -> return 0.

### 2.2 Predicate and transform pair

5. `lane (signed byte) >= 0`, else return 0. Port: `lane < 128` exists in `member_route`.
6. Predicate `vtable(item)+120h` called as `(item, 0)`. A zero return ends the draw. Port: `route.predicate` (07D1B230 / 07D15DC0, brief F1). Only 07D1B230 and 07D15DC0 are accepted today. Both ignore the second argument. 07D15DC0 returns 0 when `(+5D & 0Ah) == 0Ah` and `+78h == null || +90h == 0`, so a bit-1 item with bit 3 also set needs `+78h` and `+90h` nonzero.
7. `BuildAlternateMemberTransformPair(item, &outA, &outB, index 0)` (00330780). The caller first copies `pairA`/`pairB` into the two out buffers, so the out buffers equal the incoming pair unless the function overwrites them.
   - If `item+5D & 8` and `*(*(item+70h)+8+8*idx)+38h == -1` the whole function returns (nothing uploaded).
   - **Bit 1 set (this route):** the function does **not** read `member+58h`. If `+90h != 0`, index == 0, `item+88h != 0` and `qword_E383EA0 != 0` it publishes `TLS-4352 = item+88h`, `TLS-4344 = (u32)+90h << 7` (128 B per instance), `TLS-4336 = 0`, and (if `word_E383E9E != 0`) records a command packet `{ptr, count & 1FFFFFFh, opcode 20996}` through that slot. The out pair stays the incoming pair.
   - Consumers of `TLS-4352/-4344`: `DrawMeshletFallbackTier_300380` (`00300380.c:236,381`: requires `TLS-4344 >= count << 7`) and `DrawRetailRenderListByPass` (`002FC2C0.c:403`). The per-instance 128 B layout is **not decoded** (two 64-byte matrices, current and previous, is the likely reading; unconfirmed).
   - Native: `Batch::select(...)` already carries the incoming pair when `batch.flags & 8 != 0 && member+0x38 == u32::MAX`; for this route **always** keep the incoming pair and do **not** call `with_pair(ordinary_member_pair_planes)`. The `+38h == -1` skip needs the member list at `+70h` and index 0 (observed non-null).

### 2.3 The entries loop (037B1660 only)

8. `n = *(u32*)(item+18Ch)`, `entries = *(u64*)(item+190h)`. `n == 0` returns 0 (nothing drawn, no error). Entry layout (24 B):

   | off | meaning |
   |---|---|
   | +0 | pointer to a CPU structured buffer of 24-byte records, count at +12 |
   | +8 | u8 view/technique byte, written to `ctx+74268` for the draw |
   | +12 | u32 count: **the instance count passed to the draw** (not `item+90h`) |
   | +16, +17 | u8 filter / force-recheck flags |

   Common values: `byte(+8)` is compared with `qword_C58F290[1700 + ...]` when `BYTE4(C58F290[1707 + ...]) == 1` (pass scope table indexed by TLS-324 and TLS-1016). A mismatch skips that entry (LABEL_721 inline, LABEL_112 out of line).
9. Per entry the drawable is re-chosen when `(ctx+2822 & 100h) == 0 && n >= 2 && !(entry+16 == ((ctx+2822 & 40h) != 0) && entry+17 != 1)`: candidate = tertiary(+28h/+38h) if resident; if it equals the current drawable keep (state unchanged); else candidate2 = secondary (+20h/+34h) if resident; `drawable = candidate2`, `state = (lane == 0) & (current == candidate2)`; a 0 candidate keeps the previous drawable and state. The drawable is reset for the next entry. Otherwise the choice from 2.1 is used for every entry.
10. Per entry (inline `0032AF00.c:2060..2110`, out-of-line `037B1660.c:690..`):
    - If `word_C62C1AA != 0` and `entry+0 != 0`: `BindRetailCpuStructuredBuffer(slot word_C62C1AA, entry+0, 24 * entry+12, 24)` and `TLS-4332 = 5FFFFFEh+2 | ((ptr - RendererLegacyStorageBaseInput) >> 4) & FFFFFFh` (`TLS-4496 &= ~1`, `TLS-4289 = 1`). After the draw `TLS-4332 = 0` when the slot is still bound.
    - Unless the kind is 21..28 / 48 / 84 / 85 (`v752 / v124` true), `ctx+74268 := entry+8` with dirty bit 19 of `ctx+74672` recomputed, and restored after the draw.
    - Draw: section 4.

### 2.4 Return value

OR of all per-entry dispatch results (low bit). 0032AF00 ignores it, so it only matters to the pending-diagnostic accounting.

### 2.5 Inline vs out-of-line difference

Out-of-line `037B1660` calls `DispatchAlternateChildModels` (003324B0) once per entry. The inline copy in 0032AF00 has already folded 003324B0's decision tree for `item+5D & 2` into the loop. The folded forms (all branches are the 003324B0 ones, see section 4) are:

| inline site | equals |
|---|---|
| `0032AF00.c:2594..2603` (desc `v780 == 64`, i.e. `desc[6] & 60h != 0` and TLS-232 != 0) | `sub_32ACB0` branch of 003324B0 (`v29 && !a16`) |
| `0032AF00.c:2773` `DrawSceneBatchBeforeModelGeometryRun(item, drawable, bit3, &A, &B, state, view, flag, techniqueGroup, count)` | 003324B0 lane-FFFFh branch -> 00309B60 |
| `0032AF00.c:2662` `DrawDrawableModelPartsByLod` / `DrawDrawableModelPassGeometries_2E0F30` | 003324B0 branch for flagged geometry (`v756`) |

Native must follow the branches, not the call names.

## 3. 037B0A20 (observed: item 114f1691d0, `+90h = 1`, ptr18 1086aedb000, ptr70 10167c3828)

Same as 2.1 steps 2..7 with these differences:
- No `+5D & 2` pre-check (the 0032AF00 split already did it). The method has no entries loop; it ignores `+18Ch/+190h`.
- Predicate call is `(item, a6)` where `a6` is the member index argument (0 from 0032AF00). `BuildAlternateMemberTransformPair(item, ..., a6)` likewise.
- Exactly **one** `DispatchAlternateChildModels(ctx, item, FFFFh, drawable, desc, &outA, ..., &outB, bit3 = (item+5D & 8) >> 3, state (low byte), view = (desc[6] & FFh) | 100h if bit3-clear-helper else desc[6], count = *(float*)(item+90h))`. The float cast is the raw u32 (no conversion).
- Entry buffers and `ctx+74268` stay untouched, no `BindRetailCpuStructuredBuffer`.
- Return value is the dispatch result.

The 037492A0 ordinary member method makes the identical call with `*(item+90h)` as `a19`. For an ordinary item `+90h` is zero (or unused), so the argument is already live in the ordinary route; the special route is the case where it is nonzero and `item+5D & 2` makes the callee use it.

`view` argument (shared by all three bodies): `v = desc[6] & 0xFF; if (v39) v |= 100h`, where `v39` = 1 unless the context flags `ctx+817 & 8 == 0`, `ctx+884` bits and `ctx+290 == 5` apply, in which case `v39 = (*(ctx+328)+64 & 8) >> 3` (or 0 with a null `ctx+328`). This is the same expression the ordinary 037492A0 computes (`v55`); the port's `Batch::select(..., view, selector)` already derives it. Reuse it.

## 4. Draw callees reached, with arguments

All three bodies end in 003324B0 `DispatchAlternateChildModels(ctx, item, lane = FFFFh, drawable, desc, pairA, ..., pairB, bit3, state, view, count)`; lane FFFFh has bit 15 set, so the "full model walk" arm runs, never the three packed 00316860 calls (those are the 7ff8-style child lanes of 07D14890, not this route).

003324B0 arms (relevant ones):
1. Early out: `state > 3 || drawable+80h+8*state == null` -> return 0. Port: `batch.is_none()` / empty list.
2. `v29 = (desc[6] & 60h) != 0 && TLS-232 != 0`, `!bit3 && v29 && desc[6] == 64` -> return 0 (no draw).
3. `v29`, lane bit 15 -> `sub_32ACB0(item+5D, drawable, bit3, desc[6]==64, pairA, pairB, state, view, flag, count)`; this contains `DrawInstancedDrawableModels` (0032AEE7).
4. Otherwise lane bit 15 -> `DrawSceneBatchBeforeModelGeometryRun` 00309B60 `(item, drawable, bit3, &pairA, &pairB, state, view, flag, techniqueGroup, count)`.
5. Lane without bit 15 -> `ProcessSceneModelRenderBatches` 00316860 three times. Not used by this route.

Inside the instance-aware arms (`item+5D & 2`):

- **00309B60 (lane FFFFh)**, `00309B60.c:822`: `v22 = TLS-3399 != 0 || TLS-3444 == 5` (these are `controls.0/.1` that `caster_alternate::record` already reads). If `v22`: build `{&unk_A398AB8, 1, mask, count}` and call `sub_329180(drawable, {A,B}, 1, desc, view, state, ...)` when `bit3` else `sub_329690(drawable, {A,B}, desc, view, state, ...)`. If not `v22`, fall into the ordinary geometry walk (`DrawModelGeometryRanges(model, drawable, view, count, 1, 0)` per model, `00309B60.c:1426..1842`), so `count` is passed as the fourth argument of `DrawModelGeometryRanges` for every model in `drawable+80h+8*state`.
- **00316860** (`:690..718`), only for non-FFFF lanes: `v25 = TLS-3399 || TLS-3444 == 5`; `v25` -> `sub_329180/329690`; `bit3` -> `DrawDrawableLodGeometryRanges(drawable, &{A,B}, view, state, count, a18)` (08502F30); else `DrawInstancedDrawableModels(drawable, view, state, count, a18)` (003292E0).
- **003292E0 DrawInstancedDrawableModels(drawable, view, state, count, 0)**: tests both mask halves of `drawable+128+4*state`, then visits non-null models of `drawable+80+8*state` in ascending order with the TLS selector and optional per-model callback, and calls `DrawModelGeometryRanges(model, drawable, view, count, 0, 0|1)` for each. This is what an observed live `count = 1` reaches in the inline body.

In the live1d snapshot (kind in 23..26, `desc[6]` of the cascade job; `TLS-3399`/`TLS-3444` are what `record` logs as `controls`) which arm runs is **not recovered** from the log. The next boot should log `v29`, `v22`, `bit3` and the chosen arm per special item (see section 6).

## 5. Mapping onto the native ordinary-member port

| Piece | Ordinary port | Special route |
|---|---|---|
| Item loop and gates (`+5E & 10h`, vt+D8h gate, `+11Ch & 1`) | `alternate_methods` | **Reuse unchanged** (already runs before the split) |
| Split | `caster_members::selected` returns `Special { count }`, then `Step::Pending("0032B052 ...")` | Replace the pending with real handling. `count == 0` -> no-op step (section 1). Rename `count` -> `instances` |
| Method identity (`vt+130h`) | `member_method` (037492A0) | Add `37B1660` (loop), `37B0A20` (single), `3890E20` (same shape, third body, unmapped), anything else stays a named pending |
| Drawable / state / lane | `caster_resident::select(m, obj, item)` | **Reuse as is** (same fields, same `ctx+B07 & 40h` rule). `member_route` already computes `initial`, `biased`, `drawable`, `lane`, `predicate` |
| Bias | `child_block` (jobs 23..=26) + `caster_bias::adjusted` | `adjusted` reusable. Add kind-based threshold (section 2.1 step 3) |
| Residency | `native_mainview::resident_type_one` | Reuse |
| Predicate | 07D1B230 / 07D15DC0, brief F1 | Reuse; call arguments `(item, 0)` |
| Pair | `ordinary_member_pair_planes(member+58h)` | **Not used.** Incoming pair as `Batch::select` produces it (the `0033078F` preserve case) |
| Per-draw data | `Batch` (drawable, lane, model spans) | New: per draw `instances: u32` and (for 037B1660) the `entry` triple `{buffer ptr, view byte, count}` |
| Instance transform source | none | New: read `count << 7` bytes at `item+88h` (current+previous 64 B pair per instance, layout to confirm). Must reach the recorder as the `TLS-4352` buffer equivalent |
| Entry structured buffer | none | New: `entry+0`, 24 B x `entry+12`, bound at slot `word_C62C1AA` for the draw; binding is per entry |
| Models | `Batch::select` -> `AlternateSpan {model, start, end, mode}` from 00316860 | New: instanced form walks `drawable+80h+8*state` whole (003292E0) or via 00309B60 with the count. No sub-ranges |
| Recorder | `caster_alternate::record` (instances = TLS-A28 count, rows `TLS-A38 + idx*0x30`) | Needs an instance-count/instance-buffer input. Different source (item+88h/128 B, not TLS-A38/0x30 B). Do not conflate with brief A4 |
| Depth bias fields | `pair.relative`/`planes` | Planes follow the incoming pair; per-instance bounds come from the 128 B records (unmapped) |

### 5.1 Concrete change list (for an implementer)

1. `caster_members.rs`: `Special { instances: u32 }`; for `member_method == 37B1660` also read `entries = (item+0x18c, item+0x190)` with `entry = {ptr: u64@+0, view: u8@+8, count: u32@+12, f16: u8, f17: u8}`. `instances == 0` -> empty selection (skip, no pending).
2. `caster_proxy.rs::alternate_methods`: accept `0x037b1660` / `0x037b0a20` alongside `0x037492a0` for `Special`, set `route = member_route(...)` (route uses the item itself, not members), keep the `+0x130` pointer.
3. `caster_batches.rs`: replace the `Step::Pending("0032B052 special member route ...")` arm by a `Step::Special { item, route, instances, entries, batch: Option<Batch> }` built with `Batch::select(m, item, None, route.drawable, route.lane, u16::MAX, view, selector)` and **no** `with_pair`.
4. `caster_lists.rs:188` (`Step::Member` consumer): add `Step::Special` that runs the predicate (07D1B230 / 07D15DC0 as for members, with the item as the member), then records. For 037B1660, one draw per entry with the entry's count and the optional re-choice rule of 2.3 step 9.
5. `caster_alternate.rs::record`: accept `instances` per `Draw` and the item instance buffer. `AlternateSpan` for this route is "whole model list for `state`" (no `start/end`).
6. `carried_transform.rs` / `depth_transform.rs`: no change for the pair. A decoder for the 128 B record (new, see section 6 item 1) feeds the per-instance transform.

### 5.2 Not mapped (open, so the implementation must refuse or log rather than guess)

1. The 128-byte record layout at `item+88h` and the consumer arm that reads it in the live job (needs the `sub_329180/329690` bodies and `DrawModelGeometryRanges` decode, or an observed packet capture of `TLS-4352` on the live item).
2. Which of `v22` (TLS-3399 / TLS-3444 == 5) and `bit3` apply in the observed slot=2 draw; the arm decides whether the draw is `sub_329180/329690` (job-5-style instanced path), `DrawDrawableLodGeometryRanges` or the plain model walk.
3. Kinds 21 and 84 threshold (`sub_330650`), and body of `03890E20`.
4. The 24-byte records behind `entry+0` (consumer is the shader through the structured-buffer slot).
5. `qword_E383EA0 == 0` (the packet is then not published and the instance buffer is not bound). Observed value unknown.

## 6. Verification for the next boot

Add one log-once line per special item: `item, method, instances, entries(n), predicate, drawable, state, lane, bit3, v22, v29, desc[6], arm, TLS-4352/-4344 after BuildAlternateMemberTransformPair` plus the first 128 bytes at `item+88h`. Compare the predicate returns and the chosen arm with this document, then decode the record layout from the live bytes and the first consumer (`sub_329180` for `v22`, `DrawModelGeometryRanges` otherwise). Boots verify; they are not the discovery method for items 1 to 3 of 5.2, which are static follow-ups on `00309B60`, `00329180`, `00329690`, `003292E0`.
