# sl00 structural decoder: PS27 and original embedded kernels

**Delivered: a working bounded structural decoder, not source/IR recovery or PS27 acceptance. `shader_acceptance=false`.** Only this evidence directory changes. No shader/renderer lowering, refusal, defined parked-lane snapshot or source-generation rule changes.

## Recovered structure and coverage

`collect.py --check` replays the hash-pinned original ELF and the full count/length-based SGD5 loader walk from immutable `ff59c7bb952d9fc5b1df2ed124e3ed07008fab9b`. It consumes integration `82f1a94a52ce98f4be256ed0acca2f10e095b8f0` as an immutable hashed Git blob. Starting revision is `55a2471e` (coherent ancestor `7cefa165`). Keep these Git objects and origin collector's transitive objects reachable; no copied shader/source/IR payloads are included.

Actual sources:
- `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, 195233998 bytes, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
- `F:/GTAVIPS5/shaders.rpf`, 246563760 bytes, SHA256 `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788`.

**18,909** metadata records satisfy the grammar: **725 ELF + 18,184 SGD5**. The SGD5 loader walks **18,272 stages / 934 effects**; **88** stages have no matched declared sl00 at the footer-derived location and remain outside this decoder, not declared devoid of metadata. There are no schema rejections among the matched records.

ELF records are NOT accepted from magic alone:
- **577 toolkit programs:** complete header array file `[0xa3f4000,0xa41efd0)` (VA `[0xa3f0000,0xa41afd0)`), code bank file `[0xa420000,0xa593810)` (VA `[0xa41c000,0xa58f810)`). Walk each header's own `+0x40/+0x44` extents and the 256-aligned code allocations. Every declared endpoint contains the expected 48-byte footer; ISA/literals/metadata lengths, physical sl00 length and post-sl00 zero alignment agree. The bank endpoints have original protection consumers in `target/pseudoc/08/08517CA0.c:662–675` (SHA256 `20c12e7e71ae2c109be472ff8f596cc070f3f2005e4db4217513e483aac51928`, rehashed by the collector, not committed here).
- **62** of those pairs also have an actual original straight-line `lea rsi,[header]; lea rdx,[code]; call 08F68EE0` consumer. Collector checks exact encodings, target, original operand VAs, and PT_LOAD mappings. First is call VA `00001394`, header `0A3F0000`, code `0A41C000`. Its 19-byte argument/call span is hashed. These 62 all agree with ordered-bank pairing, but belong to entries0–61/cohort12000/376; they do not prove the pairing of the other cohort.
- **515** other pairs now have **independent relocated-pointer-pair corroboration**, not only ordered lengths. Collector parses PT_DYNAMIC -> DT_RELA/DT_RELASZ/DT_RELAENT, then requires unique adjacent type8 (R_X86_64_RELATIVE) slots holding each exact header/code VA. The table order differs from bank order. Counts and lengths alone were ambiguous (many headers/code fields have equal lengths), so an ordered-only join is no longer accepted. These are relocated-pair-table records, **not metadata reader or direct-call consumer proof**. All515 belong to cohort12000/397. The inter-bank zero gap is asserted. Direct call-site identities are retained separately; no direct header may disappear outside the bank walk.
- **148** other ELF programs are embedded `sgaProg` wrappers: wrapper/header redundant extents, complete footer lengths, PT_LOAD ownership and metadata boundaries agree. They are framed programs, not recovered source files or a complete embedded effect-catalog parse.
- The framed metadata spans account for all **725** raw ELF sl00 hits. Raw hit counts are only a completeness cross-check after framing.

### Empirical grammar (not an identified reader's semantic schema)

Let `M` be the footer-derived sl00 start, `N = u32[M+8]`, `R = u32[M+4]`.

1. `[M+16,M+N)` is not one opaque compressed body. **R consistently starts a bounded base-128 numeric suffix**, called `root` in the decoder. This name is a structural hypothesis, not proof it is a graph root. `+0xc` is retained unassigned.
2. Root tokens use seven payload bits per byte, low group first, high-bit continuation. Padded encodings are allowed: the producer actually uses nonminimal representations in the middle section. Every root token has an exact byte span; u64/size/count limits reject truncation or expansion.
3. Root contains one unique tuple `(header target, family-number, build-number, header stage-type)`. Observed family/build numbers are **11000/493, 12000/376, 12000/397, 13000/260**. They correlate with footer words `0e0b8169`, `a7e28705`, `16957d7e`, `3569a5d5` respectively. This is **not** a compiler executable, SDK release or language identification.
4. Following that tuple are two numbers **A,B** (after an explicitly retained eight-token extension fitted to the four adjacent stage-type8 records: only three distinct payloads, one cohort; not an independently generalized stage8 ABI). Across every accepted record, `[M+16,M+A)` parses exactly as repeated `base128 tag; (u8 field,u8 form)*; 00 00`. Tags may repeat with different field lists. **Under this empirical zero-pair grammar, field/form bytes are decoded as raw u8 rather than base128 values**: e.g. PS27 field `0x85` is followed by form `0x10`, not one varint. The parser fails on a one-sided terminator and bounds every list. The one-sided-terminator rule is part of the hypothesis: allowing different terminators can permit alternative base128 interpretations. This is not a uniqueness proof over all possible grammars.
5. `[M+A,M+A+B)` is separately bounded and called `packed_candidate`. `[M+A+B,M+R)` is `opaque_middle`. **Neither region's data grammar is recovered.** A/B being an exact field-list endpoint and a bounded following-region size is strong cross-cohort structural evidence, not proof of string, compression, resource, register, PC or source semantics.
6. A root token matches the footer's revision candidate exactly. Tail variants are retained (one, three or five tokens); numeric root prefixes and after-extent tokens remain unassigned. No hidden defaults for unsupported versions.

Only structural interpretation is implemented. Tag/field/form IDs, packed bits, middle records and several root fields are still opaque. In particular forms `0x10/0x20/0x40/0x60` must NOT be called bit widths, resource types, registers or source references without an actual consumer/schema. Raw similarity to DWARF/LLVM/another architecture is not identification.

## Exact selected-stage result

All spans are half-open **archive file offsets**. Each span hash is in `metadata-receipt.json`; no payload bytes are committed.

| Region | PS27 | VS3 |
|---|---|---|
| Complete sl00 | `[0x315d0e9,0x315d1ce)` / 229 bytes | `[0x48e39,0x48ea3)` / 106 bytes |
| Field-list table | `[0x315d0f9,0x315d14c)` / 83 bytes, 10 lists | `[0x48e49,0x48e71)` / 40 bytes, 3 lists |
| Packed candidate | `[0x315d14c,0x315d16e)` / 34 bytes | `[0x48e71,0x48e85)` / 20 bytes |
| Opaque middle | `[0x315d16e,0x315d1b2)` / 68 bytes | `[0x48e85,0x48e89)` / 4 bytes |
| Numeric root | `[0x315d1b2,0x315d1ce)` / 28 bytes | `[0x48e89,0x48ea3)` / 26 bytes |

PS27 sl00 SHA256 `9a00d26aa985490bb92c6bc6e3fe2ceac951ea06cde348647cea3d34dc453941`; VS3 `a5d5865b5354e450ae2418dfbb3fd6d717d6e5e13530e4dc9dec9cf69dcdaf65`.

PS27 root numeric values: `35,198,1,192,1,14,12000,397,1,99,34,2281702784,32,378895742,1,1`.
VS3: `16,78,0,0,76,1,14,12000,397,2,56,20,134217728,32,378895742,1,1`.
The tuple starts at zero-based root token5 / token6 respectively. Target14, stage1/2 and revision378895742 (`0x16957d7e`) agree with their own headers/footers. The other numbers are **not assigned source/PC/undef semantics**.

## Actual binary-content census

`content_scan.py` reads the **entire stored content** of all **1,976** candidates from immutable `ecff1b54` inventory (seven roots under the authorized repository, 45,503,261,656 bytes), with no basename filter, no size skip and no errors. It checks exact ASCII and UTF16LE sl00/barefoot markers. This advances the prior metadata-only inventory; it is still bounded to that candidate set, not every local file. Archives are not expanded. Numeric predicates assembled without contiguous marker bytes are not excluded. Negative files were read but not whole-file hash-pinned; the source inventory blob and positive artifacts are hashed. Do not describe this as a hash-closed absence proof.

Five positive containers have **nine** sl00 occurrences, **zero** barefoot occurrences. `classify_positives.py` assigns every occurrence to an actual ZIP member compressed range or CAB CFDATA compressed block. There are **zero loose executable/library reader positives**. Container markers are not reader/writer xrefs or evidence of sl00 metadata inside the decompressed members. No real positive reader was identified, so no fictitious reader xref is supplied. See `positive-classification.json` for exact ranges/member names/codec and source pins. Nested compressed members remain unexamined.

The first scan exceeded 600 seconds without a result; the completed revised scan checkpoints per artifact and exited0. `content-checkpoint.jsonl` is local resume state, not delivered evidence. Remove it or use `--fresh` for a new full-content scan; default resumes that local snapshot. No target binary/compiler was executed.

## Semantic coverage contract and next concrete parser lead

| Question | Status |
|---|---|
| Real declared PS5 metadata and cross-cohort structural grammar | **Recovered as empirical grammar**, with explicit unknown numeric IDs and two opaque internal regions. |
| Actual sl00 reader/writer identity | **Not recovered.** Neither marker coincidences in compressed containers nor CreateShader calls are a metadata parser. |
| Is it only resource/link/liveness metadata? | **Unknown.** Root target/stage/revision correlations do not prove the scope of the rest. |
| PC maps / liveness / register names / source locations / source or IR retention | **Each unknown separately.** No decoded record authorizes any of those labels; source is not proved stripped. |
| Original sample intrinsic at PS27 PC1D0 | **Unknown.** No recovered root/table field identifies it. |
| Initial v6/v7 domain, never-written-value consistency | **Unknown.** Defined last-written parked coordinates remain defined and must be preserved. |
| PS5 derivative lane endpoints/order, adjustment packing, disabled-path/nonfinite rules | **All open**, independently of source-pair ordering and matrix enable. |

Next parser work is concrete and smaller than the former whole body: resolve the **68-byte PS27 middle `[0x315d16e,0x315d1b2)`**, against the **4-byte VS3 middle `[0x48e85,0x48e89)`** and first toolkit examples retained with their field-list dictionaries. The first PS27 middle tokens include padded base128 values170 and145; exact source spans, values and nonminimal flags are now retained in the focused receipt. Candidate middle values133/138/145 numerically match table field IDs, a specific cross-reference lead, NOT a proved link. Therefore a canonical-only varint reader would silently reject the actual producer. Determine whether middle records reference dictionary rows, packed-region bits or relative byte offsets; require a unique boundary/reference grammar across all four family/build cohorts before naming them. Root-prefix offsets (PS27 198/192, VS3 78/76) are candidate link/extent leads, **not established pointers**. The 34/20-byte packed regions are the separate bit-grammar frontier. A future real reader must be bound to these exact serialized fields, not accepted from filename or unrelated shader compatibility.

This task delivers the bounded collector/structural decoder and honest scope, **not closure of the derivative proof**. Parent `t_e41483b0` retains gating; only shared shader owner `t_005990f5` implements after actual semantic proof. No default-zero/fixedLOD/Grad(baseUV)/config8 skip/fullquad relaxation or fabricated witness.

## Reproduce (CPU metadata only)

From the worktree root, Python3.10+ standard library and Git:

```sh
python -B crates/sv-shader/evidence/ps27-sl00-decoder/collect.py --check
python -B crates/sv-shader/evidence/ps27-sl00-decoder/content_scan.py --fresh
python -B crates/sv-shader/evidence/ps27-sl00-decoder/classify_positives.py
```

First command independently rehashes/reparses original ELF/archive and compares both metadata receipt and all **18,909** `records.tsv` rows byte-for-byte. `--write-receipt` regenerates only these owned generated files. `--elf` / `--archive` override paths, not pins. The content scan is a separate slow observation (~45.5GB), not silently run by `--check`. Source boundaries/checks and retained interpretations are implemented in `decoder.py`; no tests/build/GPU/window/title/compiler/shared cache/canonical IDA operations are run.
