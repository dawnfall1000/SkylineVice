# te3ff world-path implementation status (2026-12-10)

**Not a rendered-world completion. No title boot was run by this resumed implementation batch.**
Branch: `wt/t_e3ff938e`. Recovered starting head: `c62b591a` (the seven te3ff implementation branches
were already merged there). The additions in this run correct the integrated code and add the
material/item primitive cuts needed before it can safely consume native FXDB pass identities.

## What changed

- `002EBB00`: native engine material binder, byte-checked entry thunk, native identity lookup,
  CPU texture/constant bind-list branches and fixed-state recipes. No fake shader/pass structures.
- `002E2040` and `002DD270`: native item readers, classic stream/index root binding and fast-launch
  mesh route, preserving nested item TLS. Shader metadata determines classic versus NGG without
  dereferencing the opaque pass handle as stock layout.
- Classic draw eligibility no longer reads the never-populated hardware cache `ctx+0x49068`.
  The host resolves native graphics-pass eligibility; unknown passes are named skips, not
  successful draws. The same gate is used by mesh recording.
- VB/IB roots use the native leased root service, not an aux-view-record lookup. The generic
  provider's draw-time guest vertex upload was removed. Native placed buffers are reused.
- Typed raw-vertex inline storage-buffer bindings serve the first element of graphics inline
  range 0. Root identity/range/lease stay native. Both classic and mesh operations declare the
  root's shader read to the resource tracker before recording.
- Mesh CPU prefix/range/descriptor/lease are acquired under one placement-owner lock; the exact
  snapshot supplies the meshlet descriptor. The ordinary aux resolver now snapshots and retains
  in one critical section as well.
- Nonempty engine block slot publications take precedence over stale job overlays. Job tables
  are cleared/scoped with RAII and context-service allocations are boxed so map rehash cannot
  move borrowed bind tables.
- List selectors 2/3/6 run both mapped passes with the proper temporary filter and TLS updates;
  errors restore the required mask, job gate and inside flag. The passed job type, not a possibly
  stale TLS job record, is published into draw parameters.
- Camera viewport words are copied into native state with the correct dirty-bit comparison.
- Repeated attachment scopes get same-layout STORE-to-LOAD/write dependencies.
- Transient sampler-publication failure can no longer poison a classic pipeline key after
  three calls. Successful pipelines remain cached.
- Native material apply failures/panics restore fixed state, slots/records and epoch stamps.
  The live bridge then invalidates the linked pass and pending recipe. Borrowed constant payloads
  are read with the checked process-memory helper before copying into the frame arena.

Interface: [../renderer-world-interface.md](../renderer-world-interface.md).
Static evidence: E1/E4/E7/E9/E11 and the original ELF. These are static contracts, not traces.

## Execution receipts

The parent ran the following, rather than relying on worker summaries:

| Check | Result |
|---|---|
| `cargo check --locked -p skylinevice-arena-host --tests` after initial new-cut integration | passed |
| `cargo test --locked -p skylinevice-arena-host --lib native_geometry:: -- --test-threads=1` after rollback/read-declaration fixes | 103 passed |
| `cargo test --locked -p skylinevice-arena-host --lib native_geometry::material_bind:: -- --test-threads=1` after checked payload snapshot | 14 passed |
| `cargo test --locked -p sv-prim --lib startup_reader_ -- --test-threads=1` | 31 passed |
| `cargo test --locked -p sv-prim --lib startup_rawview_pool::tests:: -- --test-threads=1` | 6 passed |
| arena `startup_sv_pixel_binding::binder::` tests | 13 passed |
| arena `native_mainview::services::job_scope_tests` | 3 passed |
| arena `world_pass_provider::` tests | 3 passed |
| `test_ps5_world_items.py --elf ... --pe ...` | both original entry windows checked against ELF and stock PE; 2 tests passed |
| `test_ps5_world_material.py` | original entry/ABI and generated thunk tests; 6 passed |
| `test_ps5_render_state_publish.py` | 7 passed |
| `test_ps5_render_state_imports.py` | 84 table rows / 6,832 thunk bytes checked |
| `test_ps5_menu_emitters.py` | 11 ELF and 11 stock-PE entry windows/anchors; generated bridge checks passed |
| isolated final-source release stage `te3ff-release` | build/attach/audit/loader passed at 17:37:37 CET: 2,999 retarget rows, 0 original-ELF mismatches, 0 staged-PE patch mismatches, 876 PE imports, 934 DLL exports, no unresolved armed imports |

Logs live under this worktree's `target/te3ff-*.log` and
`target/te3ff-stage/cycles/`. The private cargo directory is `target/cargo`; the shared boot DLL
was not overwritten. The release SDL build initially failed with the Visual Studio generator
on a missing `generate.stamp`; the installed VS-bundled Ninja fixed it. Python 3.12 has no pytest;
these installer tests use their own script/unittest entry points instead.

Existing Rust/linker warnings remain (unused code/imports and existing inconsistent Win32 FFI
prototypes). CPU tests do not establish Vulkan validation cleanliness. The repository-wide doc
link check also has inherited broken paths and false-positive C-style function-pointer syntax;
those are not concealed as a pass.

## Boot gate and actual remaining work

Boundary census on the isolated staged PE: **959 candidate uncovered edges at 262 entries**.
The coarse census does not prove all candidates execute, and entry patches alone do not prove
native semantics. But the new scope still has known, explicitly unmapped console consumers:

| Frontier | Current condition | Needed before a world boot |
|---|---|---|
| `0009B250`, `00301320`, related pass/item runners | E6 remains a partial contract; material and item handling are inlined there | complete mode-0 engine-semantic owner; preserve per-pass recipes and CPU data flow |
| `00129840`, `00129BB0`, `002F7270`, other flush/close helpers | reached by some stock model branches; native draw state alone does not own those calls | classify the full engine/console split and install the corresponding owner or branch proof |
| active E4 Path A meshlet-set handles | named skip, no guessed Path B substitution | finish native handle-resolution/generation contract |
| prebuilt scalar storage-relative branch | named refusal | recover the scalar's actual shader meaning and native source; do not encode a legacy console address |
| terrain job 72 and other world jobs | not implemented by these three opaque-list owners | native jobs and downstream producers/consumers from the static map |
| `native_geometry::submit()` users, lighting/composition | several remain log/skip paths | wire actual recording and integrated scene presentation |

Additional bounded limitations: only the first raw inline element is served; UBO usage and
misaligned/unproved native ranges refuse rather than issuing invalid descriptors. Dynamic-root
refresh must come from its verified producer; this work does not blindly refresh a GPU-written
root from guest bytes. Native generic vertex layout combinations remain subject to the proven
format table and explicit range checks.

No screenshot was fabricated or recycled from the earlier landing/intro boots. No FPS, camera
motion, world position, visual lighting, teardown, soak or zero-VUID claim is made. The acceptance
criteria for a lit, navigable terrain/entity scene **are still open**. Do not release the soak
child on the assumption that this source-level work is already that milestone.

## Architecture issue requiring resolution before admission

The recovered `a7801032`/`c4cdfd4a` design (`docs/design/renderer-thread-state.md`) intentionally
amends the earlier renderer-context boundary and lets title helpers run against a native,
engine-layout per-thread block. Current project rules still say title renderer functions must
not run and prohibit a dummy context. The new material/item primitive cuts remove several unsafe
stock readers, but do not by themselves resolve that larger conflict. Do not silently interpret
the unreviewed amendment as permission to boot. Remaining helpers need classification/native
owners at the required boundary, or the project owner must explicitly reconcile the two designs.
