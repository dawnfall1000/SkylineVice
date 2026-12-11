# Selected lighting/shadow joins — implementation handoff

Task `t_4864aa68`, coherent baseline `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`.
This directory is an **evidence and typed-interface prerequisite**, not installed lighting.
Its owners are the already-created CPU (`t_cd58d72d`), GPU (`t_149907e3`) and
shadow (`t_4528b905`) implementation cards. They must merge this contract commit,
not import a renderer mirror. No runtime owner or installer is changed here.

Read the upstream `docs/engine/native-firstframe-lightpost-contracts/README.md`
first. Its supersession of the early lighting notes remains in force. The new
ELF/stage facts below supersede its **remaining-open selected seams**, including
one incorrect packer offset and incorrect decompiler-based scalar gates. Do not copy stale offsets from the old shard notes.

## Reveal index closure supplement — t_0847744c

`reveal-native-index.md` is the finished original-ELF/ISA source diagnosis and
implementation brief for checkpoint7e19b9fd. BC56297B+218 selects **C042D08**, the
actual existing R32_SFLOAT `SCENE_TARGETS[13]` sampled primary. Its independently
packed+21C neighbor is BF1A438. Creation copies uninitialized stack data; main-view
036A611F/036A6712 refresh establishes the actual image-index publication.
`reveal-indices.tsv`/`reveal-index-census.json` enumerate all18 stages (44 dynamic
fetches,528 samples), numeric/control paths and162 byte-pinned same-width edits
for a direct native binding. `reveal-source-evidence.json` pins CPU and content
producer CS280, and documents the required native lifetime seam.
`audit_reveal_indices.py` checks the supplied original artifacts without execution.
This supersedes generic-array sufficiency for reveal, not the separate CS124 N1
contract. No runtime owner/transform is installed here; original verification.json
remains the historical t_4864aa68 receipt. New receipt: reveal-verification.json.

## Findings which change the implementation

* **The first mixed resource word is at light record +0x30, NOT +0x34.** Original
  ELF stores `00C91135/00C928E5` write +0x30; +0x34 contains another packed numeric
  word. Pseudoc `00C90510:1639–1642` says exactly `out[12]`, `out[13]`. CS124 really
  reads +0x30, masks its low 24 bits, then queries/samples that texture. Clearing
  +0x34 would corrupt numeric data and would not remove the descriptor index.
* The high8 scalar at +0x30 is **independent of resource presence**. ELF
  `00C9108E/92` and `00C9109C/A0` compare L.f32+0x324 with1/0; +0x4C/+0x60
  have their own numeric clamp inputs. The upstream pseudo-C-derived presence
  rule is superseded. `packed-lanes.tsv` and `cpu.md` give the correction.
* The selected five-effect census has **three distinct live light-record
  programs**: conservative proxy **PS344**, classifier **CS124**, and infiniteRR
  **CS273**. Proxy PS343/344 also load the depth-bin footer. The earlier compute-only
  census missed the PS consumers. CS278/282 remain unrelated reset/fallback proof.
* Resource paths: PS344 records `USER[0]+0x50`, bins `USER[0]+0x20`;
  CS124 records `USER[2]+0xB0`; CS273 records `USER[2]+0x1B0`, not +0x1E0.
  The actual record-load PCs/widths/offsets are in `light-loads.tsv`. There is
  **no selected record load of +0x4C or +0x60 in these three programs**; this is a
  bounded fact, not authorization to erase those resources from other consumers.
* Exact sort equality/NaN preservation does **not** require guessing a total
  order: retain the original **CPU-only sort primitive** and its two helpers,
  called over native 32-byte rows carrying semantic snapshot ordinals. All 15
  float branch instructions are recovered in `sort-branches.tsv`. `ja` is ordered
  greater; `jbe` includes equality and unordered. The sort is not stable. Its max
  fold is comparison-visit ordered and uses SSE second-operand max behavior.
  `cpu.md` gives the exact SysV aggregate call and lifetime preconditions.
* The indirect allocation is **800 bytes, 25 slots × 32**, not the CPU quad
  payload. Raster **CS121 and RT CS122** both write `(0,1,1)` to each slot's first
  12 bytes. **CS127 has local size 25×1×1** and updates X with its actual count/
  scale calculation. The reveal reads 18 slots from that same allocation.
* Every reveal variation 0–17 has actual image stores to **both** resources
  `USER[2]+0x660` (semantic `D21DC24E`, owner+0x78 → BE85BF0) and +0x640
  (`99822A87`, owner+0x7A → packed-scene writable companion). The first aliases
  BE85BE8's backing; its sampled reader is `00931B10`/C0369F4. `reveal-storage.tsv`
  lists the stage identities, store PCs and checkerboard differences.
* **Only reveal variations 9–17 (PPPC) load the CPU quad payload** via
  `USER[4]+0x30`, semantic `277A0A74`, owner+0xA4. They read four float4 planes per
  64-byte quad. Variations 0–8 retain a declaration but no such load. This is the
  missing BE7EF20/BE846A0 → selected storage-consumer join, not argument generation.
* The alternate async arm is now selected statically: `RTDistantShadow`4/5,
  **CS1143/1144**, same finalization stages for Base/BVH8. Source is the selected
  RT intermediate or the original optional-context image fallback when that
  selected slot is null. It writes BF0; see `async-finalize.md`.
