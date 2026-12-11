# PS27 public A0 implementation lineage

**Evidence/capability delivered; complete PS5 execution contract NOT recovered.**
`contract.json` has schema_version1 and shader_acceptance:false. Keep the existing
PS27 acceptance gate. Completion of this prerequisite delivers the public-source
investigation and a working CPU collector, not permission to lower PS27.

## New findings, not another PDF-absence check

1. **AnyPS5's address-layout acceptance is inherited.** Commit
   `8e6614500a7eb1a3d6f1d1acf7be0b73acfef034` explicitly credits Kyty for `_a`
   keeping the plain address layout. Its implementation therefore is not a second,
   independent console recovery.
2. **The Kyty chain ends at an alias in its initial public snapshot.** Walked paths:
   `recompiler/frontend/decode/ImageOps.cpp` ->
   `recompiler/decompiler/ImageOps.cpp` -> `recompiler/ImageOps.cpp`. Initial commit
   `147188b143f67c27d8da396e759c19336f64c105`, lines141–162, already treats A0 as
   `image_sample_a` with no extra operand flag. Commit
   `88c351f0fa5ea7de7916389bcf62f5337726ec54` adds Adjust and word3 scratch-bit
   canonicalization, accompanied by synthetic resource-tracker tests. It does not
   recover a console derivative contract. `history-receipt.json` records the
   bounded per-path history and rename walk.
3. **The apparently relevant Kyty A0 fixture is compile-only.** At pinned current
   `d3e325159e5ce6cdb580c6f6b360430489fd0cda`,
   `tests/ShaderRecompilerComputeTests.cpp:44615–44634`,
   `ImageSampleOpcodeAliasUsesNormalCoords` sets `test.compile_only=true` and
   requires generated explicit-LOD SPIR-V. The adjacent A16 GPU fixture uses
   ordinary opcode20, not A0. Neither supplies a PS5 A0 hardware result.
4. **Current emulator agreement is an implementation model.** Kyty's decoder
   models DIM2D A0 as two address components and DMASK15/D16=0 as four32-bit return
   registers. Pixel sampling uses native implicit LOD; Adjust does not recover
   exact console derivative pairs. It strips word3 terms confined to mask
   `0x3ffff000`. The code is not an authoritative definition of the enable bit,
   gradient matrix, never-written input or nonfinite result.
5. **Two additional public implementations do not close that gap.** PS5PCEM
   `3c7922d262b0549fc8c5b52ad08197ed10033383` documents a gradient-free A0 alias;
   its decoder sets `adjust`, but the consulted entire `spirv.zig` never reads
   `image_sample_flags.adjust`. RPS5E
   `22e26be3326a3d06fe1f5dd937a0fa8fcf996196` decodes A0 explicitly and implements
   similar sampler-word canonicalization. Their cited sites provide implementation
   choices, not independent PS5 measurements. Similar code does **not** by itself
   prove one project copied the other.
6. **A compiler corpus, not just documentation, was decoded.** LLVM
   `9cf287fe8f87956ae95e6100a58dd35f9e509d92` supplies207 MIMG encoding records
   (96 distinct OPs) in `gfx10_asm_mimg.s` and18 (3 distinct OPs) in `gfx1013.s`.
   Correct split-field decoding finds no A0 record in either; gfx10 has3 A2
   records. All NSA counts and exact encoding-comment lines are retained. These
   two files are bounded negative evidence, not proof of hardware illegality or a
   whole-repository completeness claim. LLVM's ordinary SAMPLE WQM marking and
   helper-undefined comments cannot define PS5 A0's inactive coordinates.
7. **The published PC oracle was traced to its actual script, not promoted.**
   The content-pinned `brumskysb/66c7c59e9711fcb758acd50811455eff` script patches
   word0 bit0, uses nearest filtering and S# word2=`0x01000000`, DMASK1 and16
   texel-centre samples. PS27 uses word2=`0x06500000`. Its claims worksheet
   expressly excludes gfx1013. This is not a partial-EXEC, retained-coordinate or
   NaN/Inf experiment. The script was read, **never executed**.

