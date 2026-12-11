# Read-only review and extraction receipt

Scope: `t_b41a619e`, private worktree `wt/t_b41a619e`, exact coherent base7cefa165. This is a **partial research/ABI handoff**, not completed installation or a successful implementation prerequisite.

## Executed

```text
python docs/engine/native-world-list-contract/recover-consumer-abi.py --source-root D:/SkylineVice --output docs/engine/native-world-list-contract/constructor-evidence.json --hook-plan docs/engine/native-world-list-contract/consumer-hook-plan.tsv
git diff --check
```

Both returned exit0. The Python program only reads the original ELF, relocations, available pseudo-C and historical E2 decoder table, and writes the two specified evidence files. It does not import/run runtime owners or tests. Data parsing separately confirmed uniform TSV widths: constructor names21 rows, hook requests17, indirects81, proxies26, joined contract56. Original ELF matches SHA2568864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a. All33 candidate slot6 relocation entries match;26 unique targets. This is static candidate checking, **not observed coverage**.

Final receipt contains59 selected byte/disassembly spans and13 constructor-relative slot relocations, plus source hashes. Missing pseudo-C is reported explicitly for0638CCD0/06047E50/0851E320; targeted original ELF spans include their key calls and consumers, not a claim that their complete bodies were recovered. Supplemental `constructor-names.tsv` is a separate canonical-writer queue; it has not been applied to IDA or merged into the earlier aggregate name queue.

## Independent review

Reviewer-Claude checked the reports and extractor against original ELF. It confirmed the two-input slot6 ABI; actual composite/type30 constructors and RELAs; zero-key override and dereferenced registry default; signed phase formula; exact69/70/71 queue record values; job67 queue edge; row-before-count plain store; per-effect prefix sample/FF tail; existing shared hook windows. No reviewer files were changed and no tests/builds/boots were executed.

Corrections applied after that review:

- Explicit native invalid-source diagnostic when bit25 requires type lookup but the registry container is null; this is a stock null dereference, not ordinary zero-key success.
- Replaced broad `constructor_abi_closed=true` in the receipt with the exact two recovered joins and explicit open joins. Heterogeneous predecessors and complete resource decoder/ownership are not closed.
- Added raw ELF spans for the registry default/gates, proxy publication stores, rebuild callsites, load events, shared scheduler calls and registration/pool callsites missing from the first extraction.
- Unified the new render-bank alias as `RetailRenderThreadBufferIndex`, aliasing existing `RetailUpdateThreadBufferIndex+4`.
- Corrected payload node publication to **prepend**, not append; preserved first-match order.
- Clarified encoded semaphore handle decoding (`[worker+40]-1`), worker+5C store rather than an unproved bank label, fingerprint versus complete hook window, and optional hook-table regeneration.

The corrected final files were re-extracted and parent-inspected; there was no second full independent review of the final wording. No runtime source, shared installer, main tree, native_lighting/native_post/RT, canonical database or shared target/wk-r57 was edited. No compiler/test/title/GPU/window execution occurred.

## Required unresolved source facts

1. Writer-side mutation/deletion ordering for06047E50/06047BC0, alternate teardown003A9F90 and composite011ABD60/011ABCB0 against the actual CPU render-completion fence. Synchronous replay is known, but raw child/outer pointers have no proved retain.
2. Type30 key assigning producer/source+10 plus heterogeneous-node/container lifetime and native0D6FF2D8 map resource lease.
3. Registry writer scheduling versus original per-effect prefix sampling and native per-mount publication (including cold miss). Lazy retain is not the event; plain count reads/acquire fences are not a serialization proof.

These are finite source/ownership frontiers, not user preference questions. `constructor-joins.md` gives their exact addresses and paths; `consumer-handoff.md` gives exclusive file/interface ownership. Task completion and dependent implementation release remain withheld rather than converting any missing operation into successful no-work.
