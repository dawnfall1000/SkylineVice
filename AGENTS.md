# SkylineVice

## Scope and executing base

- **Replaced at the engine:** only the renderer (resources, descriptors, views, command spans, shader/state, GPU memory) and input (native SDL3, `crates/sv-input`). Everything else (kernel, threads, files, libc, audio, save data, system services) runs through the executing base.
- **Executing base:** moving from AnyPS5 to KytyPS5 (github KytyPS5/KytyPS5, vendored at `third_party/KytyPS5`, pinned `d3e3251`; in progress, not yet in this tree). AnyPS5 (`external/AnyPS5`) remains the base until the switch lands. This is private educational use, so upstream licensing does not constrain how the base is used. Boundary inventory: `target/wk-r71-kytybound/{boundary.tsv,kyty-execution.md}` (730 imports: 475 real, 42 stub, 213 missing in Kyty). See [executing base](docs/executing-base.md).
- **Boot and discovery:** see [boot how-to](docs/boot-howto.md), [discovery boots](docs/discovery-boots.md), and [PROGRESS.md](PROGRESS.md) for the stop log.

## Rapid iteration

- The current milestone is the actual PS5 retail main menu in a visible Windows window through normal title startup, with live title audio playback and input through SDL3. Start from the scheduler callback roots and walk the remaining engine-owned callees in parallel, including later callbacks. Compare the original ELF with the installed hooks. Record branch conditions, indirect-call frontiers, producer inputs, publications, consumers, retirement and original continuations. Distinguish observed edges from static ones and do not treat a guard or a CPU-only recipe as a complete replacement.
- Batch independent producers with established contracts before building. Use one targeted build and one focused normal boot to validate the batch and resolve dynamic branches or values static analysis could not recover. Do not use successive crashes as the primary discovery method. Save broad suites, negative matrices, full captures, and independent replays for regressions they can catch or for confirming the menu milestone.
- **The orchestrator diagnoses; workers implement.** When a boot stops or a result is wrong, the orchestrator finds the cause itself: canonical IDA and the ELF, the code, logs, svtrace probes and captures on stock Kyty and on our build. It hands a worker only a finished diagnosis: the cause with its evidence (addresses, values, stock versus ours), the exact change wanted, where it goes, and how it will be verified. A brief that says "find why", "investigate" or "fix this stop" is not allowed. If the diagnosis turns out to be wrong or incomplete, the worker stops and reports that; it does not start its own investigation.
- **One issue, one worker.** Each diagnosed issue gets one worker. Run workers in parallel only for genuinely independent, already diagnosed issues; never add workers just to fill a parallelism quota. Integrate the handoffs together, then boot once.
- Parallelize independent implementation when useful, spread across Claude and Codex models. Assign separate files or worktrees and one owner for live boot. Give the integrator one concise handoff with the patch, what was checked, the test commands, and anything that contradicted the diagnosis. Keep routine progress and worker chatter out of the critical path.
- Workers write patches and the tests for them. They do not diagnose, run tests, build the shared tree, or boot the title; the orchestrator runs the tests, builds and boots once per batch, and reads the result itself.
- Keep verified producer inputs, original failure paths, and resource lifetimes intact. Use a focused trap at the first unimplemented operation, but only on a path shown to need a native owner: never put a trap on a path stock runs unless its console half has been identified. While a worker implements one fix, the orchestrator carries on diagnosing the next independent issue.
- Queue names and evidence as discoveries are made. Apply them to canonical IDA in batches, with one save and fresh reopen per batch. Continue build and boot work in parallel with IDA maintenance.

## Map first, then replace at primitives

Build the complete static map before implementing or booting. Do not discover producers one crash at a time.