8. **AMD ROCjitsu was followed to the merged implementation and tests.** At
   `ROCm/rocm-systems` merge `ed6f1a46f9dfecc8c608886da64e7bbac32f58be`
   (PR15503), the generator explicitly excludes suffix A. Its ordinary gradient
   model uses origin=`lane&~3`, right=origin+1 and bottom=origin+2, but
   `shared/image_sample.h:401–403` refuses partial quads before GFX11 when
   gradients are needed. Asymmetric coarse-pair captures in the primary tests
   are attributed to gfx1100/gfx1201, not gfx1013. The same source skips implicit
   LOD gradients for one level and equal min/mag filters; that is useful concrete
   model evidence, not PS5 A0 authority. No fetched code or test was executed.

All precise source URLs, full commit/content pins, SHA-256 values and spans are in
`sources.json` and each `contract.json` fact. Only metadata and authored analysis
are committed. Downloaded public source text stays in ignored `.cache/`.

## What remains unknown

For actual key `734c34ed9656097d`, sample PC1D0, OP A0, A16/D16/NSA0 and
S# `[0x92,0xfff000,0x06500000,0]`:

| Contract part | Result |
|---|---|
| Address count/order | Candidate two32-bit coordinates u=v6, v=v7; still inferred for PS5 |
| Return | Candidate RGBA=v0..v3 at DMASK15; still inferred for PS5 |
| Exact quad lane order and derivative endpoints | Unknown |
| Inactive retained versus never-written coordinate consumption | Unknown |
| Adjustment enable/word3-zero interpretation | Unknown |
| Disabled-adjust result with nonfinite/undefined gradients | Unknown |

The original shader identity and raw fields are inherited from the hash-verified
`7e9e7b931de5099160537e1f0b61fc58fedc67d0` evidence, **not freshly extracted in
this task**. Its established parked-lane coordinate contributions must still be
preserved. Neither zero seeding, fixed LOD, recomputing parked coordinates,
blanket whole-quad poisoning nor dropping the opcode's high bit is justified.

The sibling owns local proprietary toolchain inventory. This task did not inspect
it. Parent `t_e41483b0` decides combined acceptance after combining independent
routes. Do not spawn a duplicate exhausted public/one-mip producer search from
this checkpoint. A missing PS5-primary fact remains a semantic capability gap,
not a user architecture decision.

## Working collector and receipts

From this private worktree root:

```sh
unset PYTHONPATH PYTHONHOME
py -3.12 -B crates/sv-shader/evidence/ps27-public-opcode/collect.py
# Recollect from the exact cached public source bytes, without network:
py -3.12 -B crates/sv-shader/evidence/ps27-public-opcode/collect.py --offline --output crates/sv-shader/evidence/ps27-public-opcode/.cache/offline-receipt.json
```

The collector fetches only content/commit-pinned public text, verifies every
length/SHA-256, checks three immutable prior Git blobs, decodes explicit LLVM MC
instruction-boundary encoding records with the full8-bit OP, and extracts the
exact A0 fixture's compile-only property. It never interprets arbitrary shader
streams, downloads SDKs or executes fetched code. Cache contents are rehashed.
A mismatched source stops collection rather than substituting an emulator guess.

Actual online collection verified29 public source objects; both corpus A0 counts
were0. `tool-receipt.json` contains the exact result, source line inventories,
collector/manifest hashes and explicit false execution flags. Offline collection
was also exercised, with equal source/corpus metadata. This is evidence collection
and metadata validation, **not a regression test suite, build, GPU/window fixture
or title boot**. No shared runtime files or shader acceptance logic changed.

Lookup limitations: grep.app returned429; one search-discovered Xbox repository
returned451. Neither failure is counted as source absence or semantic evidence.
The consulted public implementations and primary compiler files are fully pinned;
this report makes no assertion about every public/private implementation in
existence.
