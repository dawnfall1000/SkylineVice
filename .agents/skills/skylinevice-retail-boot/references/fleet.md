# fleet

## Keep the fleet wide (user correction)

- Workers never run tests (user order): no `cargo test`, test executables, GPU/Vulkan/window/audio fixtures, overlay-fixture or title launches. Put this line in the shared package file and every brief from the start, not as a mid-round steer: compile with `cargo check`/`cargo build` (CARGO_BUILD_JOBS=2), run only GPU-free Python checks, and list the exact test commands in the handoff. The parent runs tests once at integration, serially. Reason: arena-host lib tests open Vulkan 'WSI lifecycle probe' windows, and 16 workers running them at once overloaded the user's machine. If windows appear anyway, kill the `skylinevice_arena-*.exe` test binaries by PID and steer every live worker.

- A live debugging session by the parent is no exception. While the parent runs launches and reads dumps, every finding that opens an independent question (a title-side gate to decompile, a provider behaviour to read, a broken hook, an ingest that can already run on captured data) goes to a worker in the same turn. Write the measured facts once to `target/handoff-<topic>.md` and point every brief at it. The user asked "What happened to subagents??" after the parent debugged alone for a long stretch.

- Never leave a boot unattended: run `tools/boot/boot_watchdog.py --batch NAME --stall 75 --kill` beside every boot. Frames keep presenting during a worker hang, so the user must never be the one to notice it. Merge-gate-boot procedure, stop reading, hang stacks and deadlock patterns: `references/integration-and-boot-cycle.md`. Watchdog pitfalls (preflight PID, owner-line loops, per-buffer driver allocations): `references/watchdog-pitfalls.md`.
- Boot gate = merged build + tests + `NO_BOOT=1 cycle.sh` + `tools/census/boundary_coverage.py` showing no UNCOVERED game-core -> renderer edge on the milestone path without an owner in the batch. A boot that stops at an edge the census already listed is a process failure. A boot stop goes to one worker as a class (every caller of the faulting primitive), with census packages dispatched in the same turn.
- Never go silent during long parent-side work: post a two-line status before a long merge/test stretch and after each stage (merged, tests, cycle, boot launched), and answer a user ping at once with what is done and what is running.
- Do not shrink to one worker on the current stop. When a boot stops, give the stop to one worker and, in the same turn, assign the remaining census work packages to parallel workers: row tails, later rows, post-group, reader choke points, UI, frame, audio and the IDA batch. Aim for 10-40 workers (40 slots exist) split evenly between Codex and Claude, each with its own files, routed by the model-routing ladder (Scout: census/joins, Explorer: read-only maps, Implementer: one diagnosed owner, Senior: cross-module/thunks, Reviewer of the other family: the integrated batch). Integrate all of them together and boot once.
- The rule applies on every short reaction turn too, which is where it slips: each worker completion (full or partial) is a dispatch point. In the same turn, send every open item from its handoff ("not implemented", "remains open", "next cut", "likely next stop") to a new or running worker, keep the Codex/Claude count balanced, and steer running workers whose scope the result changed. Never end a reaction turn with work known and unassigned.
- Writing "I'm dispatching N more now" and ending the turn without the `delegate_task` call is the same failure as narrowing, and it drew a harsher correction than the narrowing itself. No apology, no promise: the first action after the user says the fleet is narrow is the dispatch call, and the reply afterwards states only what was dispatched.
- When a long model/API outage interrupts workers (statuses `interrupted`, `action='list'` empty, some handoff files already written), check which `target/handoff-*.md` exist, then re-dispatch each missing one as a fresh worker whose goal repeats the full brief plus "a previous attempt was interrupted: check its wk dir, owner files and scratch first and continue from it". `action='continue'` only works while the worker is still listed.
- Dispatch before you talk. When the user points out the fleet narrowed ("one agent again?"), the reply is the `delegate_task` call itself, with no prose promise and no apology ahead of it. Waiting on one or two running workers while a boot, a handoff or a stop report is on screen is the narrowing: before ending any turn, list the running workers (`action='list'`), count how many census packages have no worker, and fill to 10-20 with a balanced Codex/Claude split. A boot launched by the parent never replaces worker dispatch; both happen in the same turn.
- When a delivered fix overlaps a running worker's scope (e.g. one worker removed the stops another was asked to implement), steer the running worker to the remaining part and hand it ownership of the finished worker's files. Duplicate implementations of one producer collide at publication.
- Count every live worker (harness, script, restructure and stop workers together) against the 20 ceiling. With about 25 live workers each spawning shells and builds, the host ran out of process slots (bash `fork: Resource temporarily unavailable`) and the orchestrator died with every worker. Tell workers in the context to avoid many parallel shells and shell sleep loops, and recover the fleet by re-dispatching each killed worker with its worktree path, branch, base hash, dirty files and last result in the goal, so it continues instead of restarting.
## Supervising the Hermes Kanban board

The board (`hermes kanban --board native-renderer ...`) runs long autonomous task chains that drift
into proof/evidence work. Audit it against the goal, not against its own receipts:

1. `hermes kanban boards list`, then `hermes kanban --board <slug> list` (running/todo/triage).
2. Measure output that matters since the last audit: `git diff --shortstat <base> main -- 'crates/**/*.rs' 'tools/title-startup/installers/**/*.py'`
   (real code) versus `-- crates docs` (evidence); newest `target/ps5-kyty-*.log.err` and
   `target/*-frame.png` (last boot, did it capture a frame); `git merge-base --is-ancestor
   integ/<round> main` (does the board build on the current renderer).
3. Check canonical IDA tracking: newest `tools/ida/batches/*`, the pin in its README, and
   `git status --short _decomp-text tools/ida/batches docs/engine/metadata-*` (uncommitted export =
   batch not finished).
4. Steer with one directive comment (`hermes kanban --board <slug> comment --author orchestrator <id> "<text>"`,
   text from a file) on the goal task, the integration task and every running task: state the
   measured gap, stop proof-only tasks not blocking an implementation, name the base branch and the
   work list, restate the boot gate and frame-PNG reporting. Comments reach a worker only when it
   next reads its task context; block or archive proof-only tasks if they must stop at once.

- If the orchestrator restarts, running workers die with status unknown but keep their conversations and partial files. Resume each with `delegate_task(action='continue', subagent_id=...)`, naming the files it already wrote and any tool error it hit, instead of respawning from scratch. A steer to a worker that is no longer live fails; check `action='list'`, and if its handoff file exists the result is only pending delivery.