- **Boundary.** Derive the console boundary from the providers, not from guesses. List the AGC, AgcDriver, VideoOut, Ampr and audio imports the title actually uses, from its ELF NIDs and PE guest IAT, with the implementing base provider (AnyPS5 today, KytyPS5 after the switch) and its status. Cross-check names, NIDs, semantics and stubs between the two bases. Flag disagreements between them instead of choosing one. Add the legacy descriptor, alias and completion pools, the descriptor table, the deferred view lists, and the INT 41 guards on them as sinks.
- **Walk.** Start at every scheduler callback root, the post-group lifecycle, the skeleton init and update registrations, the frame path and the menu UI path. Walk forward over direct calls and tail jumps. Resolve indirect calls statically through constructor vptr stores, vtable relocations, function-pointer tables and registration records. Walk back from each sink to the outermost engine-side producer whose arguments still carry engine meaning. Shard the walk by root across parallel workers using one shared TSV schema, then join the shards and mark each producer as native, guarded or uncovered against the current installer set. Tools: `tools/ida/ps5_producer_census.py`, `tools/census/census_join.py`, output in `target/census/`.
- **Replace at primitives.** When uncovered producers converge on a few engine resource primitives, give each primitive one native owner that serves every caller. Do not add one arm per callsite. First prove from IDA that the primitive's inputs still carry engine meaning. Replace only its console half, usually the descriptor-pool pop or descriptor encoding. Keep the CPU object stock, leave console slots null, and key a native registry by the engine object. Existing callsite arms keep precedence, and unclaimed callers replay stock. Map engine formats to Vulkan through the one shared table in `vk_formats`. If a sink turns out to be an import stub with console-prepared inputs, move the cut up to the engine decision that feeds it.
- **Readers.** Map the code that reads the slots the primitives leave null, then lower it at the shared choke points where those reads converge: bind builders, render-target setup and clear selection. Keep focused traps only behind verified nonempty gates.
- **One boot.** Integrate the whole batch once, then boot once under `tools/boot/coverage-capture.ps1`. The capture runs only cdb and the title under DynamoRIO `-late`, because TTD needs admin on this machine. Use that boot only to resolve the indirect targets and gates the static map could not, then re-run the join with `coverage_resolve.py`. Feed the observed producers back into the map before the next batch.
- **Install order.** `attach_ps5_arena.read_instructions` reads the already-patched buffer. An installer that patches a prologue other installers byte-check must run after them.

## Choose the replacement boundary by subsystem

PS5 retail is the primary target for game behavior and rendering. Use the named Scarlett build and its SDK as comparison material. Verify cross-platform identities from engine data, callers, and consumers before carrying a name or layout across builds.

Every renderer or memory-manager replacement starts where the game engine owns the operation and its inputs. Find the producer while the meaning of its data is still available, before the engine prepares console resources, command records, addresses, or shader state. Implement the operation there using native PC types and APIs.

**Rendering and memory management must stay at the engine boundary**, including during bring-up. This covers graphics, compute, ray tracing, GPU resource preparation, allocation, mapping, residency, and synchronization owned by either subsystem. Trace mixed-purpose calls by operation and caller.

- Other subsystems run on the executing base; any console-facing adapter keeps its layouts local. Use Rust for the PC runtime. Use Vulkan for graphics, compute, and ray tracing. Use SDL3 for windows, input, and audio.
- Input is native: `crates/sv-input` (SDL3 on the Windows main thread) replaces the engine's Pad and UserService calls. All other subsystems stay on the executing base.
- For GPU work, recover the engine's pass, inputs, outputs, and ordering. Express them directly as Vulkan pipelines, descriptors, and submissions. Preserve workgroup dimensions and observable results when replacing Wave64 algorithms with native 32-lane subgroup operations.
- Generate PC shader variants at runtime from the user's local PS5 dump. Ship the transformer and validation data. Keep the original shader payloads and generated title variants local.
- For memory, identify who creates or writes the data, who consumes it, and when its storage can be reused. Select host-visible or device-local storage and synchronization from that contract. Keep GPU-produced data on the GPU between GPU consumers.
- For ray tracing, start with the engine's scene instances and geometry records, before Xbox build descriptors or acceleration structures are created. Build and trace native Vulkan acceleration structures.
- Use the supplied Xbox SDK as an offline reference for identification, signatures, layouts, and semantics. Keep SDK headers, libraries, and binaries out of the PC runtime and its build dependencies.
- Record the evidence connecting each replacement to its title usage sites. For rendering and memory management, identify the engine producer and downstream consumer. A matching SDK name or vtable slot is a lead. A standalone GPU or SDL test demonstrates the native implementation. Claim game integration only after the actual engine path uses it.

