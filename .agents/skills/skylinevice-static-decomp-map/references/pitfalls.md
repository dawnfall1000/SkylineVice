# pitfalls

## Pitfalls

- When a census shows the fix is structural (thousands of sites share one missing object or one
  boundary in the wrong place), write ONE designed root fix: move the boundary to where the cause
  lives, put it in `docs/design/`, and steer the running maps to produce what it needs. Do not offer
  the user a menu of options or a cheaper interim workaround; the user rejects alternatives that
  leave the cause in place ("No alternatives. A proper designed solution"). Check the design against
  the project goal first: the goal is replacing the renderer at the engine side, so any object the
  renderer owns (its context, its command state) is replaced with it, not supplied to title code.
- Keep IDA, the text export and the pseudo-C dump in step: every canonical name batch ends with
  `export_db.py` into `_decomp-text/ps5-retail` (committed with the new pin), a re-dump of every
  function whose name or comment changed plus their callers into `target/pseudoc`, and a refresh of
  the pooled query copies `target/rdecomp/db/0..7`.

- A native owner that replaces a stock lookup or declaration (effect registry, declaration groups)
  must also store its result into the stock global the consumers read; an arm whose rejoin jumps
  past a stock block must replay that block's title stores (e.g. a copy of effect cells into a
  second table). Otherwise later consumers read null far from the arm: grep every xref of the
  stock destination (`qpool.sh x:<global>`) and check the arm covers each writer.
- A dispatcher that lets a job body run stock still owns the job's completion tail: the stock tail
  closes spans on the renderer context, so route stock-run bodies through the same native tail.
- Never block (sleep/poll a pipe) inside a vectored exception handler to flush logs: it runs on
  the faulting thread mid-dispatch and hung the title; flush synchronously at the refusal site
  (`log_now`) instead.
- Identify a frame callback's role from its registration gates and body before assuming it renders
  the world: a second callback can be a UI-only output frame selected by lifecycle flags.
- Globals whose only writer is `InitializeAgcDeviceState` stay zero on PC. When an agent reports
  "no writer found in crates/ or tools/", read the writer and decide: run the stock leaf, or
  initialise natively.
- Hex-Rays fails on the giant job bodies (main view, post chain, deferred-op drain, pass runner).
  Tell agents up front to fall back to a disassembly call scan and to mark order as code order,
  not execution order.
- Vtables filled by relocation read as zeros in the static database; slot targets must come from
  the ELF RELA table. Code that compares a slot against a known method address inlines that body,
  so a vtable-only hook misses the inline copies.
- Existing names can be wrong (`*ComputeDispatchStateFlush*` on phase jobs; the two context
  wrapper vtable names look swapped). Agents propose aliases with evidence; nothing is renamed
  outside a canonical batch.
- Verify the original ELF bytes before classifying a named return stub as CPU-safe: a misleading
  `ReturnZero` analyst name can hide `INT 41; RET`. A relocation proves the target address, not its
  behavior. Distinguish bare RET, explicit empty branch and trap-stub native-owner gap in receipts.
- Inventory every ingress side publication before calling a queue snapshot a completed-ingress epoch. A shared float reduction can be consumed/reset by a separate phase camera hook; preserve both consumer intervals and prove actual selected callback callers, rather than resetting all state with queue counts.
- Recover indirect cold-call identity from the original slot load and branch target, not pseudo-C block order: adjacent aggregate-result getters can have reversed out-of-line call-site order. Preserve RDI=output/RSI=receiver ABIs. Classify cold allocation paths by their CFG rejoin relative to reset, not their larger numerical addresses; a lock before INT41 can block even when the following trap is fatal.
- Recover selector flag writers independently of phase names: a common begin helper need not zero
  a flag its callers later read. Profile scope exit may restore current while deliberately clearing
  fallback; overlapping word stores must be decoded bytewise before designing native scope tokens.
- Module ranges in the rmap are coarse; a function in `render.sky` or `BillboardDepth*` may be
  lighting or meshlet work. Classify by body, not by range or caller name.
