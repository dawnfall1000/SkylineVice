# Renderer cut rework: primitives own every caller

Status 2026-12-08: decided, phase 1 in progress.

## Why

Census of the staged image against the stock image (`tools/census/cut_census.py`,
output `target/cutcensus.tsv`): 4276 patched sites.

| kind | sites | meaning |
| --- | --- | --- |
| RIP-relative load of an engine global | 2002 | per-site fences/readers on a cell whose object we replaced |
| `call` to an engine function | 1359 | callsite arms; 173 at `0135DB40`, 169 at `025D58D0`, 105 at `0386A690`, 52 at `01BC6540`, 35 at `014C9990`, 19 at `02C1F370`, 13 at `0386BC10` |
| other / prologue | 915 | |

492 of them have a UD2 in the thunk.

The same few resource primitives are hooked once per caller, and even the shared
owners of those primitives admit by caller return word (`ADMITTED_CALLS` in
`startup_prim_grid_roots`, `admitted_caller` in `startup_prim_keyedtarget`,
`return_admitted` in `startup_prim_texfamily`). A caller that is not on a list
gets a stock console record without a native resource, or a dedicated module
replaces the call and leaves the engine object null, and then every reader of
that object needs a fence. Each new game state reaches a caller or reader that
is not on a list. That is the stop class of 2026-12-08 (u16 lanes `0E4B53C8`,
slot table `0B10CAD8`, cascade-shadow owner `0BE846A8`).

## Rule

1. A resource primitive has one native owner that serves **every** caller.
   Admission is by the primitive's engine arguments (count, stride, kind,
   format, extent, flags), never by caller identity.
2. The engine's CPU object is always real and stock-shaped: the stock
   constructor runs or is reproduced field for field, including the legacy
   descriptor slot (the pools exist natively since `224086e`, so the pop and
   the descriptor words are plain CPU code). Native code never reads those
   descriptor words.
3. The native resource is keyed by the engine object (record, aux view) in one
   registry per primitive. CPU-written data lives where the engine writes it:
   either the engine pointer is the persistent mapping of the native buffer, or
   the primitive's unlock/refresh point re-uploads.
4. Arguments the native half cannot serve: the stock primitive runs unchanged
   and the case is logged once with the arguments. No trap.
5. Readers are lowered at the shared choke points (bind builders, draw and
   dispatch recorders) by looking the engine object up in the registry. A
   module that needs a particular resource (a native pass) resolves it through
   the registry from the engine cell; it does not own the creation call.
6. Loads of engine globals are not patched.

## Phases

1. **Universal primitive owners** (one worker per primitive, shared files only):
   `025D58D0` typed grid buffer, `0135DB40`/`014CCAA0` raw and sampled buffer
   views, `0386A690`/`01BC6540`/`0386BC10` keyed targets and transient buffers,
   `01BCBCD0` family texture backing/view. `014C9990` and `02C1F370` already
   accept any caller. Existing callsite arms keep precedence during this phase.
2. **Module migration** (one worker per dedicated module family): delete the
   callsite arms and the global-load fences, resolve the module's resources
   through the registries, keep only the native pass itself. Order follows the
   loading path, starting with the families that trap today (handoff
   `target/wk-r197-u16lanes/handoff.md` section G, cascade shadows C16/C17).
3. **Readers**: the remaining direct readers that reach a console call get an
   owner at the bind/dispatch primitive they converge on.

Progress is measured with the census: callsite arms per primitive and
global-load patches go to zero.
