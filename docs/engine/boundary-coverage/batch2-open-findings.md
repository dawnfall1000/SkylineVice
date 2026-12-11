# Batch 2: state at the 2026-12-11 stop

All batch-2 branches are merged to `main` (integration branch `integ/final`). Independent reviews
(other model family than the author) left these findings open. They are the next work items; each
is a finished diagnosis.

## Compute-item scope (`t_44dcb2dd` -> `t_9035cb1c` 05c8836c -> `t_47b44aa2` 7863174b)

Fixed: linked scalar base `stage+0xF6`; stock-replay enter/exit token; `dynamic_rendering`
capability refusal in `prepare_compute_images`; post chain recording scope with `po_domain`.

Open (deleg_87d50a15 task 2):
- High: a discarded deferred batch still reports the job as `RanNative`; item sticky state
  (selection, scalars) is mutated before drain and survives the rollback
  (`vkcore/startup_compute_item.rs:208,412-435`, `abi/startup_frame_graph_jobs_facade.rs:290-324`).
- High: `085425C0` -> `bind_cpu_constants` still queues a borrowed title pointer as `PendingCpu`
  (`vkcore/startup_compute_item_entries.rs:189-202`, `startup_compute_item.rs:556-563`); copy at enqueue.
- Medium: item cleanup ledger compares values, not publication identity
  (`startup_compute_item.rs:214-223,253-256,550-551`).
- Test: `prim/startup_transient_constants.rs:308` still expects the old record pointer.

## Slot-ref continuations (`t_38861195` 1d09536c, fix card `t_e36e5291`)

Verified: 333 windows match ELF + baseline PE; Unicorn equality over all 331 live continuations.
Open: rejoin `02601B94` runs into console stores `02601BB6/02601BBD` (skip on the null arm, rejoin
`02601BC3`); row 116 continues into decal stage selection `03187017` (hair/decal card); receipts
must match the exact publication (no clear on generation mismatch; deferred CN-G receipt at
successful drain); fallback CN-G clear must address the graphics bank only.

## Transient constants (`t_acf60ba0` c679c719, fix card `t_89406ee2`)

Verified: return-PC forwarding, 268-row table equals the ELF call sites, live context returns STOCK.
Open: live-context C3 slot resolver (read stock cell in place: `ptr=[cell+0x18]`,
`len=[cell+0x08]*16`); mixed/Unspecified sites publish into the scope's compute bank; producer-side
validation; out-of-text return PC = named refusal; per-recording C3 bump allocator instead of a
buffer per publish; contract §85 tests.

## Hair / world frame begin (`t_4d7717fa` a16e1fba)

See [stall-frame-end.md](stall-frame-end.md#resolution-2026-12-11-boots-r445h-r452a-the-world-frame-is-a-job-list-our-dispatcher-skipped)
("Open" paragraph): `[ctx+0x12200]` at `06F6A442/06F6A47C`, inline C3 compares at
`06F6E539/06F6E828/06F6E881`, decal cuts, `03182D66`, `08542A00` live replay, key-bank binding,
and the post-default roots migration (`0131FDAA`).

## Scaleform mask (`t_be481029`, 36225502 for decision 3)

Decisions on the card: one native owner at `BindRetailRenderTargetBacking 022ED9F0`; shared
`00515217` viewport tail for every caller (done); resized parent-depth fallback served as an
independent native `D32_SFLOAT_S8_UINT` image (no aliasing); A8 -> R8 with alpha routed to R.
Remaining: the 022ED9F0 owner, decision 4, and the trio arming.

## Boot status

Last boot r452a (integ test branch): 450 intro frames, world loading, world frame begin via job 62
now runs; stop = UD2 stamp at `0131FDAA` (post-default root map inside type 62). Previous stops in
this session: r446a `06F707EE`, r447a/b copy operand, r448a/r449a/r450a camera ops, r451a finish
mode (marker None).
