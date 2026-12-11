# Context-free world-list contract

Static prerequisite for `t_f72de62d`, recovered under `t_2a7df245` on 2026-12-10. **Not implementation, installed coverage, a title-load witness, or gameplay acceptance.** No build, test, title/GPU execution or canonical IDA write was performed.

## Pins and deliverables

- Starting documentation tree: `461e7a9d52db32dce5b44a058eb4abb90e53e462`.
- Integration code: `984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2`; integration report at `38c22329`. Read `docs/engine/gameplay-integration-status.md` and `gameplay-producer-contracts/README.md` **at that integration branch**, not as claims about this older documentation checkout.
- Decoder reference: `ed3e0a2bb1c10ab58784cd52752619a491f90b1e:docs/engine/world-draw-path/E1/E2/E4/E6/E7`. Only recovered data/branch/ABI facts are reused. The mirror-dependent execution proposal is rejected.
- Retail ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Addresses throughout are ELF VAs. Shared pseudo-C is an untracked analyst snapshot, not an independently versioned git source. Provenance hashes and original-byte checks are in `verification.json`.

| File | Purpose |
|---|---|
| `lists.md` | Jobs 69/70/71, list/proxy parameter decoding, two-pass order and exact scissor computation |
| `proxies.md`, `proxies.tsv` | Every one of E2's 26 static slot-6 targets, 33 address points, CPU slices versus native replacement routes |
| `indirects.tsv` | Nested callsite/predicate table; exact relocation joins distinguished from unresolved receivers |
| `techniques.md`, `techniques.tsv` | FXDB deserialization → ordered technique names → profile selectors → relative/absolute pass selection |
| `profile-writers.md`, `profile-writers.tsv` | Bounded full dump store inventory: actual inputs, widths, source lines, scopes, defaults and restoration |
| `interfaces.md` | Exact proposed native logical APIs and ownership/order rules; not guest ABI or a second registry |
| `contract.tsv` | Joined shared-schema function map with `source` provenance |
| `names-queue.tsv` | Deduplicated VA/name/kind/comment queue for canonical single writer; aliases retain existing names |
| `audit.py`, `verification.json` | Reproducible data-integrity checks, ELF relocation and instruction checks, source hashes |

## Findings that change implementation

1. Replace entire list consumers and renderer callbacks. `000AF2A0` has a CPU-semantic loop, but its prologue/tail and callbacks do not become safe because a native context is missing. **No `fs:-0x28` object, command scratch, renderer-layout mirror, stock slot-6 call, or per-callsite native arm is approved.** Jobs 69/70/71 are native entry replacements; CPU scene/list builders remain stock only under their proved CPU transitive contract.
2. Each job obtains its list from the double-buffered phase table at `D4B61A8`; offsets are 280/320/360, not a job-type-to-array-index guess. All three use kind 0, pass/view 1, queue `+0x520 -> +0x8C`, input 1, slice -1, null predicate and batch-scissor callback. Preserve signed count, entry order, masks, parameter writes and final batch closure.
3. List selector 2/3/6 means **two complete traversals**: first additionally requires pass-mask bit 3, then original mask. It is not three alternative one-pass modes. Do not retain the old inference that inter-pass renderer work is universally dead; replace its supported ordering/resource work natively and surface any unowned operation.
4. Effect `+8` selector rows are **derived**, not serialized. `0851E830` matches profile rows' 20 name hashes to the effect's ordered technique names; first match wins, `ff` means absent. Native effects currently do not publish those stock rows. The inherited `044960C0` ReturnZero label is also wrong: original bytes are `CD 41 C3` (INT41; RET); it is a named trap-stub gap, not an accepted empty draw. Use owned FXDB readiness, real registered profile keys and the recovered first-match join, then supply explicit selector/relative pass to the existing `world_material` service. Never dereference native pass handles as stock programs.
5. The old `+125D0..2` are fallback ID/enable/current profile, not technique ordinal or visibility mode. Scope exits often restore only current and **clear fallback**, and word `0x0200` means `{current=2, fallback=None}`. Generic restore-the-whole-triple is wrong. The inventory includes overlapping byte/word/dword stores.
6. `003126A8/00312707` are independently gated effect/index predicates; their known producers are not arbitrary callbacks. `06354F21/0636F412` resolve to a void `ret` only on their matching vptr address points. `028AC9A0` is mixed renderer pre-work, not a CPU-safe continuation.

## Coverage and explicitly open contracts

The 26-target audit is **candidate-set completion**, not scene reachability, full native implementation, or proof of every nested target. The remaining typed-resource and child receivers are named in `indirects.tsv` and `proxies.md` §Remaining proof limits. Follow-up `constructor-joins.md`/`constructor-evidence.json` proves the `003E85D0` constructor and two-input slot6 ABI, and type30 payload vptr behind `028ACFD0`. `consumer-handoff.md` and `consumer-hook-plan.tsv` assign consumer/file/version seams. Full CPU producer lifetime, type30 key publication and concurrent profile-admission ordering remain explicit frontiers; these artifacts do not close the implementation prerequisite. Do not forward incidental registers or invoke mixed stock code. Active meshlet Path A from E4, shader/reflection-to-raster integration, lighting/post execution and actual scene readiness remain separate unmet integration gates.

FXDB name suffix rewriting/quoted forms differ from current native readiness admissions; do not silently substitute another name. Startup profile ID 2's registration name and late-registration backfill timing are not established. The bounded writer census cannot exclude computed aliases, bulk copies, missing functions or unrecognized code. These are explicit proof limits, not permission to guess a universal default.

No new implementation cards are created: `t_f72de62d` already owns integration and requested this prerequisite. Its integrator can implement the complete diagnosed list decode, logical profile transitions and selector join without using the rejected mirror; unresolved nested owners still need their specifically named producer joins before that path is admitted. No gameplay acceptance item is marked passed.
