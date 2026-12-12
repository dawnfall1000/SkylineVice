# Native thread render state: where the Vulkan renderer attaches for world geometry (design, 2026-12-10)

Amends [renderer-context.md](renderer-context.md) for the 68 MIXED functions and the model draw path.
Evidence: static maps `E1..E14` of wave te3ff (`docs/engine/world-draw-path/`), the context map
(`docs/engine/renderer-boundary/`), `tools/census/state_block_frontier.py`.

## Problem

The 2026-12-09 design put the cut at every call from game core into the renderer and declared all
1,321 context-touching renderer functions dead. Two days of work on that base produced job owners and
decoders that log and skip every draw. The reason is in the context map itself: the boundary runs
*through* 68 MIXED functions. The world draw path is exactly that case:

- a phase job (types 67..77) runs the title's per-phase render lists through `000AF2A0`;
- each list entry is a render proxy whose vtable slot 6 draws it (`06344EB0`, `0634FFD0`, ...);
- the proxy code and the model drivers under it (`06345A20`, `002D7A50`, `002E88C0`, `0031E420`, ...)
  are game logic with renderer state stores inlined: state ids, slot tables, vertex streams,
  declaration, index object, linked pass. `06345A20` alone has 72 such stores.

Replacing those drivers "whole" means rewriting about 20,000 lines of the title's scene traversal by
hand. Cutting every inlined store means several hundred patch sites. Neither was built.

## What the code actually does with the context on this path

Scanner result (`state_block_frontier.py`, roots = the 26 slot-6 bodies and slots 16/17):
270 functions are reached before the first console access; 220 of them touch only engine state or
nothing. What they do with the context:

1. **Engine state stores and reads**: slot tables `+0x40..+0x7080`, record tables, dirty words,
   linked pass, declaration, streams, state ids, targets, viewport, scissor, user-data dwords
   `+0x1E6A8`. This is the CPU half of the renderer's front end. Nothing in it is console specific.
2. **The post-draw credit check** (106 inlined copies): reads `+0x12118`, `+0x12138`, `+0x1213C`,
   `+0x12140`, and calls the rollover only when command space is used up. Disassembly `002EA358`:
   with zero credit words the branch at `002EA38D` skips the rollover.
3. **The old-record release** (inlined with every slot bind): appends to the release list
   `+0x12180/+0x12188` only when the per-slot record table `+0xE780` holds a record.
4. **One import**: `sceAgcCbSetShRegisterRangeDirect`, right after the same value was stored in the
   user-data mirror `+0x1E6A8` (e.g. `002E9C23` then `002E9C78`).

Console command encoding starts only at about 40 functions: the draw and dispatch emitters
(`0008DF30`, `0001F280`, `0006E830`, `00300190`, `000115B0`, `00014620`, `00071980`, `00920B80`), the
transient publishers that take memory from the command buffer (`00090520`, `00090C10`, `08535B30`),
resource-access bookkeeping (`0023F890`, `0023CC20`), the flushes, and the visibility mode 1/2 arms.
List: `docs/engine/world-draw-path/frontier-proxies.tsv`.

## Design

1. **The native renderer owns a per-thread render state block** with the title's layout for the
   engine-state fields (class `engine` in `fields.tsv`). It is the renderer's CPU-side state, and the
   Vulkan back end reads it directly.
2. **It carries no console state.** The DCB and ACB sub-objects, command backing, segment records,
   descriptor arrays, deferred-operation records and hardware-state cache are never initialised. No
   command memory exists. Code that encodes console commands cannot run on it without faulting at the
   first packet write, so a missing native owner is a loud stop at a named function, never silent
   emulation.
3. **The cut is the console frontier**, found by the scanner, not by boots:
   - draw, dispatch, copy and clear emitters: native Vulkan recording from the block's state;
   - transient publishers: native per-frame arena, same record shape, so the stock binds that follow
     keep working;
   - bookkeeping: native resource-access declaration;
   - AGC imports: owned at the PLT entry (plain-value arguments, one owner for every caller).
4. **Title code above the frontier runs unchanged**: render proxies, model drivers, material binds
   (`002EBB00`), per-item binds (`002E2040` mode 0), state helpers, target selection (`011EBD40`,
   `011EB9D0`). No patch sites in them. The visibility mode table stays pinned to 0 (direct draws).
5. **Scope.** The block is installed at `[fs:0]-0x28` only while a native job owner that needs it
   runs, and the previous slot is restored afterwards. On Kyty the arena DLL reads the current
   thread's TCB directly from the GS slot supplied by `skylinevice_kyty_tcb_gs_offset`. Cache
   the export only. The PE loader TLS array plus 1340h applies to AnyPS5. The [scene target
   trace](../engine/boundary-coverage/world62.md) shows where those addresses diverged.
   Everything built on a null context since 2026-12-09 keeps its
   behaviour outside that scope. Phase jobs themselves stay native owners (their bodies contain
   console work: deferred-op flush, target prepare, ticket waits); they call the title's
   state-only helpers and run the lists with a native port of the `000AF2A0` loop.
6. **Completeness check before a boot.** `state_block_frontier.py <roots>` lists every console
   function reachable from the owners' roots. Each row is owned, proven unreachable on the taken
   path (with the branch condition), or a scanner false positive with the reason. The boundary
   census (`boundary_coverage.py`) keeps its role for the null-context paths.

## What this is not

- Not the "CPU-side context with a scratch arena" dropped on 2026-12-09. That option let the title's
  console encoding run and threw its output away. Here no encoding runs and no output exists.
- Not a port of console structures. The block is state the native renderer needs anyway (what is
  bound, which pass, which targets); keeping the title's layout for it is what lets 220 functions of
  game logic run without a single patch.

## Order of work (wave te3ff)

1. State block, scope, PLT owner for the user-data register write.
2. Native owners for jobs 69, 70, 71 (opaque lists `+280/+320/+360`) with the list loop.
3. Draw emitters on the block: generic pipeline provider for FXDB-lowered world passes, classic
   vertex-stage draws and meshlet (NGG) draws; vertex formats; vertex/index usage on geometry buffers.
4. Transient publishers and bookkeeping.
5. A debug view that presents a selected scene target, to judge the G-buffer by picture before
   lighting exists.
6. Then: jobs 72 (terrain), 73, 75..77, 67/68, 74, lighting, and the pass interpreter `0009B250`.
