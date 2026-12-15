# Silent stall under Kyty (frames present, window black, no fault, no refusal)

The integrator finds the cause personally (user rule: "You are here to find the Issues. You can send Agents to fix them", and to implement missing features). Do not hand the diagnosis to a worker and do not guess from the thread list. Dispatch one worker per issue only once the issue is named with addresses and live values.

A survey that ends in `watchdog-breakpoint trigger=idle` only means no debug event for 120 s. Read `POSTGROUP_FRAME_GATE` in the log: an advancing `epoch` means the title is rendering and merely waiting on game state.

## Procedure

0. First establish that it IS a stall: boot the stock Kyty reference (`references/stock-kyty-ground-truth.md`) and compare game state, mode bytes, movie state and the main-thread loop site. If stock shows a picture in the same logical state, the title is idling at an input screen and the problem is a missing draw path; skip the wait-chain walk below and diff draws/probes instead. A long wait-chain analysis built on "the page is waiting" was wrong once exactly this way.
1. Boot plain (no `-Survey`), long `-TimeoutSeconds`, in the background, so the process stays alive for inspection and the user can watch the window.
2. Read live memory without a debugger: a small ctypes `OpenProcess`/`ReadProcessMemory` script (dump an address; scan committed heap `0x1000000000..` for a qword such as a relocated vtable pointer `0x900000000 + ELF`). Title image base under Kyty is `0x900000000` (ELF VA 0).
3. Short debugger probes on the live process: `cdb -pd -p <pid> -cf <script>`; `-pd` lets the title survive when cdb is killed by `timeout`. End scripted probes with a counted breakpoint on a hot site that runs `qd`, or rely on `timeout` + `-pd`.
4. Trace from process start when lifecycle order matters: `run-kyty.ps1 -CdbScript <file>` arms the script at arena-DLL load (ELF mapped, absolute breakpoints valid). Startup reaches the wait in ~15 s, so attaching by pid afterwards misses enter events. Put `sxd av` / `sxd ii` first and end with `g`. Check new breakpoint addresses against the stage's `*-app-windows.tsv` so none sits in a patched window.
5. Walk the wait chain backwards, one dependency at a time, confirming each link live before reading more code: waiting loop -> the cell it polls -> every writer (IDA xrefs) -> breakpoint the writers (zero hits proves which producer is missing) -> the object whose transition calls the writer -> the state field blocking that transition -> its loader/request list -> the one child not in the done state.
6. Private IDA: one generic query script (decompile / xrefs / disasm by address list) against a `retail-ro.i64` copy; reuse a finished worker's copy instead of copying 1.6 GB again. IDA shows vtables as zero: resolve slots from the ELF RELA table (`R_X86_64_RELATIVE` addend per slot).
7. Type hashes and effect keys are joaat: hash names already printed in `.err` (`effect registry: served '<name>' (key ...)`) before guessing class names.

## In-game world frames present but stay black

