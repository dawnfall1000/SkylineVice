# Renderer static decompilation (2026-12-09)

Forty read-only passes over the retail renderer: 33 bottom-up chunks over the 217 functions that call
an AGC / VideoOut import (2,445 call sites, 101 imports), and 7 top-down walks (phase, lighting, post,
water/sky/particles, UI/present, grcore, resources).

| File | Content |
| --- | --- |
| `renderer-map.tsv` | joined table, 500 rows, one per function: operation, engine inputs, console outputs, callers, engine producer, coverage, native plan |
| `names-queue.tsv` | 460 historical proposals processed by r340 (`fd329bec`, 2026-12-09): 383 exact names, 75 preserved aliases, one non-address field-map note excluded, one rejected `BeginRenderPhaseJob` at 011E6BB0 (actual begin 011F6070). Do not replay; 28 rows retain alternative roles |
| `ctx-interface-slots.tsv` | the two 96-slot context-interface vtables `0A3DC2C8` / `0A3DC5E8` |
| `chunkNN.md`, `top-*.md` | narrative per pass, with layouts |

## Scope and later corrections

This is the 2026-12-09 static map, not current installer coverage. Batch r340 synchronized its queue; the [2026-12-11 reconciliation](../metadata-reconciliation-2026-12-11/README.md) records later queues, corrections and exclusions. Existing meaningful names are preserved with source-qualified role aliases.

The [renderer-context design](../../design/renderer-context.md) supersedes the discovery-era recommendation to run renderer bodies or supply never-filling command scratch. The renderer, including console thread context, is replaced at the game-core boundary; stock CPU leaves run only where independently proved safe. The later [boundary map](../renderer-boundary/report.md) and [native specs](../native-renderer-spec/) extend the walk without implying all implementation/lifetime frontiers are closed. Counts and “missing owner” statements below describe the original census.

## What the original map said

1. **The frame is a job queue.** World rendering is 51 enqueue sites on `RenderJobQueue` (`0E6B70A0`), job
   types 1..90. Type 1 is `MainViewRenderPhase_ExecuteJob 0369E590` (130 KB), which orders every lighting,
   SR, probe and weathering pass. Post is one function, `RenderFrameWithTemporalReconstruction 03837D00`.
   Their discovery-era stock-running recommendation is superseded by the renderer-context boundary above.
2. **Most console calls carry no engine meaning.** Of 2,445 sites: 517 write shader registers, about 720 are
   the inlined command-segment rollover (Nop, Jump, CondExec, patch), 145 are `CbReleaseMem` label writes
   (frame-progress markers and phase tickets). Only 217 sites are patched today, almost all ACB.
3. **Label writes and waits belong at the import.** `CbReleaseMem` (145 sites, 7 patched), `AcbWaitRegMem`
   and `DcbWaitRegMem` take plain arguments (label address, value). One owner at the PLT entry serves all.
4. **Draw and dispatch belong at the engine primitives**, not the import: the arguments there are already
   console-encoded. Missing owners, each serving every caller:
   - indirect draw (`000115B0`, `00014620`, `0006B7D0`, `00071980`, `001279C0`, `002C73E0`)
   - compute dispatch (`00920B80` 122 callers, `00923CB0` 112 sites, flush `002E08E0`, ACB twin `00B76890`)
   - transient constants and buffer views (`00090520` 146 callers, `00090C10`, `000FC310`, ctx-iface `+0xB8`, `+0x118`)
   - technique pass list (`000AF2A0`, about 46 sites)
   - model geometry (`002D7A50`, `002DD270`, `002E2040`, `002E88C0`, `002FE400`, `00313920`)
5. **Segment rollover belongs to the replaced console renderer.** Historical sites include
   `DcbOutOfSpaceCallback`, `011F7180` and the inlined copies; do not supply a dummy command arena.
6. **Visibility mode.** `0E3D1D30[thread]` picks direct draw (0), compute compaction (1) or indirect (2);
   only writer `SelectRetailVisibilityBufferTechnique 0411BC30`. Mode 0 needs no indirect path.
7. **Ray tracing.** Every build, refit and compaction path converges on
   `RecordRendererAccelerationStructureBuilds 063F4480` through ctx-iface `+0x2E8/+0x2F0/+0x2F8`. One adapter
   there feeds the existing Vulkan owner; nothing below it is ported.
8. **Open risks found.** DCB packet-size words (`0E3BECF0` and eight more, read at 137 sites) are written
   only by the console device init, which does not run on PC. The two context-interface vtable names look
   swapped (`0A3DC2C8` runs ACB code). Typed deferred operations 0, 1, 3..6 in `000227E0` are not decoded.

Not walked: the body of `0369E590` beyond its call sequence, 614 lighting functions in
`069941F0..06AC6540`, most of water `06150E20..0617B880`, the sky dome and ptfx per-frame draws.
