# The renderer context belongs to the renderer (design, 2026-12-09)

Supersedes the earlier note `inline-console-code.md` (per-copy redirection of inlined console code).

## Problem

Every renderer function in the title works through a per-thread renderer context (`[fs:0]-0x28`).
It carries the renderer's bind slot tables, shadow tables, dirty masks, bound technique and targets,
deferred-operation records and resource-access bookkeeping, and the console command state: the DCB
sub-object at `+0x12610`, the ACB at `+0x121B0`, segment pools, CondExec and patch records, labels and
tickets. The compiler inlined the console encoding into the renderer functions: 106 rollover copies,
10 ACB rollovers, 200 packet tails, 11 flush-and-dispatch bodies, 65 constant-publish bodies,
3,112 bookkeeping brackets, plus 1,367 import call sites in residual renderer code
(`docs/engine/inline-console-census/`).

On our build no context exists. Every renderer function that reaches it faults, about 1,500 patched
sites are fences keeping stock renderer code away from it, and each new world pass is a new stop.

That is the wrong frame. The goal is to replace the renderer at the engine side, and the context is
part of the renderer: it is the renderer's own state object, not engine data the game core owns.
Running the title's renderer functions over a context, real or dummy, and fencing or thunking the parts
that encode console commands, is the old approach.

## Design

1. **The boundary is where the game core calls the renderer.** The context map classifies every
   function that touches the context:
   - **Renderer:** the grcore context API, the bind, draw, dispatch, copy and clear primitives, state
     flushes, the render-phase job bodies and pass code that encode work.
   - **Game core:** code that decides what to render and hands it to the renderer (scene and entity
     traversal, draw lists, effect and material selection, resource creation requests, the frame
     schedule).

   The cut sits at the calls from game core into the renderer, at the engine-meaning arguments those
   calls carry.
2. **The native renderer implements those entry points.** Each renderer entry the game core calls is
   replaced by native code that does the same engine operation on Vulkan:
   - setting state: targets, technique and pass, binds;
   - publishing constants;
   - drawing and dispatching;
   - copying, clearing and declaring resource access.

   Its state (what the title kept in the context) is native state, keyed and laid out for Vulkan. No
   console command state exists anywhere.
3. **Title renderer code does not run.** The bodies behind replaced entry points, with all their
   inlined console encoding, are never entered. The census families are not patched copy by copy:
   they disappear with the functions that contain them. The census and scanner remain the
   completeness check: every console import site must lie in a replaced renderer function, or in a
   function proven unreachable once the entries are replaced.
4. **Game-core code that reads renderer state** reads it through the native renderer. Either the
   engine-visible fields it reads stay valid in a small title-visible mirror, or that reader is itself
   renderer code and is replaced. The map decides which, per reader.
5. **The fences go** with the renderer functions they guarded. The old dedicated owners
   (`startup_c25_post_admission.rs`, the row-180 owners) are absorbed by the native renderer entries
   that make them redundant.

## Order of work

1. Context map (`target/wk-ctxmap`): constructor, layout, binding, and the renderer versus game-core
   classification of every function that touches the context, with the call edges that cross the
   boundary and their argument meaning.
2. Census completion (`target/wk-inlinecensus2`): every console import site placed, so the replaced
   renderer function set is checked for completeness.
3. Native renderer entry points, specified from the boundary list, grouped by subsystem (state, binds,
   constants, draw/dispatch, copy/clear, resource access, phase jobs), built against the existing
   native owners (texture family, keyed targets, raw views, grid roots, image tracker, sync owner).
4. Removal of the title renderer paths, fences and dedicated owners behind the replaced entries,
   verified by the census self-check and `tools/census/cut_census.py`.
