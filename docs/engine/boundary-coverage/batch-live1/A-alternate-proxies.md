# Brief A: alternate shadow proxies (range 54, slice 2, list D, method 0638A010)

## Diagnosis (orchestrator, verified against the world72zmember boot log and the code)

- Normal boot world72zmember stopped at MainView MV-08 row 36: `CS131 needs cascade depth writer receipt before 4 storage writes` (`post/native_lighting/cascade_live.rs:113`).
- The receipt is `writes().recorded(atlas, slice)` in `post/native_lighting/caster.rs:251`, issued only when `caster_lists::record` returns `no_pending == true` for the slice. Slice 2 returned pending: log line `range54 slice=2 list=d method=638a010 skipped_proxies=5 recorded_draws=507` (`caster_lists.rs:605`). Slices 0, 1 and 3 recorded completely.
- Cause: `caster_lists.rs:396` routes method `0x0638a010` (ProxyDrawSharedAlternateScene entry wrapper 0638A010 -> 0638A060) to `caster_proxy::alternate` (`caster_proxy.rs:294`), which only selects and logs, then returns `Some(detail)`; the caller counts that as a skipped proxy. No alternate child draw is ever recorded.
- The stock path and the inputs are already mapped (read before coding): `docs/engine/boundary-coverage/world62.md` sections "Alternate shadow model ranges" and "Alternate transforms and renderer entry audit" (search `#### Alternate`).
  - 0638A060 -> 0638B780 DispatchAlternateShadowChildGroups -> per pending child: gate (07D12110 or 07D151E0) and draw 07D14890 (-> 07D12840 DrawAlternateShadowOwner -> 003324B0 -> 00316860 / full walk 00309B60 when bit 15) or 0032AF00 DrawAlternateChildMembers (member method 037492A0, member predicate 07D1B230 PrepareAlternateMemberDraw, transform pair 00330780).
  - Parent pair: 0638B319 -> 0638B474 / 0638B517 -> 0638B780 and slot +40h; for jobs 23..26 TLS-1304h and parent+1A0h select +40h or +150h; parent+374h bit 7 selects the raw +80h matrix, otherwise 0634FF60 decodes it; child+29Ch bit 0 substitutes the +140h / +180h inline matrices (07D129A9). Both feed 003324B0.
  - Model ranges: `caster_batches::candidates` (`caster_batches.rs`) already selects them (input 1: packed indices shift order 0, 3, 6; index 7, out-of-range and null contribute nothing; bit 15 selects the full walk). The boot logged 18 ranges for the five proxies, lane 0 mode 0.
  - Transforms: 00330780 reads member+58h as two 48-byte records (current, previous); null selects identities; sector conversion uses the retail reciprocal refinement, truncation, residual and signed saturation (already implemented for the ordinary path with focused tests).
  - 07D1B230 and 07D15DC0 read the absent console context `[fs:0]-0x28` (07D15DC0 binds `g_CasterVisibilityCompanionSemantic` through BindRetailCpuStructuredBuffer): they cannot run stock.

## Change

In `post/native_lighting/caster_proxy.rs` / `caster_lists.rs` / `caster_batches.rs` (and the caster mesh recorder they share with `caster_ordinary`): make method 0638A010 record the selected alternate child draws into the slice's depth atlas exactly as ordinary proxy casters are recorded (same pipeline selection, same depth target, same draw-break/skip logging for genuinely unavailable members), using the candidate ranges and the per-child transform pair above. Return `ProxyOutcome::Recorded` with the draw count when every selected child draw was recorded; keep a named pending entry (counted as skipped) only for a child whose native resource is genuinely missing. Preserve the stock CPU member-state updates that do not touch the console context in stock order; replace the context-touching parts (07D1B230 context use, 07D15DC0 companion binding) with the native equivalents the ordinary caster path already uses. If the depth caster program for these draws reads the caster visibility companion buffer and no native publication of it exists, stop and report that fact.

Result wanted: slice 2 returns no pending, `writes().recorded(atlas, 2)` fires, and all four slices carry receipts.

## Verify (director runs)

`cargo test --release -p skylinevice-arena-host native_lighting::caster` plus any focused tests you add (pure CPU: range selection, transform pair, outcome accounting). List them in your hand-off.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.
