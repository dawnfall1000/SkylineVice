# Entity asset resolver integration receipt (t_19e4e55c)

## Integrated implementation

Branch `wt/t_19e4e55c` fast-forwards to validation commit
`85d3c028cdd829256dede5bad24b522487b166d7`, including implementation `50d9197e`
and its required renderer base `91105b38`. The previously recorded prerequisite block is
superseded by this implemented, validated engine-reference resolver.

The callable interface and detailed contract are in `entity-asset-resolver.md`:
`sv_prim::entity_assets::EntityAssetResolver::{new, resolve_mesh_root, resolve_texture,
diagnostic_stats, reset, cleanup}` with an explicit diagnostic event sink.
Inputs remain the actual geometry-item vertex/index roots and material sampled-view addresses
from `renderer-world-interface.md`; recon and upstream contracts do not define a separate
mock-world schema. Tests use synthetic references registered with those existing owners.

The loader registries provide shared caching. No helper resource cache or negative cache is
introduced; each call observes the current generation/residency. Returned buffer/image leases
must survive GPU completion. Reset clears diagnostics; cleanup additionally frees the ledger.
Neither retires loader-owned resources. The ledger admits at most 256 exact identity/reason
keys (192 reason bytes each), then suppresses permanently until explicit lifecycle reset,
with one suppression notice. Oversized reasons are reported once before sticky suppression.
Do not reset per frame or re-log each returned placeholder.

## Integration verification

On December 10, 2026, from this task's workspace:

- Verified validation worktree HEAD equals `85d3c028` and has no tracked/untracked changes.
- Verified this integrated tracked tree equals that commit before adding this receipt.
- Read the resolver, upstream interface, texture ownership/fallback contract, camera notes,
  recon, independent validation handoff and original execution logs.
- Re-executed the validation worker's existing compiled test artifacts against the identical
  integrated source revision, rather than rebuilding the same revision into a shared boot cache:
  - `sv_prim-89ec7a10593f0083.exe entity_assets --test-threads=1`: **9 passed**.
  - `sv_prim-39670483d1690ad9.exe entity_assets --nocapture --test-threads=1`: **10 passed**,
    including those 9 CPU tests and the isolated real-device registry case.
  - `sv_prim-39670483d1690ad9.exe placeholder_tests --nocapture --test-threads=1`: **3 passed**.
- Real-device helper fixture reports validation active and zero new warnings/errors after
  device initialization. Three existing GalaxyOverlay layer-name policy warnings remain.
- `git diff --check` passes. No new build, title boot or shader/renderer modification was needed.

Test artifacts reside under the validation worktree's `target/debug/deps`. Local rerun receipts
are this worktree's `target/entity-assets-integration/{cpu,device,placeholders}.log`; the device
receipt includes stderr. Cargo reproduction commands and full test scope are committed in
`entity-asset-resolver.md`.

## Downstream use and limits

`t_bfb6e0c4` can merge `wt/t_19e4e55c` (containing both implementation and validation) then combine
with the transform helper. On a tree already containing `91105b38`, implementation/validation
commits `50d9197e` and `85d3c028` are the focused alternative; do not apply both routes.
The large inherited renderer history is a prerequisite, not new resolver work.

Checks cover repeated root leases and generation replacement, resident/placeholder texture
identity and cached views, missing-to-resident recovery, 20 preparations of 1,024 missing
references with exactly 256 failure events plus one suppression notice, no lookup upload
requests, no growth of legacy placeholder diagnostics, and cleanup ownership.

This component does not add filename/hash mesh loading or placeholder meshes, transforms,
world-input entry, save loading or final-loop wiring. Unsupported upstream texture shapes
remain unresolved rather than fabricated. Archive decode, actual uploaded pixel sampling,
real mesh-buffer contents, concurrent retirement and final GPU-completion retention are not
established by these component fixtures. No rendered-world milestone or boot is claimed.