- Agent summaries are leads. Before briefing a worker, confirm the key fact yourself with one
  `qpool.sh` read and one grep of the installers.
- A worker brief stays a finished diagnosis: if no existing mechanism does what the change needs,
  the worker stops and reports instead of inventing one.
- Workers refuse briefs that ask them to find a cause ("determine why X is refused", "confirm or
  refute"), and the user-set hook flags them: diagnosing a failure is the orchestrator's job. Do it
  yourself with the offline tools (`exec_probe`, `disasm`, pseudo-C, objdump), then brief the fix.
  Read-only fan-out is still fine when the deliverable is a map or spec of code (classify every
  site, write the contract of a function), not the cause of a specific failure.
- Layered fixes (converter classes, refusal chains) go back to the same finished worker with
  `delegate_task action=continue` and the next finished diagnosis: it keeps its worktree, census
  scripts and context, so each layer costs one short brief instead of a fresh ramp-up.
- Widening an owner from a few call sites to an import or primitive also widens its existing
  refusals to every caller. Read the owner's `ensure!`/`bail!` list before the first boot and decide
  per case: keep only those where the alternative is a console packet reaching the base or a wrong
  native result; say which ones were kept and why.
- A static map of game-core state ends in ranked hypotheses, each with one cheapest probe. One
  probe round per hypothesis is the budget; after two refuted hypotheses stop booting and go back to
  the code (next bullet). Changing one probe per boot round and reading crashes is start-fail-fix
  with a tracer attached, and the user calls it out as exactly that.
- When the fault is in game-core code the title also runs fine on the stock base, audit OUR side
  statically before probing further: one read-only agent inventories every place the native runtime
  or an installer thunk makes the title allocate/free, writes into title memory from a host thread,
  or builds an engine record by hand, and gives each a verdict against what stock does with the same
  object (model: `docs/engine/native-heap-touch-audit.md`). Hand-built engine records are the prime
  suspect: diff every field the native builder writes against the constant the stock constructor
  writes in the pseudo-C (an embedded sub-record marked with the flag word of a separately allocated
  one makes the stock destructor free an interior pointer; the symptom is a heap fault far away).
- Probes on hot paths (every heap free or allocation) slow the title enough to stall loading and
  change which path it takes: the boot looks black and silent to the user and its crash statistics
  mean nothing. Never arm them on a boot the user is watching, and never report crash frequency
  from such boots. A probe on a rare site (a provider callback, a registration) is cheap. svtrace probe expressions have no `fs`
  register: to see a thread-local value (current allocator, scope), probe inside the callee right
  after it loads the TLS field into a register, and select the caller with
  `if=u64[rbp+8]==0x9<return VA>` (after the callee's `push rbp; mov rbp,rsp`).
- Run probe boots in threes and triage by frequency: an intermittent build dies at different sites
  per boot. Tabulate fault pc, owning function (nearest name in `_decomp-text/.../names.tsv`) and
  count; fix the most frequent stop first, and match rarer ones to earlier crashes by register and
  stack shape (same `rcx`/`rbp`/`rsp` = same thread and path) before calling them new.
- A hypothesis the probe refutes is reported as refuted in the same message as the new lead; do not
  keep probing a site the last boots no longer hit.
- svtrace allows one probe per site, and refuses a site whose patched bytes contain a branch target
  (`status: refused` is the only line in `probes.jsonl`). Check the line count after the first boot,
  and move the probe a few instructions earlier (or onto a rip-relative `lea`) rather than spending
  the remaining boots on a dead probe. Put condition and dump in one probe: `if=` on the bad shape
  (e.g. vtable high dword `!= 9`), `hex[...]` of the object and the bytes before it.
- When a refusal stops a boot and its message does not say which condition failed, the fix brief
  includes logging the full description once; a shape check that hides its inputs costs a boot per
  question.
- Commit join outputs and docs with named paths (`git add <dir>` then `git commit`), never
  `git commit -a` in `D:/SkylineVice`: other sessions edit that tree, and sweeping in half of their
  work (a `mod` line without its file) breaks every fresh worker worktree. If it happened, take the
  files back out of history without touching the working tree:
  `git restore --source=<commit before> --staged <files> && git commit`, then tell running workers
  to merge main. When the main tree holds another session's uncommitted edits, integrate and boot
  from a separate worktree (recipe below).
- Worker briefs forbid `git stash`: the stash list is shared by every worktree of the repo, and two
  workers stashing in the same second swap each other's uncommitted work. After such an incident
  verify each branch tip with `git show --stat <branch>` before merging.
- A test filter that reports `0 passed; N filtered out` matched nothing: the tests did not run.
  `integrate-boot.sh` splits filters on spaces and treats `crate:filter` as a crate prefix, so a
  filter containing `::` or a module path is misparsed; pass a bare substring of the test or module
  name and rerun by hand when a filter came back empty. By hand, several bare filters run in one
  invocation: `cargo test --release -p skylinevice-arena-host --lib -- caster depth_lists cascade`.
- `#[ignore]` mounted-shader tests read the archive through `SKYLINEVICE_SHADERS_RPF` (point it at
  a dump that has an extracted `shaders.rpf`; a dump holding only `.pkg` files fails with "open
  ...shaders.rpf"). When such a test fails only on its final "<row> not found in the archive"
  coverage check, every per-row assertion inside the loop already passed: the failing row names the
  wrong owner (a pass shared by several effects, an alias pixel stage), so fix the row, not the
  derivation.
- When a merged worker's new unit test fails, decide fixture versus production from the stock code,
  not from the test: read the stock switch, mask or constructor the test encodes. Engine constant
  lists (format codes of a switch, depth-format bitmasks, flag words) must be copied from the
  pseudo-C case labels or bit positions and cite the lines; a list typed from a spec is the usual
  production bug a test exposes. When the corrected list then trips another assertion, check
  whether the refusal is legitimate (e.g. a lane-swizzled format a texel buffer view cannot
  express) and make the test assert the named refusal instead of widening the code. Fix such
  integration-level test and constant errors on the integration branch yourself.
- Shared `CARGO_TARGET_DIR` artifacts can come from another worktree even after editing a new module. Touch the changed crate roots (`src/lib.rs`) as well as edited modules before a compile-only check, and inspect Cargo's output for a real rebuild; a `Fresh` report whose dependency record omits the new module is not validation. Keep logs in the private worker directory and never clean the shared cache.
- Review worker replays of a replaced interval against the stock disassembly of the WHOLE
  interval: stock often loads a callee-saved register there (e.g. `lea r14,[lock]`) that the replay
  and the continuation still use. A replay that assumes the register is set faults on the first
  boot; grep the interval for every register definition read after the rejoin.
- Before accepting a new `ensure!`/`bail!` on a struct field, read the field at every constructor:
  a flag named like a state can be a capability (`Recording::dynamic_rendering` is `true` on every
  frame recorder, not "a rendering scope is open"), and a refusal on it refuses every call. Fix the
  sibling sites that test the same field in the same pass.
- A worker's "cargo check passes" is a self-report: the stage-gate build is the check. When a
  branch adds a field to a shared struct, grep every constructor of that struct across the crate
  before the gate (`grep -rn "Frame { " crates/<crate>/src`); a one-line miss is fixed by the
  integrator on the integration branch, not sent back.
- Heap-lifetime faults (free of a block no allocator claims, call through a garbage vtable): probe
  the allocation/free pair at the failing site with every pointer logged (new, old, capacity, old
  block's header and page header) plus the owning object's destructor (object and all its owned
  pointers), then replay `probes.jsonl` offline as a live-set: an `old` not in the set, a `p`
  returned while live, or a cross-thread free names the mechanism. The probe before the free also
  fires in the crashing call, so the crash run carries its own evidence; keep the lifetime probes
  armed on every boot until one crashes there. Read the reset and destructor paths statically
  first so the probes only cover what the code does not already rule out.
- Report to the user in findings and dispatched fixes, with what was not walked listed plainly; do
  not end the turn on the join alone while complete diagnoses are sitting in it.
