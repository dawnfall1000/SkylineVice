# Batch 2: state at the 2026-12-11 stop

See [job 62](world62.md) for the subsequent root migration, C12 table correction, item constant snapshot and remaining boot gate.

These are review findings against the cited revisions. Later fixes are identified below. Successful integration does not certify runtime behavior.

## Compute-item scope (`t_44dcb2dd` -> `t_9035cb1c` 05c8836c -> `t_47b44aa2` 7863174b)

Fixed: linked scalar base `stage+0xF6`; stock-replay enter/exit token; `dynamic_rendering`
capability refusal in `prepare_compute_images`; post chain recording scope with `po_domain`.

Review of `7863174b`, updated against `5a5c4cdf`:
- High: required deferred failures now return `OwnerFailed` in `abi/startup_frame_graph_jobs_facade.rs:300–306`. Verify that a discarded item batch reaches this path, not only the diagnostic loop at lines 318–324, and that selection and scalars roll back with table writes.
- High: `085425C0` -> `bind_cpu_constants` still queues a borrowed title pointer as `PendingCpu`
  (`vkcore/startup_compute_item_entries.rs:189-202`, `startup_compute_item.rs:556-563`); copy at enqueue.
- Medium: item cleanup ledger compares values, not publication identity
  (`startup_compute_item.rs:214-223,253-256,550-551`).
- The old pointer assertion was reported before the constants test split. Revalidate `prim/startup_transient_constants_tests.rs` on the merged revision.

## Slot-ref continuations (`t_38861195` 1d09536c, fix card `t_e36e5291`)

Verified: 333 windows match ELF + baseline PE; Unicorn equality over all 331 live continuations.
`ea9be062` addressed row 81, receipt identity, deferred CN-G application and graphics-only clearing. The post-rejoin inventory still reports 223 open rows, including decal stage selection `03187017`. A clean window audit does not prove those continuations are safe.

## Transient constants (`t_acf60ba0` c679c719, fix card `t_89406ee2`)

Verified: return-PC forwarding, 268-row table equals the ELF call sites, live context returns STOCK.
Interrupted changes were preserved in `1ea5b703`. Revalidate these requirements on the merged tree: live-context C3 slot resolver (read stock cell in place: `ptr=[cell+0x18]`,
`len=[cell+0x08]*16`); mixed/Unspecified sites publish into the scope's compute bank; producer-side
validation; out-of-text return PC = named refusal; per-recording C3 bump allocator instead of a
buffer per publish; contract §85 tests.

In `vkcore/startup_compute_item.rs:702–712` the job path queues C3 directly, unlike the thread path using `cx.mutate`. Verify item-close release rather than relying on `clear_recording_compute_constants` at job end. The integrated code compiles; that does not verify lease lifetime.

## Hair / world frame begin (`t_4d7717fa` a16e1fba)

See [stall-frame-end.md](stall-frame-end.md#job-62-and-64-evidence-r445h-through-r452a)
("Open" paragraph): `[ctx+0x12200]` at `06F6A442/06F6A47C`, inline C3 compares at
`06F6E539/06F6E828/06F6E881`, decal cuts, `03182D66`, `08542A00` live replay, key-bank binding,
and the post-default roots migration (`0131FDAA`).

## Scaleform mask (`t_be481029`, 36225502 for decision 3)

Decisions on the card: one native owner at `BindRetailRenderTargetBacking 022ED9F0`; shared
`00515217` viewport tail for every caller (done); resized parent-depth fallback served as an
independent native `D32_SFLOAT_S8_UINT` image (no aliasing); A8 -> R8 with alpha routed to R.
`b69e8bb0` implements independent depth backing. Content preservation and lifetime still require verification. The `022ED9F0` owner, A8 output behavior and mask trio are not certified.

## Boot status

Last boot r452a (integ test branch): 450 intro frames, world loading, world frame begin via job 62
now runs; stop = UD2 stamp at `0131FDAA` (post-default root map inside type 62). Previous stops in
this session: r446a `06F707EE`, r447a/b copy operand, r448a/r449a/r450a camera ops, r451a finish
mode (marker None).
