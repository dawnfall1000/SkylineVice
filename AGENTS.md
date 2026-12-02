# SkylineVice

## Rapid iteration

- The current milestone is the actual PS5 retail main menu in a visible Windows window through normal title startup, with live title audio playback and input through SDL3. Start from the scheduler callback roots and walk the remaining engine-owned callees in parallel, including later callbacks. Compare the original ELF with the installed hooks. Record branch conditions, indirect-call frontiers, producer inputs, publications, consumers, retirement and original continuations. Distinguish observed edges from static ones and do not treat a guard or a CPU-only recipe as a complete replacement.
- Batch independent producers with established contracts before building. Use one targeted build and one focused normal boot to validate the batch and resolve dynamic branches or values static analysis could not recover. Do not use successive crashes as the primary discovery method. Save broad suites, negative matrices, full captures, and independent replays for regressions they can catch or for confirming the menu milestone.
- Parallelize independent implementation with up to 20 Sol Medium workers when useful. Assign separate files or worktrees and one owner for live boot. Give the integrator one concise handoff with the callable API or patch, the remaining blocker, and the next cut. Keep routine progress and worker chatter out of the critical path.
- Keep verified producer inputs, original failure paths, and resource lifetimes intact. Use a focused trap at the first unimplemented operation and carry on with independent changes while another worker resolves it.
- Queue names and evidence as discoveries are made. Apply them to canonical IDA in batches, with one save and fresh reopen per batch. Continue build and boot work in parallel with IDA maintenance.

## Choose the replacement boundary by subsystem

PS5 retail is the primary target for game behavior and rendering. Use the named Scarlett build and its SDK as comparison material. Verify cross-platform identities from engine data, callers, and consumers before carrying a name or layout across builds.

Every renderer or memory-manager replacement starts where the game engine owns the operation and its inputs. Find the producer while the meaning of its data is still available, before the engine prepares console resources, command records, addresses, or shader state. Implement the operation there using native PC types and APIs.

**Rendering and memory management must stay at the engine boundary**, including during bring-up. This covers graphics, compute, ray tracing, GPU resource preparation, allocation, mapping, residency, and synchronization owned by either subsystem. Trace mixed-purpose calls by operation and caller.

- Other subsystems may use console-boundary adapters backed by native PC services. Keep any console-facing layouts local to the adapter. Use Rust for the PC runtime. Use Vulkan for graphics, compute, and ray tracing. Use SDL3 for windows, input, and audio.
- Input may use the pinned AnyPS5 title-facing providers backed by SDL3 on the Windows main thread. Input does not require native engine producer replacements.
- For GPU work, recover the engine's pass, inputs, outputs, and ordering. Express them directly as Vulkan pipelines, descriptors, and submissions. Preserve workgroup dimensions and observable results when replacing Wave64 algorithms with native 32-lane subgroup operations.
- Generate PC shader variants at runtime from the user's local PS5 dump. Ship the transformer and validation data. Keep the original shader payloads and generated title variants local.
- For memory, identify who creates or writes the data, who consumes it, and when its storage can be reused. Select host-visible or device-local storage and synchronization from that contract. Keep GPU-produced data on the GPU between GPU consumers.
- For ray tracing, start with the engine's scene instances and geometry records, before Xbox build descriptors or acceleration structures are created. Build and trace native Vulkan acceleration structures.
- Use the supplied Xbox SDK as an offline reference for identification, signatures, layouts, and semantics. Keep SDK headers, libraries, and binaries out of the PC runtime and its build dependencies.
- Record the evidence connecting each replacement to its title usage sites. For rendering and memory management, identify the engine producer and downstream consumer. A matching SDK name or vtable slot is a lead. A standalone GPU or SDL test demonstrates the native implementation. Claim game integration only after the actual engine path uses it.

## Title startup

Use the pinned AnyPS5 revision and build the Windows providers from that same revision. Diagnose and fix failures in the current path. Earlier diagnostic runs on other revisions are historical evidence.

Recover startup from the PS5 retail executable. Use the Scarlett trace to investigate equivalent operations. Preserve the observed initialization order, data dependencies, and failure handling when reconstructing an engine-owned subsystem. Record inferred edges until they can be verified.

For the first rendering milestone, execution must come through normal title startup to the verified retail engine graphics initializer or its counterpart in a native rebuild. RVA `0x19F4DF0` identifies the Scarlett initializer in Series 1.0.2.1. Identify the retail initializer independently. A direct invocation, forced success return, or standalone host frame cannot establish this milestone.

Keep SDK matching, disassembly, and startup tracing in development tools. Prefer build-time resolution of known engine operations. Keep instrumentation and validation readbacks off the normal frame path, and measure performance claims on the integrated workload.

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
