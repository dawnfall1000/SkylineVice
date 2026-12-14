# Live render-call backwalk (static map, read-only, deliverable is a document, no code changes)

## Established facts (do not re-derive)

- The stock PPSA38500 1.002 title ran in game on AnyKyty (AnyPS5 loader + Kyty GPU core) with the user's save loaded into the city. Same ELF as the canonical IDA database: SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`, ELF VA = file offset - 0x4000 for text.
- Two traces of that run, already joined to ELF VAs (PE RVA - 0x10000):
  - `docs/engine/boundary-coverage/live-anykyty/run5-console-sites.tsv`: every console import call site (libSceAgc, libSceAgcDriver, libSceVideoOut, libSceAmpr) that executed, with call counts. Exact.
  - `target/rdecomp/live/live-edges.tsv`: call edges seen on sampled stacks (caller, call site, target) with sample counts. A row is evidence the edge was live at least once; a stale stack word can produce a false edge, so confirm with code.
  - `docs/engine/boundary-coverage/live-anykyty/run5-uncovered-entries.tsv`: the 416 entries behind the 2,320 uncovered SkylineVice sites (`docs/engine/boundary-coverage/r54wide-sites.tsv`), classed executing / on-stack / not-seen.
- SkylineVice replaces the renderer at the engine boundary: the title's renderer bodies and their per-thread console context (`[fs:0]-0x28`) do not run; native Rust/Vulkan owners implement the engine operation at the highest producer that still knows the whole operation (pass, inputs, outputs, ordering, lifetime). Rules: `AGENTS.md` sections "Development rule for renderer work" and "Map first, then hand complete engine operations to Vulkan".

## Your chunk

`target/rdecomp/live/chunks/<CHUNK>.tsv`: about 12 target functions (`function name module why executing_samples live_callers`). `why` says whether a function issues console calls, is an uncovered SkylineVice entry that executes, or both.

## For every target function

1. What it does (operation), from Zword and Hex-Rays (`target/pseudoc/<AA>/<ADDR>.c`). Which console calls it issues (from run5-console-sites.tsv, with counts) or which renderer state it touches.
2. Backwalk upward along LIVE callers first (live-edges.tsv, target column = this function), then static callers, until you reach the highest engine producer: the function where the engine still holds the complete operation before console preparation (a render-phase job body, pass-list runner, draw/dispatch emitter with engine arguments, resource creator, constant publisher). Record the chain (`A <- B <- C`, VA and name each step) and mark which edges are live.
3. Engine inputs at that producer (objects, fields, resources, constants), outputs, and the consumer that reads the result, as far as the code shows.
4. Coverage today in SkylineVice: does the producer or target already have a native owner or cut? Check `docs/engine/boundary-coverage/r54wide-sites.tsv` (census column), `docs/engine/renderer-decomp/renderer-map.tsv`, and `rg -i <VA>` over `tools/title-startup/installers` and `crates` (installers list VAs in hex, with or without `0x`). State the owning file:line if found.
5. Replacement plan: `native` (new owner at producer X), `extend` (existing owner Y also covers this), `stock-cpu` (pure CPU work that runs stock; say why it touches no console state), or `open` with the exact missing fact.

## Tools

- Zword MCP is connected (`mcp__zword__*` via tool_describe/tool_call; binary_id above): `decompile` (then `read_decompilation` with the returned artifact_id, small limit), `callers`, `callees`, `xrefs`, `caller_args`, `function_at`. CLI fallback from the repo root: `py -3.12 -B tools/zword/retail.py lookup|decompile|site ...`.
- Names and comments: `_decomp-text/ps5-retail/names.tsv`, `comments.tsv`. Function bounds: `target/rmap/modules/dump/funcs.tsv`. Static call graph: `target/rmap/modules/dump/calls.tsv` (caller, callee, kind, count).
- Read only. Never edit repository files, never write an IDA database, never build, test or boot. Output only into `target/rdecomp/out/live/`.

## Deliverables

1. `target/rdecomp/out/live/<CHUNK>.tsv`, tab-separated, header exactly:
   `func	name	module	operation	console_calls	live_chain	engine_producer	producer_name	engine_inputs	outputs_consumer	coverage_today	native_plan	confidence	evidence`
   One row per target function. `live_chain` uses `VA name` steps joined by ` <- `, live edges marked `[live]`. `confidence` in high/medium/low. `evidence` names Zword artifact IDs or pseudo-C lines and decisive VAs.
2. `target/rdecomp/out/live/<CHUNK>-names.tsv` (`va	name	kind	comment`) for functions/globals you identified that have no or only a `sub_` name.
3. `target/rdecomp/out/live/<CHUNK>.md`: short narrative: the producers this chunk leads to, shared producers with other chunks you noticed, and open facts.

Finish with a summary of the row count and the producers found.