* N1 publication requires a **complete actually bound-consumer manifest**, not
  approval of only three local programs. Unknown required material readers may
  not see a shared N1 buffer. See `lighting.md` for checked-private versus shared
  binding admission.

## Deliverables and ownership

| File | Purpose |
|---|---|
| `cpu.md` | Exact gather/resource split, sort equivalence decision, numeric N1 ABI, histories, CPU worker brief |
| `lighting.md` | Selected shader load/bit uses, native resource remap, legacy/tiled recording brief |
| `shadow.md` | Allocation/CPU-plane/argument/storage joins, branch-qualified recording brief |
| `async-finalize.md`, `async-finalize-{inventory,routes}.tsv` | Actual non-reveal finalizer selection, source/fallback, shader store joins |
| `packed-lanes.tsv`, `capability-frontiers.tsv` | Corrected numeric/resource lanes and precise existing source-feature failures |
| `interface.rs` | Compile-checked shared type definitions; design API, **not linked/installed runtime** |
| `admission.tsv` | Supported source contracts versus remaining native capability/producer work; no fake recorded result |
| `inventory.tsv` | Original selected technique/variation/pass → stage links |
| `semantic-routes.tsv` | Full selected side-table semantic/class/resource-path map, including declaration-only entries |
| `light-loads.tsv`, `sort-branches.tsv`, `reveal-storage.tsv` | Instruction-bound evidence for the three requested seams |
| `selected-reflection.tsv` | Pinned earlier offline reflection/lowering results, rejoined against original selected keys/lengths |
| `outside-selected.tsv` | Other base-member effects declaring these shared semantics; **not a load-liveness claim** |
| `evidence.json` | Original ELF, function-region, stage/header/code digests and extraction counts |
| `names-queue.tsv` | Canonical-IDA contribution, not an applied database change |
| `recover_selected.py` | Reproduces original inputs/joins; raw stage bytes/listings stay in private target |

Resource and API names in the three briefs are native design names. Effect,
selector, hash, byte offset and original ELF VA claims are source facts. Types
`R`/`C` in `interface.rs` are existing coherent resource/lease and frame-completion
owners supplied by the integrator, not proposed replacement registries.

## Pins, scope and reproduction

Original ELF SHA256:
`8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
REA opened that exact ELF and independently read its headers:
`ev_50d3d34d469289ea866ea2ff4a837c84268ec19df31489a3456d697c0cb2e8ed`.
It is sectionless for the requested code ranges: `llvm-objdump -d` returned no
section overlap. The recovered listings use ELF **PT_LOAD virtual-address →
file-offset** mapping and Capstone, not ELF-VA-as-file-offset guesses.

`P` below means the shared, read-only `D:/SkylineVice/target/pseudoc/<AA>/<VA>.c`.
The original resource/stage input is `F:/GTAVIPS5/shaders.rpf`, base member
`0x40000`. Original/generated shaders are **not committed**. Fresh extraction
recovered 320 links, 169 unique selected stages, 27,948 semantic rows, and 379
light/bin declarations, of which 14 stage-link rows have reflected descriptor
loads. The same PS appears in four variations; 14 is not a count of distinct
programs. A separate 679 effects declare shared semantics outside this selected
census; no global dead-field claim follows from the selected set.

`selected-reflection.tsv` is the prior actual offline report, SHA256 recorded in
`evidence.json`; this run did **not** rerun its lowerer or validator. Original
extraction checks every selected stage key and length and hashes the fresh raw
header/code. `153/169 lower+spirv-val` belongs to the prior report, not a new GPU
execution or proof that the fixed-descriptor backend admits those programs.

Reproduce from a private worktree, using its static disassembler (the command
below names the earlier coherent task's **private** static tool binary):

```sh
python crates/skylinevice-arena-host/src/post/native_lighting/contracts/recover_selected.py \
  --archive F:/GTAVIPS5/shaders.rpf \
  --elf D:/SkylineVice/_decomp/ps5-retail/eboot.elf \
  --reflection D:/SkylineVice/.worktrees/t_8f8a6199/target/lighting-closure/lower-report.tsv \
  --disasm D:/SkylineVice/.worktrees/t_8f8a6199/target/build/debug/disasm.exe \
  --out target/selected-joins/fresh --publish
rustc --edition 2024 --crate-type lib \
  crates/skylinevice-arena-host/src/post/native_lighting/contracts/interface.rs \
  -o target/selected-joins/lighting_contract.rlib
```

The memory-access encodings and scalar branches, not the disassembler's
human-friendly VALU register spelling, establish the cited field uses. In
particular its VOP3 FMA destination spelling can say `sN` for a vector destination;
do not propagate that presentation error into a register analysis.

No tests, title, GPU/window, boot, main-tree write, wk-r57 build, database mutation
or broad installer modification was performed. Static verification results are
in `verification.json`. No fact here licenses forcing GI/RT off. No irrecoverable
loss of the supplied selected shader bytes was found: remaining shader/backend
failures are **implementation work with available source bytes**, not a reason
to give up, fabricate outputs, or declare the overall milestone complete.