## Title startup

Use the executing base's pinned revision (AnyPS5 until the KytyPS5 switch) and build its Windows providers from that same revision. Diagnose and fix failures in the current path. Earlier diagnostic runs on other revisions are historical evidence.

Recover startup from the PS5 retail executable. Use the Scarlett trace to investigate equivalent operations. Preserve the observed initialization order, data dependencies, and failure handling when reconstructing an engine-owned subsystem. Record inferred edges until they can be verified.

For the first rendering milestone, execution must come through normal title startup to the verified retail engine graphics initializer or its counterpart in a native rebuild. RVA `0x19F4DF0` identifies the Scarlett initializer in Series 1.0.2.1. Identify the retail initializer independently. A direct invocation, forced success return, or standalone host frame cannot establish this milestone.

Discovery boots (null sink, stub returns, AGC sink) exist only to reach presentation and trace producers; they never replace a native owner. See [discovery boots](docs/discovery-boots.md). Keep SDK matching, disassembly, and startup tracing in development tools. Prefer build-time resolution of known engine operations. Keep instrumentation and validation readbacks off the normal frame path, and measure performance claims on the integrated workload.

## Canonical IDA database

Maintain a named IDA database per build. Keep PS5 findings in `_decomp/ps5-retail/retail.i64` at verified ELF virtual addresses and Scarlett findings in `_decomp/game_scarlett_master.exe.i64`. Record the mapping when the open database uses SELF file offsets. IDA and Ghidra are both available for analysis. Findings from either tool, SDK research, or a runtime trace must be carried back into the corresponding named IDA database.

- Give every newly identified engine function, global, table, and relevant instruction site a descriptive name at its verified address. Apply recovered types and field names when the layout is established. Preserve existing meaningful names and add the new role or alias in a repeatable comment.
- Record the evidence and its limits next to the named object. For an inferred identity, record the candidate role as an inference. For findings in a DLL or shader, use its own address space and cross-reference the verified title call or dispatch site.
- Coordinate a single writer to the canonical database. Check the build identity and original bytes, preserve existing analyst work, save, then verify the names and comments by reopening the database. A report, TSV, private IDA copy, or Ghidra label alone does not complete an addressable finding.

## Native world streaming

- Use one Rust engine producer and a typed request carrying mounted archive identity, a `u64` byte offset, stored and decoded sizes, verified codec and layout, priority, first-use deadline, and an owned destination with its generation and dependencies.
- On Windows, keep archive handles open with `FILE_FLAG_OVERLAPPED` and use bounded I/O completion ports (IOCP), pooled destinations, batching and backpressure. Coalesce compatible adjacent ranges when it helps. Complete reads independently while preserving title FIFO receipts and error, short-read, EOF and cancellation semantics. Retain each operation and buffer until its completion is reaped, including after cancellation.
- Decode CPU-consumed data into RAM. Feed GPU-bound bytes through budgeted, persistently mapped Vulkan upload slices with timeline-based retirement and barriers for the actual consumer. Upload raw bytes or decode a verified codec. Keep GPU-only data device-local. Track file completion, decoded visibility and GPU last use as distinct events.
- Use the Proton GPU decode dispatch architecture for verified independent GDeflate tiles. Batch tile regions and prefer `VK_EXT_memory_decompression`, then `VK_NV_memory_decompression`, with capability-gated compute and CPU fallbacks.
- Compare DirectStorage to RAM when read submission dominates. Pursue RTX IO SDK or D3D12 interop experiments only if same-workload measurements show a win. Allow a local, versioned packed cache when repeated, verified conversions justify its space and build cost.
- Compare the same world ranges and consumer work. Measure p99 first-use delay, missed frame deadlines, CPU and GPU time, and bytes read and uploaded. Report normal title startup and replay separately. See [Vulkan world streaming](docs/vulkan-world-streaming.md).