If the log says `world frame presented without a terminal write (job 30 not native) ... presented the primary lease cleared at the job-62 begin`, nothing wrote the primary output. `RenderFrameWithTemporalReconstruction` 03837D00 (the post chain) has three callers; list them from the `// callers:` header of `target/pseudoc/03/03837D00.c` before reasoning about any one gate (Zword's decompile of a single caller hides the others):

| caller | when it runs the chain |
|---|---|
| job type 15 `RunRetailSecondaryTemporalReconstruction` 011F5B30 (call 011F5D78, view `*(u32*)(a1+8)`) | every in-game world frame: the normal path |
| job 30 `02DA4F70` (call 02DA50E4) | only when `[a1+0x15D4] & 3 == 3`; bit 0 is byte `[[AFAB5B0] + 0x10 + (thread != owner)]` from 0163C060, which `RenderPhaseSchedulerTask_221210` 06221210 sets only while a render suspend is active, so it is clear in normal play exactly as in stock |
| regular callback 0113C130 (call 0113D6E1) | lifecycle mode 5 of the regular frame; not the world-frame path (job 62 ... job 64) |

So grep the log for `unowned render job skipped ... type 15` first: the frame-graph dispatcher skips every job body without a native owner, and a skipped job 15 alone leaves every world frame black. Never force job 30's flag bits. General rule: when a shared producer never runs, enumerate all its callers and check each against the dispatcher's unowned-job lines before mapping one caller's gate.

Once job 15 has an owner, the next line to read is `native post: RunRetailSecondaryTemporalReconstruction (011F5D7D) view N: ... omitted by name ... output passes [PO-..] have no native recorder`: the chain refuses as a whole while any output pass (one writing the colour the final composite samples) lacks a recorder, so frames stay black until those recorders exist. Map those passes call by call (seq, callee, gate globals, effect/technique/pass, sources and destination cells, constants source) with one data-gathering agent per pass before briefing recorders; the contracts' open items (which call writes the selected output, slot semantics, per-call technique choice) are what such briefs need. Brief the recorders as one `SiteRecorder` per tsv row (`chain.rs::register_site`): a `RefuseOutput` PO passes preflight only when every row has a site, and each site evaluates the stock gate from title memory (false: `Ok(false)`, gate inputs logged once), records through an existing recorder when the gate holds, or returns a named refusal when no native owner exists. Tuple swaps follow the stock sites, never call counts. In world frames the final copy into the selected primary is PO-27 seq 195a (`012DE6D0` relative 25 or 32, skipped when source equals the primary).

## Known chain: streaming requests behind a refused record

Game state 3 with a 33 ms main-thread sleep loop is also the normal idle of the first input screen (stock shows it with the same values), so that loop alone proves nothing. Movie state 13 is the failure state; a movie child counts as loaded at state 11 plus a frame-texture bank condition, and the boot movie sits at 11 without decoding in stock too. The page's composite loader needs every child request in state 2. Children include UI video-layer movies (Bink): movie slot array, state byte at object+452, needs 9 -> 10 -> 11. State 9 needs its plane records (table of 48-byte records, state byte +20) at 2 or 3; those are streaming requests for type-3 (physical, class-6) blocks of the plain allocation module.

Streaming request state lives in two places: the info entry (state `(word26 >> 5) & 0xF`, 5 = loaded, 4 = loading) and the alternate worker's pool node (state byte +0xA0; 5/6 = waiting in the allocate list, 7 = allocated). Dump the worker pool lists (`pool+0x64` count = allocate list): a non-empty allocate list that never shrinks means a scope is refused every pass, and one refused record blocks every request queued behind it.

After the plane requests are admitted the chain continues: movie state 11 and plane records at state 4 only mean memory exists. The stock Bink decoder (guest CPU code, stays stock; no external codec) gets its write destinations through a separate plane-map call that reads the texture's console storage field, null on native backings, so it needs its own mapping to the real CPU staging; count hits on the decode-completion site to prove frames are produced. Then come the regular-frame texture owner (4K sRGB backing with a UNORM target view), the plane-to-RGB draw guard, the UI quad guard that samples the frame texture, and the loading Timeline mode machine (suspend request) validated by the frame-scheduler preflight.

When reporting such a stall to the user, say up front which parts are stock and working (decoder, audio, files) and which renderer-side links are missing; "the video blocks the menu" alone reads as a missing codec.

## Pitfalls

- Native scratch admission rules must come from the stock producer, not from observed samples: class-6 tails have 16-byte granularity and dummy-module rows carry arbitrary byte sizes; a stricter rule refuses a legitimate record forever.
- A refusal in a hook that the worker loop retries must always be logged (rate-limited), never only under a trace env var: a silent refusal looks like an idle title.
- Fixing a blocked queue exposes the guards behind it in order (e.g. non-TXD stores with class-6 rows: drawable dictionaries, the allocation module; then shader-instance effect lookup in resource placement). Make each guard self-identifying (store ELF, vtable ELF, stream ID, hash) so the next boot names the owner to build.
- Data breakpoints (`ba`) with `gc` commands raised a stray single-step on another thread and ended the session; get the writer addresses from one or two hits, then switch to static reading.
- A controller-connect edge was not the cause here: clearing the pad latch byte re-fires the stock connect notification and proved it. Test such a hypothesis with a one-byte live edit before building a fix on it.
- The title PNG trigger file must contain a short label; an empty file is ignored.
- Environment variables exported in the persistent shell (trace switches) leak into later boots: `unset` them.
- Trim probe output (filter to the IDs of interest) before printing; a full pool or table dump floods the context.
