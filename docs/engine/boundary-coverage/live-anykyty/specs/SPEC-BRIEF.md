# Producer family spec (static map, read-only, deliverable is a document, no code changes)

## Established facts (do not re-derive)

- Stock PPSA38500 1.002 runs in game on AnyKyty with the user's save. Its live traces and the wave-1 backwalk are committed under `D:/SkylineVice/docs/engine/boundary-coverage/live-anykyty/` (`README.md`, `backwalk/README.md`, `backwalk/live-backwalk.tsv`, `backwalk/producers.tsv`, `backwalk/chunks/L*.md`, `run5final-uncovered-entries.tsv`, `run5-console-sites.tsv`, `backwalk/live-edges.tsv`). Read the wave-1 rows for your family first; they are leads (mostly not decompiled), not verified facts.
- ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` (Zword `binary_id`), text ELF VA = file offset - 0x4000.
- SkylineVice replaces the renderer at the engine boundary: title renderer bodies and the per-thread console context `[fs:0]-0x28` do not run in world (the context is null). Native Rust/Vulkan owners implement each engine operation at the highest producer that still holds the whole operation. Rules: `AGENTS.md` sections "Development rule for renderer work", "Map first, then hand complete engine operations to Vulkan", "Let the game's code run". Design: `docs/design/renderer-context.md`.
- Existing native frameworks to extend before proposing new ones: main view `crates/skylinevice-arena-host/src/sched/native_mainview/` (`job.rs`, `passlist.rs`, `plan.rs`), frame graph `crates/sv-frame/src/frame_graph/` (`job_table.rs`, `jobs.rs`), lighting `crates/skylinevice-arena-host/src/post/native_lighting/`, post `.../post/native_post/`, geometry `.../prim/native_geometry/`, RT `crates/sv-rt`, compute items `.../vkcore/startup_compute_item*.rs`, installers `tools/title-startup/installers/`. Native pass spec: `docs/engine/native-renderer-spec/` (S1..S8; S5 has the MV-xx/PO-xx pass ids).

## Method (mandatory)

- Decompile every function you make a claim about with Zword: MCP `mcp__zword__decompile` with `{"binary_id":"8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a","address":"0x<VA>","assume_entry":true,"max_bytes":1400}` (load schemas with tool_describe first), then `mcp__zword__read_decompilation` with the returned `artifact_id` and small `limit`; `callers`, `callees`, `xrefs`, `caller_args` with the same binary_id. CLI fallback from the repo root: `py -3.12 -B tools/zword/retail.py decompile <VA> --start N --lines 16`, `lookup`, `site`. Cross-check with Hex-Rays `target/pseudoc/<AA>/<ADDR>.c`. Verify decisive instructions against the ELF bytes (`site`).
- Read the existing native code you propose to extend and cite file:line.
- Read only: never edit repository files, never write IDA databases, never build, test or boot, never delete anything in `target/`.

## Deliverable

`D:/SkylineVice/target/rdecomp/out/spec/<FAMILY>.md` with, for every pass/operation in the family:

1. Producer and call site: VA, pass-list position (MV-xx/PO-xx seq when in a pass list), gate conditions (globals, bytes, with VA) and whether the gate was true in the live run.
2. Engine inputs: objects, fields, globals (VA, offset, type), constants published for the pass.
3. GPU work: effect / technique / pass (FXDB names or hashes as the code selects them), dispatch or draw dimensions and where they come from (CPU values or GPU-written indirect arguments: producer of the argument buffer), resources read and written (engine view records, formats, extents), ordering against neighbours, labels/waits.
4. Outputs and consumers: who reads the results (later pass, CPU readback, next frame).
5. Existing SkylineVice coverage (file:line) and the exact native change: which owner gets which pass, entry/cut VA, what runs stock CPU, what is refused (with reason per AGENTS.md).
6. Open facts that only a runtime read can settle, each with the exact address/register to read (svtrace probe line `name main:VA field=...` or AnyKyty observation).

Also `D:/SkylineVice/target/rdecomp/out/spec/<FAMILY>-names.tsv` (`va	name	kind	comment`) for verified names. Finish with a summary: passes covered, decisive facts, open facts.
