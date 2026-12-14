# Producer census and primitive owners

Use this recipe for mapping every console-boundary producer between boot and the menu, then covering the producers in one batch.

## 1. Boundary from the providers
- Find the sinks from the providers, not from guessed primitives. List what `external/AnyPS5` implements for libSceAgc, AgcDriver, VideoOut and GPU memory/Ampr, and for AudioOut2/Ajm on the audio side. Intersect that list with the title's real imports: ELF NIDs, the guest GOT/IAT in the staged PE, and the `retail.*.needed.json` / `registry.json` files next to it. The Win32 IAT only lists KERNEL32. Treat every `NotImplemented` entry as frontier.
- Cross-check names, NIDs and semantics against KytyPS5 (`_ref/KytyPS5`, a shallow clone). It is GPL-2.0, so read it but never copy code from it. Flag any disagreement between the two references instead of picking one.
- Add the legacy pools and tables (0E3BEC80, 0E3BEC30, 0E3BEF00, 0E7BBC58, the view lists 0E3D1F08/10/18) and the INT41 guards on them.

## 2. Sharded walk
- Write a single schema brief to a scratch file. It must give the exact TSV columns, coverage values (native/guarded/uncovered), and a per-shard indirect TSV with one CDB log command per site.
- Run one `boundary` shard that produces the import table and its direct callers.
- Run one shard per root group: rows 180, 181, 182–188, 189 and 252, the post-group lifecycle, skeleton inits, update lists, frame submit/present, menu UI/Scaleform, and audio.
- Run one joiner. It owns `tools/ida/ps5_producer_census.py` and `tools/title-startup/census_join.py`, accepts partial input, and computes coverage from a fresh in-memory attach.
- Separate direct-only reach from reach through registered init and update callbacks. Registered edges pull in nearly the whole executable (about 21k functions), so a raw static count such as 3,185 producers or 22k indirect sites is an over-approximation, not a work list.

## 3. Collapse onto primitives
- Histogram the uncovered rows by sink before assigning any work. When a few engine primitives account for most rows, assign one native owner per primitive family that hooks the primitive entry. This covers all callers at once, instead of one package per callsite.
- Each owner first proves from IDA that the primitive's arguments still carry engine meaning (format code, dims, kind, owner cell) and that the primitive reaches no AGC import, i.e. it is a CPU-side descriptor or pool writer. If those inputs are already console-prepared, move the cut up a level. Preserve the return contract, the original failure path and the lifetimes. Existing per-callsite arms intercept earlier and stay unchanged.
- Give each cross-cutting concern exactly one owner, such as the engine format → Vulkan table or the native view record that drains consume. Have that owner publish its API signature to `target/prim-*-api.md` within its first steps, and have dependent workers code against a local shim with the same signature until it lands. Otherwise each worker grows its own partial format table.
- Forward shard findings to the running owners by steer: drain edge cases, late enqueues, extra callers of the same primitive.

## 4. Leftover indirect calls
- Do not arm tens of thousands of CDB breakpoints. A large breakpoint-load test timed out. Prune first, using direct-only reach and the rows on the critical path, then resolve what remains in a single instrumented boot.
- Record gate witnesses (e.g. a TLS active-camera check) as small separate `.cdb` files for the same boot.
- Static narrowing saturates: once direct-call reach covers nearly every producer (about 3,164 of 3,182 here), class-hierarchy and caller-flow refinement of the indirect sites mostly returns hints (registry arrays indexed by type id, spilled callback arguments, globals with no writer in the title). Stop spending workers on it; resolve the remaining groups with one-shot byte-gated witnesses in a survey boot. A single witness on a shared singleton global (for example the allocator pointer typing about a thousand sites) is the cheapest win. Rules rated below medium confidence are hints, not pruning.
