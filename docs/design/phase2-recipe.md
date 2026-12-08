# Cut rework phase 2: module migration recipe

Applies the rules of [renderer-cut-rework.md](renderer-cut-rework.md) to one module family at a time.
Phase 1 (merged) made these primitives serve every caller by arguments, with the engine object
real and stock-shaped and the native resource keyed by it:

| primitive (ELF) | owner | lookup by engine object |
| --- | --- | --- |
| `025D58D0` typed grid buffer | `arena-host/src/prim/startup_prim_grid_roots.rs` | grid-root registry; `+0x18` is the mapped native buffer |
| `014C9990`, `02C1F370`, `02C16D50` structured / CPU-initialised buffers | `sv-prim/src/startup_prim_misc.rs` | `live_descriptor(image, aux)`, `copy_root`, `refresh_backing` |
| `0135DB40`, `014CCAA0` buffer views | `sv-prim/src/startup_prim_rawview.rs`, `prim/startup_grid_sampled.rs` | `resolve_root(image, root)` front over all root registries |
| `0386A690`, `01BC6540`, `0386BC10`, `0386A650` keyed targets / transient buffers | `sv-prim/src/startup_prim_keyedtarget.rs` (`route`) | transient registry by record |
| `01BC7E10`, `01BCBCD0`, view constructors, `01BC9700` texture family | `sv-prim/src/startup_prim_texfamily.rs` | texfamily registry by record |
| `02F3FB60` rotating slot table (lanes from `025D58D0` or `014C9990`) | `prim/startup_bank_ring.rs` | lanes are records of the two owners above |
| `0133E600` rotating-buffer lock | stock CPU code, runs unmodified | |

Worked examples: u16 lanes `a620096f`, slot table `4ed76c21`, default textures `db52f5c6`
(handoffs `target/wk-r197-u16lanes`, `wk-r199-slottable`, `wk-r209-defaults`).

## Per patched site of the module (census row in `target/cutcensus.tsv`)

1. **Callsite arm on one of the primitives above**: delete the retarget. The stock call runs, the
   shared owner creates the native half, stock stores the record in its engine cell. Remove the
   site's return word from the owner's precedence list (`EXISTING_ARM_RETURNS`, keyed `arms`,
   `post_shell_precedence`, sv-prim `DIRECT/INDIRECT_ADMISSIONS`) in the same commit.
   If the shared owner does not serve the arguments this site passes, extend the shared rule
   (by arguments, for every caller); never keep a per-caller arm for it.
2. **Patched load of an engine global / fence / UD2 window** that exists because the module left the
   cell or a field null or wanted to keep stock away from it: delete it. The stock instruction runs.
3. **Native pass** (the module records or dispatches real GPU work: pipelines, descriptor sets,
   draws, compute, copies): keep the pass and its hook at the engine's draw/dispatch/bind site,
   but it obtains every resource by reading the engine cell and resolving the record through the
   registry above. Private banks of buffers/images that duplicate what the shared owner now
   creates are deleted.
4. **Reader that goes on to a console call** (AGC/AgcDriver import, console context at
   `fs:[0]-0x28`, command-buffer writes): leave its patch as it is and list it for phase 3 with
   the function, the console call it reaches and the resources it binds.
   Calls into console acceleration-structure / PSR builders (`01364A80`
   CreateRetailTriangleAccelerationStructureOwner, `01366FC0` BuildRetailBlasConfigurationAndCompaction,
   `063F6350` UpdateRetailRtSceneInstances and their geometry-row writers such as `02C22A80`) are
   console producers: their cuts stay and belong to the native RT owner; they are never class 2.
5. **CPU-only declaration** (FXDB recipe, pass table, semantic ids, settings): stays.

## Rules

- No caller-identity checks, no checks on the shape of engine state in front of stock code;
  observations use `sv_core::startup_guard_log::observe_once`.
- A failure of a native step leaves the stock record without a native resource and logs once.
- CPU-written data: either the engine pointer is the native mapping, or one refresh hook at the
  engine's own unlock/flush point re-uploads (see the slot table).
- Delete what becomes unused: exports, IAT names, `arch-exports.tsv` rows, tests of deleted arms,
  whole modules and installers when nothing is left.
- Acceptance per branch: `cargo check --release --workspace --tests`, stage gate green
  (0 mismatches, no unresolved imports), cut census before/after, and a boot by the integrator
  that reaches at least the previous stop.
