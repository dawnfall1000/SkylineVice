# Selected world typed-buffer ISA reads and initialized-content receipts

## Scope and gate

Finite, **source-only** prerequisite `t_84fcd299` into `t_74fda396`, based on exact **27f4553c48efb88a016e628b2f5c6a00c44f68a7** (parent `ad41f54bd6963b2787b418fe6395796be947c1e5`, runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`). No later implementation ancestry is required. Only the four files in this directory are changed.

**Result:** 52 positive original-ISA data-read receipts, independently pinned code carriers **and metadata** for five stages in three candidate passes, original CPU binder/layout byte receipts, and a conservative initialized-content admission contract. **Not a production draw approval:** final emitted-module access/bounds, concrete owner-issued initialized coverage, coherent source admission and completion wiring are still mandatory. The machine gate deliberately says `production_gate=false`, `unconditional_selected_access_closure=false`, `final_spirv_reflection_verified=false`. `initialized_interval_contract_verified=true` means the interval equations/checker passed, **not** that a real native publisher or final module has been validated.

No title, tests, build, shader lowering, GPU, window, runtime material selection, observed race or online shader payload was used. Source candidates do not prove the current loaded-world choice. No runtime/installers/main/IDA/cache edits. No type3 raw-return normalization or retire-callback re-census.

All original CPU VAs, shader PCs and offsets in the prose below are hexadecimal, except explicit decimal counts/strides/lengths. JSON integers are ordinary decimal; `qword` always means eight bytes. No raw shader payload is exported. Instruction hashes and decoded operands reproduce each read from the private local archive.

## 1. Independent source identities and usertable join

Original ELF SHA-256: `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
Local archive: `D:/SkylineVice/target/shader-cache/r380/shaders.rpf`; member at `40000`, length `0E900DBF`, SHA-256 `e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9`.

`reproduce.py` parses the member independently using the pinned `tools/census/r55_n1_pass_slots.py`, resolves real one-based pass references through their family arrays, and checks hard-coded independent carrier/metadata hashes and member offsets. It does not merely compare a caller digest with itself. `sgaProg` header and code are separately hashed; the archive/header/metadata are not conflated with code. The complete identities, stage keys, pass-row hashes and side-table hashes are in `evidence.json`.

| Candidate effect/pass | Family / ordinal | Stage |
|---|---|---|
| `ped_standard_muv`, 0 | 0 / 1427 | `MS_VS_PedTransformAlpha_8611190c_Wrapped` |
| same | 1 / 1500 | `PS_PedTextured_Eight_Alpha_8611190c_Wrapped` |
| `ped_standard_muv`, 24 decimal | 0 / 1532 | `MS_VS_PedTransformD_e42d3fde_Wrapped` |
| same | 1 / 1512 | `PS_DeferredPedTexturedNC_e42d3fde_Wrapped` |
| `default_spec_inst`, 0 | 0 / 103 | `MS_VS_Transform_PositionOnly_b69f39ce_Wrapped` |

Every selected pass has user layout `[2,4,6,FF,0,FF,10,2,8,1,FF,0]` **in decimal field values**: usertable0 pointer at USER2, usertable1 at USER4, usertable2 at USER6; the inline/SRT/user-count fields remain separate. The family0 merged-GS entry uses physical SGPR `8+k` for USERk (`ngg.rs:14–17,55,96–99`); family1 uses physical SGPR k. Thus common-table USER2 is s[10:11] in family0 and s[2:3] in family1, not the same physical pair. Per-pass USER4 is s[12:13] / s[4:5]. Spill reloads are **not trusted** by this proof collector.

Original byte receipts include:

- Resource binders `00925250` / `00925280` / `009252F0` / `00925400`, common helper `009252B0`; semantic registration sites for `64D513E0`, `1DA5EFE3`, `47FCC77D`, `CBF6A2BD`, `C77B9D70`.
- `085146B0` side-record cooking, `08514DC0` user layout, actual pass-link call `0851FC70`, emitter `0008E42A` reading the block's qword count.
- Producer FDE identities for the initialized products and packet copy; **20 complete-FDE hashes, 27 instruction-aligned original-byte spans**. FDE bounds come from the original unwind header, not the next named function. This is not a patch authorization.

| Semantic | Actual producer-backed content | Element stride decimal | Pass0 table offset | Pass24 table offset |
|---|---|---:|---|---|
| `CBF6A2BD` | Type6 actual index scratch bank | 2 | common A qword12 | common A qword14 |
| `1DA5EFE3` | Type10 `BF71B98`, initialized 300-byte slots | 100 | common A qword46 | common A qword48 |
| `64D513E0` | Type3 `C032188`, initialized 256-byte slots | 16 | **not declared in this side** | common A qword54 |
| `C77B9D70` | Type18 `C02EF88`, initialized 1,280-byte slots | 1280 | common A qword112 | common A qword118 |
| `47FCC77D` | Type6 actual record scratch bank | 28 | common A qword136 | common A qword140 |
| `2737F80B` | Independent frame reserve packet / independent default | 4 | passblock A qword6 | passblock A qword4 |

`default_spec_inst` pass0 shares the common side0 declarations (14/48/54/118/140); its different pass side8 declares none of these packet semantics. Do not copy the ped pass0 common side1 layout onto it.

## 2. Positive descriptor-load → actual data-read receipts

The collector walks source CFG edges and propagates **sets** of SGPR definitions to a fixed point. Only a singleton, contiguous scalar-load definition reaching the actual memory instruction establishes a positive descriptor origin. An ambiguous join loses the proof; it is not guessed. All 52 positives survive treating **every** `v_readlane` restoration as unknown, avoiding an incomplete private-spill/write-footprint model.

Each JSON positive contains the stage identity, semantic, table/qword, exact `s_load_dwordx4` descriptor-load instruction hash/operands, actual scalar/vector buffer data-read instruction hash/operands, and preceding decoded arithmetic/predicate context. Descriptor presence alone creates no positive data-read row.

### Type10: actual scalar data reads

| Stage | Descriptor fetch PC → common descriptor bytes | Data-read PCs | Positive count |
|---|---|---|---:|
| PS1500, ped0 | `23F0`: USER2+`170` → s[52:55] | `2548,2550,2558,2560`; `26F4,26FC,2704,270C` | 8 |
| VS1532, ped24 | `29D0`: USER2+`180` → s[16:19] | `2A60..2A90` (7 instructions); `2B44..2B74` (7) | 14 |
| PS1512, ped24 | `1FF4`: USER2+`180` → s[56:59] | `2054..206C` (4); `24F4..250C` (4); `329C,32A4,32AC`; `3974,397C,3984` | 14 |

These are `s_buffer_load_dword*`, not descriptor table fetches. The dynamic scalar byte offset is s106, built by multiplying the selected row by decimal100 (e.g. VS `2A58`, PS1500 `2540`, PS1512 `204C` / `3294`). The sibling row uses `(row+1)*100` (VS `2B3C..2B40`, PS1500 `26EC..26F0`). Source signed-validity branches are preserved; their presence does **not** prove which live native publication owns a row.

Relative byte reads inside each 100-byte element:

- PS1500 and PS1512 first two groups: `[0,8)`, `[8,12)`, `[32,36)`, `[80,84)` in decimal bytes.
- VS1532 groups: `[0,4)`, `[8,12)`, `[20,28)`, `[28,32)`, `[36,44)`, `[44,48)`, `[68,100)`.
- PS1512 last two groups: `[8,12)`, `[84,100)`, `[52,84)`.

This explains why the CPU producer's 300-byte packing (three consecutive 100-byte elements), not its 504-byte CPU row, is the relevant initialized content. It does **not** authorize shrinking to the current extension: the selected numeric row must still join the actual owner's publication.

### Type18: vector data reads with two address components

| Stage | Descriptor fetch | Actual reads |
|---|---|---|
| VS1427, ped0 | `B24`: USER2+`380` → s[8:11] | `D50`, `E14` |
| VS1532, ped24 | `2C00`: USER2+`3B0` → s[0:3] | `2C84`, `2D48` |

All four are `buffer_load_dwordx4` with `idxen=1`, `offen=1`, immediate byte offset `0` or `280`, scalar offset inline zero. The first VGPR supplies the **structured record index**; the next supplies an additional byte offset. With original stride decimal1280, the address expression is `1280*index + dynamic_byte_offset + immediate`, modulo the original instruction/address rules. This is not a byte-only load, and `280` is decimal640, not element640. Lane EXEC and scalar/VCC branches around the reads are retained in the contexts. The first mask path checks a derived subindex; the second includes a source value `<=19` test. Neither is used here as a complete external record-index/lifetime proof.

### Reserve packet: six true data loads per selected pixel stage

| Stage | Descriptor fetch | Actual reads |
|---|---|---|
| PS1500, ped0 | `1FD4`: USER4+`30` → s[20:23] | `2074,207C,2084,208C,20BC,20C4` |
| PS1512, ped24 | `1D38`: USER4+`20` → s[20:23] | `1DE8,1DF0,1DF8,1E00,1E1C,1E24` |

All are `buffer_load_dword`, `idxen=1`, `offen=0`, immediate0, scalar offset zero: decimal4*dynamic-element-index. The arithmetic includes integer min/max selection, three direct indices and three half-indices plus a scalar base (`s28` in PS1500 / `s24` in PS1512). Conditional value masking after a load does not erase the load. This report does not equate that scalar base with a CPU cfg field without a full producer join; the conservative packet receipt below avoids needing that equivalence or a narrower inferred live subset.

There are no original store/query opcodes **among these 52 positive typed-semantic accesses**. This is not a whole-program or final-native-module no-store/query claim.

## 3. Unknowns remain real accesses, not absence

The strict collector retains the complete memory-origin inventory for each selected normal-path CFG:

| Family/ordinal | Reachable instructions | Unresolved descriptor/region origins | Dynamic/nested descriptor-chain uses |
|---|---:|---:|---:|
| 0/1427 | 730 | 27 | 1 |
| 1/1500 | 6547 | 5 | 40 |
| 0/1532 | 2074 | 46 | 19 |
| 1/1512 | 3749 | 0 | 29 |
| 0/103 | 230 | 5 | 1 |

**83 unresolved origins and 90 chain uses are separate classes.** A recovered bank root does not resolve its runtime descriptor selection or possible resource alias. In particular, reconstructed inline V# words and unproved scalar spill reloads are not silently classed as no-access. Zero positive direct reads for `default_spec_inst`, Type3, or Type6 does **not** authorize dropping them, their leases or their initial-content requirements. `contracts.tsv` labels such rows `conservative-not-noaccess`, never unused.

The CFG decoder ports the pinned `decode.rs` length/classification rules, including mandatory literals, interpolation exceptions, full MUBUF opcode, extended MTBUF opcode and **VINTRP opcode bits17:16** (the older Python helper leaves that field at zero). It checks instruction overlap, branch targets and falls off no normal reachable span. It decodes only source-reachable instructions, not post-ISA trailer words that look like instructions.

PS1512 at `49C4` has `VOPC219 v_cmpx_le_f16`, supplied by the separately pinned local `gfx1013_isa_forms.txt`. This is a **static disassembler extension, not evidence that the baseline native decoder/lowerer supports that row**. It remains visible in `supplementary_opcode_rows`.

Three source `s_cbranch_cdbgsys` arms reach external debug callbacks (`s_swappc_b64` at `1088`, `2EF4`, `588`). They remain explicit unclosed frontiers. The normal-path proof uses the existing native decoder policy in `decode.rs:284–295,348–353` (cdbg fallthrough); it does not pretend to prove the external debugger path. Without that declared policy, unconditional original control-flow closure is false.

All three selected side-table parses succeed. No wider catalogue claim is made from the exploratory malformed raw headers. LLVM was not used as a guessed AMDGPU decoder.

## 4. Conservative initialized-content receipt: sufficient conditions, not fabricated publication

No shrinking theorem is claimed. For **each actual producer-issued resource content domain that may be selected**, capture the complete actual publication and its initialized-span ledger, including aliases selected through unresolved/dynamic origins. Do not substitute the current extension's span for an actual shader-addressable owner domain.

A required receipt is:

```text
ConservativeTypedAccessReceipt {
    actual_pass_readiness,
    source_pinned_stage_identity,             // family/ordinal/code + metadata
    original_semantic_and_binding_path,       // common/passblock distinct
    actual_owner_issued_content_publication,  // NOT address/frame/CPU retire ID
    actual_descriptor_domain: [0,E),          // original extent/stride preserved
    initialized_spans: union(owner spans),
    upload_receipt_for_only_initialized_spans,
    content_and_alias_leases,
    final_module_identity,
    physical_read_bounds_and_OOB_equivalence_receipt,
    recording_and_actual_submission_completion
}
```

The **source-level conservative access set is all of `[0,E)`**, independent of predicates or dynamic indices. An issuer cannot approve it merely because common binding exists or the owner has a finite capacity. The following must all hold:

1. The source admission interval protects IDs, selected bank, descriptor extent/stride, resource aliases, bytes and initialization ledger through coherent capture. Publications/leases come from the real owner, not a copied pointer vector or invented generation.
2. The retained initialized intervals cover every byte of `[0,E)` **and every physical backing read used by the final native module**, including width expansion. The collector's ordered union checker detects holes and overlaps; summing interval sizes is insufficient.
3. Upload only source-proved initialized intervals. A non-published free-list slot or pool tail is not title content. If complete coverage is not established, native admission stays closed for that access; no invented zero bytes, tail copy, dynamic-index clamp/remap or counterfeit pass/TLS mirror repairs the proof.
4. Check the actual final module's stage-local descriptor identity, physical widths, queries, bounds and source-equivalent out-of-bounds behavior. Reflection identity alone is insufficient. Every final binding not covered by the captured publications is an unresolved admission requirement.
5. Retain the content generation against **overwrite as well as destruction** through recording and real submission completion. CPU return/drain, bank age and callback return are not completion.

**Sufficiency argument:** if every physical read address of the admitted final module is either (a) within the covered retained publication, or (b) handled by a proved source-equivalent OOB operation without an uncovered backing read, then no such read can observe an uninitialized/recycled CPU tail. Covering the entire actual descriptor domain is a conservative superset of every in-domain source read; predicates may reduce the true set but are unnecessary to that retention proof. This argument is conditional on actual receipts, not an assertion that the current implementation produces them. Unknown origin/alias identity fails admission rather than being erased.

### Initialized products that may populate the ledger

- **Type3:** successful `065426C0` packs sixteen `{float3,zero}` rows, all 256 bytes. Do not read unallocated capacity/free-list payloads. The independent raw CPU return operation remains exactly the parent's recovered operation.
- **Type10:** successful `065358F0` packs three 100-byte source fragments into all 300 bytes. Retain every actually addressable owner-issued slot publication; do not copy the 504-byte CPU source row or an untouched pool tail.
- **Type18:** successful `0653C3A0` copies exactly `500` bytes into its 1,280-byte slot; the reserve pool is a different backing.
- **Type6:** retain all relevant actual selected index/record bank publications and their initialized spans. The two successful products are `2*n` and `28*n`; either half may fail independently after its cursor advances. A u16 index can target outside the extension's own record interval. **No same-extension liveness/range proof exists here.** Missing possible bytes keep admission closed; preserve partial publications and cursor outcomes.
- **Final u16 widening:** baseline `mem/lower.rs:334–337` obtains 16-bit data by a 32-bit backing load. An odd index count can leave a two-byte tail insufficient for that load. A source-tight `2*n` ledger alone does not close final access safety/equivalence. Require real initialized adjacent backing bytes and correct logical bounds, or a separately proved safe final lowering; never manufacture source tail contents.

### Frame packets have a positive full-initialization proof

For original cfg decimal64/64/96/32 and whole source row counts2/2/3/1, the copy produces `[0,128*n)` and `[4*cfg,4*cfg+64*n)`. Since `cfg=32*n`, the intervals meet and cover all `6*cfg` bytes: decimal384/384/576/192. The collector checks all four equations. It also checks that a partial one-row cfg64 packet leaves a hole and is **not** admitted by the same claim. Original independent default `C02F010` owns decimal576 initialized zero bytes; it is not an alias of a reserve row or any frame packet.

`014A8070` really copies reserve rows into CPU frame-arena packets. **The later original stride4 binder does not copy those bytes:** `0653C670 → 00933580 → 00936560` encodes pointer/count; original stores at `009365D6/D9/E3` are included. A native owned initialized-byte upload and its copy-complete receipt are **required new native operations**, not an original transient memcpy. After that real copy, native uses retain the frame upload's contents; before it, source frame-arena storage must remain owned. The parent owns ordinary/750/908 packet selector and lifetime integration.

## 5. Native reflected descriptor requirements and handoff

The source reflection rules in pinned `reflect.rs:1378–1404,1406–1473,1664–1694` identify the expected kinds for the positive original operations:

- Type10 scalar reads: read-only **StorageBuffer** by default; scalar-only variants may be UniformBuffer only if the actual lowerer uses `prefer_uniform` and the real full binding is compatible.
- Type18 raw dword vector reads: read-only **StorageBuffer**, real decimal1280 stride, both structured and byte offset operands retained.
- Reserve raw dword reads: read-only **StorageBuffer**, real decimal4 stride.

There is no typed `buffer_load_format*` among these positive semantic reads. Do not replace their raw storage contract with an inferred float texel view. The whole program has other formatted/bindless resources; they are outside this simplification.

These are **source rules, not a captured final descriptor list**. `mem/spirv.rs:752–765` can emit `OpArrayLength` plus physical buffer loads even though the original ISA has no query opcode. Conditional scalar/EXEC paths and a result later discarded do not establish an absent reflected descriptor. Final SPIR-V, readiness and actual stage identity remain part of admission; binding relocation does not turn a VS semantic claim into a PS claim.

Parent integration must consume the conservative receipts through its existing typed/native buffer/range/upload owners, preserve operation-specific raw type3 CPU returns, and implement source admission/partial outcome/abort/completion wiring. This directory creates no second catalogue or installed API. It does not claim the parent's production gate can open from these source receipts alone.

## 6. Reproduction and review

```bash
cd "$HERMES_KANBAN_WORKSPACE"
unset PYTHONPATH PYTHONHOME
py -3.12 -B docs/engine/native-world-typed-shader-reads/reproduce.py --write
py -3.12 -B docs/engine/native-world-typed-shader-reads/reproduce.py
```

`--archive` and `--forms` may relocate identical local inputs, never change their pinned identity. `--write` writes only owned `evidence.json` and `contracts.tsv`; default verifies both and the canonical-LF extractor digest without rewriting them. Original ELF and archive hashes remain raw-byte hashes. The committed README is the interpretation; it is not a substitute for the original-byte/code/metadata collector.

Independent read-only review found and prompted these joined corrections: explicit VINTRP opcode extraction; distinguish unknown origins from dynamic chains; remove all unproved spill provenance from positive proofs (52 positives unchanged); require final physical access width/OOB equivalence, especially the Type6 u16 tail; regenerate after the final extractor edit. No test/build/boot was run for that review.
