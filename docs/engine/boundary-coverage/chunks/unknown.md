# Unknown chunk — static triage

49 edges, 20 callees. Proposed actions: 12 `new-owner`, 5 `cpu-replay` (retain stock at the outer boundary pending transitive checks), 3 `existing-owner`, 0 `skip-logonce`. This is a partial map, not a closed boot gate or authorization to install the proposed cuts. Stock converted PE and staged PE were compared over each entire pseudo-C function range. Only `0050E380` differs inside; no other callee was marked covered on that basis. No code, canonical IDA, or binaries changed; no build, test, or boot.

## Findings and worker ownership

These are disjoint ownership groups, not dispatch-ready tasks where a closure criterion remains open. Installer wiring should be integrated centrally.

| Group | Proposed owner files (area) | Scope and static closure required |
|---|---|---|
| Bind and render-target dispatch | `sv-prim` binder; `sv-frame` MainView services | `0021C160`: close the interface `+260h` override targets and all resource tracking consumers; confirm BN-B replaces each live wrapper. `024956A0`: MainView stock ancestry is skipped, but `0651D300` needs a registration/root and argument-provenance check before a target adapter is needed. |
| Scheduled compute | Dedicated `sched` scheduled-compute module | `00265D70` and `02BDBEB0` belong together. Resolve callback registration and execution mode, the indirect `v134` target set, resource reference accounting and the readers of `+123448/+123440` before replacing append/dispatch. |
| Scene pressure | `sv-frame` scene MD-4 | `02600270` true means semaphore wait then `RolloverRendererCommandContext` at caller pseudo-C 447–458. Replace at the native submission owner, not with an arbitrary boolean on an otherwise stock context path. Resolve `06344070` root and verify the continuation for both compare outcomes. |
| Water rows | Dedicated `effects` water-row module | `01170AE0`: recover the `00A022B0` registration and argument meanings, walk each `011758B0` publish branch to its consumers, and separate nonlocal writes from temporary payload construction. |
| Keyed bookkeeping | Dedicated `sv-prim` bookkeeping module | `0158E010`: identify the readers of `qword_CDC68D0` table and wrapper vtable registrations; enumerate all writes under `CDE5B30` before specifying a replay. |
| Pool and map lifetime | Lifetime/streaming owners; no outer installer cuts yet | `034EC500`: resolve nested destructor and pool-return destinations; cut only a proven native resource operation. `03636900`: check ELF targets for decompiler `sub_0` and `03636E40` before declaring the initializer CPU-only. `04B73590`/`04B74A10`: confirm per-ID reset and `018E9A20` notification effects and caller registrations. `0523A240`/`0524DD80`: distinguish intrusive-list management and bank frees from any actual renderer retirement; resolve `08CAC330` from ELF where pseudo-C is missing. |
| Scaleform begin | Existing `startup_sf_hal_draw.rs` and `startup_sf_child_begin.rs` | `0050E380` direct context loads are armed (`0050E3BE`, `0050E4AB`). Stock `0050E49E` still calls `0050DFB0` before the success-tail arm. Verify its reachable child calls and the default-target continuation before declaring every path covered. |
| Scaleform filter/target stack | Dedicated HAL target-stack and filter module | `01A1E140`/`02588A20`: resolve virtual `+280` effect and preserve target stack/refcount/restore pairing. Staged `01A1FF3C` is already patched; prove the `02588A00` and `08EF5960` wrappers' registrations and whether they need the same owner. |
| Scaleform backing and effect state | Dedicated HAL mesh-bind module; separate HAL effect/state module | `08CF7FA0`: resolve optional `+208` interface and `08EE7AE0`; prove vertex/index byte offsets and consumed return. `08ED6CB0`, `08EDA8D0`, `08EE8230`: resolve HAL vslots `+512`, `+536`, `+688` across reachable vtables before choosing new versus existing native drawing primitive; keep HAL stores and blend selection ordering. |

## Census caveats

`04B72223` and `08ED2921` are census gap labels; pseudo-C identifies actual callers `04B724D0` and `08ED2930` by exact call site. The TSV preserves census identities in `edges`. Do not infer in-world reach solely from a UI/streaming role or a data reference. MainView is present in `job_table.rs` but not `STOCK_JOBS`; this rules out that specific stock ancestry, not unrelated alternate roots.

The brief's design document was absent in the integ worktree; the same relative path exists in the main workspace. Entry windows are stock PE bytes (ELF VA + `0x10000` for PE RVA). Candidate cuts are not byte-checked installer payloads.
