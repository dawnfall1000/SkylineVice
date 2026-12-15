---
name: skylinevice-stock-guard-audit
description: Use when auditing stock CPU guards in SkylineVice.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, scheduler, guard-audit]
    related_skills: [skylinevice-retail-boot, verification-loop]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Check both successors of every candidate guard. Locate the first verified console dependency and distinguish it from stock CPU work. An unresolved continuation alone cannot justify a refusal.

# Stock CPU guard audit

## When to Use

Use when separating stock CPU admission from renderer-resource correctness in a SkylineVice hook.

## Workflow

Classify each actual hook disposition by the operation at its continuation, not a grep hit or the name of its validator. Track the installer thunk and Rust export together: a zero can mean stock replay, a stock nullable failure, or a terminal trap. Check the original ELF path before removing a branch.

When a mixed factory has an original initialized/empty CPU exit that precedes argument and backing reads, admit that exit before native-specific validation. Keep the cold allocation contract and refuse reallocation over an existing native generation. Use `sv_core::startup_guard_log::observe_once` with a stable site/key and avoid following extra guest pointers just for logging.

Treat writes by stock into native-owned mapped arenas as native resource writes. Do not remove their range/lifetime checks merely because the write instruction is stock. Keep correct native descriptor metadata; arbitrary caps on growable CPU tables are not hardware limits, but accepting more records must not drop any later bind inputs.

A stop is not automatically a guard: before turning a trap, a caller test or a frontier into 'continue stock', read what the stock continuation writes, and check whether the check's miss branch is a different continuation (a trimmed CPU tail) rather than a stop; an admission that selects between continuations stays. Code that was stopped because nobody had shown it safe can write through pointers that are invalid on the native build. Thunk-level control-flow changes carry no `observe_once` line, so list every installer edit separately in the handoff.

Merge guard-removal batches one at a time with a boot between them, and do not attribute a later intermittent crash to a batch from a handful of clean or failed boots: catch the fault with a probe at the fault site first (`skylinevice-retail-boot`, `references/hangs-and-intermittent-crashes.md`).

When a renderer entry consumes a linked pass, resolve a native pass handle by registry identity and use the mounted stage metadata. Keep TLS item publication scoped with a drop guard and replay the checked stock prologue only outside the native block; never size a native handle to resemble the stock program.

When removed guards keep exposing the same shape (a cell or field our own module left null, a caller missing from an owner's list), the guard is a symptom: stop removing instances and migrate the creation to the shared primitive owner so the object is real (`skylinevice-retail-boot`, `references/cut-rework.md`). A fence in front of code with its own null branch, or in front of a pure CPU parameter update, is removed outright.

Blanket stamp lists are guards too: `attach_ps5_arena.py` overwrites a long list of "legacy renderer instruction" sites with UD2, and the UI installers carry frontier tables whose `vcall` arms trap on any target that is not a listed method. When a boot faults with an illegal instruction at a title address, look the site up in `target/cutcensus.tsv` and the symbols TSV first. Remove an entry after reading its stock continuation to the store or call: a value that ends in a CPU record goes, a value fed to an AGC import or the descriptor heap stays. A frontier that admits by call target runs stock for every target and logs each new target once; the Rust observer text must match what the thunk really does (a line saying "runs stock" above a UD2 arm cost a boot). Have the worker deliver the plain inventory of the rest of the list and take those from later boot evidence.

For a terminal inline `UD2; NOP...` on a refused call edge, check the debugger's resume policy as well as native execution. A generic UD2 skipper can resume after the padding and falsely publish success. Classify the exact site and byte signature as terminal, log its reason, and test that discovery neither resumes nor stubs the blocked branch.

Scope by evidence, not by sweep: the user wants guards removed when a trace shows one is in the way. A full classification of thousands of checks costs more worker quota than it returns; report partial coverage as partial.

A refusal that returns 'retry' to a title loop (result 0 on a release or admission) is a hang, not a stop: if the title names a live native block by owner, address and size, perform the operation and observe differing request identity instead of refusing it.

A native owner that runs without the legacy context has two recurring traps, both hidden until the path first arms: a 'pending deferred operations' read of `[ctx+...]` (with no context the count is zero, do not refuse), and recording through the legacy deferred recorder, which proves `ctx != 0` by design. Record through the active native recording (`startup_reader_chokes::try_with_recording`) when the context is null and keep the legacy recorder for a live context. Fix both in the same change; fixing only the first moves the stop one line down. `Recording.dynamic_rendering` is a capability flag, not scope state.

Fences whose stated reason is "the stock continuation reaches the thread render context" are symptoms of one cause: the renderer context does not exist because the renderer is not yet replaced at the game-core boundary. Do not remove them one by one and do not supply a context to make stock renderer code run; they go together with the renderer functions they guard (`skylinevice-static-decomp-map`, "Where to cut").

A refusal about undefined native state (an image read before any producer wrote it) is fixed where the state is born, not where it is first read: register the object at creation and give it defined contents before any recording scope opens (first-init queue drained at frame begin). A fix at first read cannot act when the read happens inside an open render scope.

A refusal keyed on a client or callback being 'armed' (its pointers non-null) is a state-shape guard when the stock function is a state machine: in game such clients are armed every frame, so the refusal stops the title on every frame. Decompile the function, port its CPU state transitions (phase resets, epoch waits) and refuse by name only the states whose arm writes the console context or calls a driver import (`0647FD90`: only client state 3 touches `ctx+0x12124`; states 8/9/10 just reset the phase). Review every hard refusal a worker adds to a new owner this way before booting it.

Relax a check from the stock code, not from live values alone. A relaxation inferred from one logged shape can be right (a block released by a later request of the same stream) or wrong (a 'sub-range' release that was not inside any live block), and the wrong one turns a hang into a crash.

Guards hide in data as well as in code: a table or pool that only the replaced console setup creates makes stock assert on first use even though nothing of ours refuses. Create the table natively with the stock layout and let the stock code run (`skylinevice-retail-boot`, `references/hangs-and-intermittent-crashes.md`).

When a worker's handoff names the next place the same wrong assumption is checked (other readers of the field just relaxed), accept it as the next change for the same worker with an explicit decision, before booting; booting first only reproduces the stop it predicted.

For shared work, keep a ledger keyed by file/function/site with REMOVE, KEEP-a, KEEP-b, or not a refusal; for KEEP-b record the first proven context dereference/driver call. Distinguish total candidates from completed classifications, and call out policy implemented outside the allowed directories. Verify on the worktree with compile-only Rust and explicitly GPU-free Python when the integrator owns live tests.
