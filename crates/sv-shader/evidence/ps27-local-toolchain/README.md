# PS27 authorized local-toolchain recovery

**Evidence delivered; PS5 instruction contract still not closed. `shader_acceptance: false`.**

New, independently useful compiler evidence was recovered rather than repeating the prior one-mip or emulator proof. Scarlett's symbol-backed SP3 decoder explicitly defines split MIMG opcode **A0 = `IMAGE_SAMPLE_A`**, flags it **`OPF_GRADADJUST`**, and counts **two contiguous address VGPRs for 2D, A16=0, NSA=0** (one packed VGPR for A16=1). No extra per-pixel scale or explicit derivative operands occur in that tool's A0 path. NewBE's sampler intrinsic producer sets **descriptor dword2.bit31** and replaces **dword3** with the supplied adjustment value. These are **Xbox comparison facts, not an automatic PS5 contract**.

## Deliverables

- `contract.json`: schema_version 1 fact ledger with proved/inferred/unknown, source hashes and spans, explicit PS5 applicability, tool execution flags, remaining gaps and exact commands.
- `binary/README.md`: concrete tables, branches, callers, build/PDB pairings and normalized count pseudocode. Addresses are PE RVAs plus file offsets, not title ELF VAs.
- `binary/artifacts.tsv`: twelve hashed compiler/disassembler DLL/PDB artifacts; ToolKit and GameKit builds remain distinct.
- `binary/static-receipt.json`: independently replayed table records, operand types, focused Capstone instruction transcripts, code-window hashes and analyzer identities. This retains analysis output, not DLLs, PDBs or shader payloads.
- `inventory.json` / `inventory.py`: bounded filesystem/extension metadata inventory and immutable prior evidence pins.
- `binary/recover.py`: runnable static extraction capability, no target execution, no cache or network acquisition.
- `make_contract.py`: assembles the machine ledger from those receipts.

## Authorized roots checked and negative boundary

The final inventory does **not** prune build/Release/target directories or depend on a small filename keyword set; that preliminary filter missed `xbsc_xs` and was replaced. Every candidate with an explicitly listed executable/library/archive/PDB extension is recorded, not only name-selected ones. The extension list, token list, case-insensitive basename matching and per-root omissions are recorded in the JSON itself. The per-root bound is 200000 files, with no bound reached and no walk errors. `.git`, `node_modules`, symlink/junction descendants are excluded; archives are not expanded. Therefore this is a concrete, reproducible negative candidate inventory, not a proof of absence across all local data or opaque archive contents.

| Root under `D:/SkylineVice` | Files checked | Binary/library/archive/PDB candidates |
|---|---:|---:|
| `_SDK` | 24245 | 1913 |
| `_ref/KytyPS5` | 743 | 2 |
| `_ref/kyty` | 2051 | 2 |
| `_ref/kytyVI` | 2158 | 2 |
| `_ref/GTAVI-Recomp` | 75 | 0 |
| `_ref/Darner` | 542 | 0 |
| `external/AnyPS5` | 81331 | 57 |

No identifiable Sony/Prospero/Orbis/Agc compiler or driver candidate was found by this boundary. `_SDK` yielded Xbox GDKX261000 tools, including `dxcompiler_xs.dll`, **`xbsc_xs.dll`**, **`newbe_xs.dll`**, matching ToolKit/GameKit PDBs, and `ShaderRecompiler.exe`; no tool was executed as a target. Non-SDK binaries are concrete winpthread, allocator redirectors, image/audio-codec/sample utilities, enumerated in `inventory.json`, not an unexamined 'no files' assertion. No leaked SDK was fetched or assumed to exist.

Strongest available lead was followed to actual binary semantics: DXC dynamically delegates raw disassembly to XBSC; ToolKit XBSC contains the SP3 tables absent from smaller GameKit XBSC. The dedicated ReverseEngineer recovered those call chains and the NewBE descriptor producer; the parent independently re-read all 12 artifact hashes and replayed the six opcode rows, six operand rows and five selected code windows using `binary/recover.py`. Exact supporting details are in `binary/README.md`. **Replay coverage is deliberately narrower than the specialist report:** `recover.py` re-reads both opcode/operand tables, count branches, one split-decode branch, sampler builder and bitfield helper. The OPF label pointer identification, DXC delegation chain, target-selector/triple identification and GFX10's separate split-decode branch presently rest on the dedicated ReverseEngineer report with exact binary hashes/offsets; the receipt does not independently replay those symbol/branch discoveries. Do not describe the entire specialist map as independently reproduced.

## What the actual new comparison establishes

1. Opcode extraction uses low7 bits at18 plus high1 bit at0, not low7 alone. The table lookup for `GFX10_A` at RVA 0x6F9600 and `GFX10` at 0xA67740 explicitly identifies A0; ordinary SAMPLE is 0x20.
2. A0 and SAMPLE have the same count-relevant flags and `vdata,vaddr,srsrc,ssamp` operand rows. A0 differs in the GRADADJUST flag; SAMPLE_D sets the explicit DERIV count flag. The mimg_acnt branches produce the ordinary 2D span, so an extra scale-operand hypothesis is **not supported for these Xbox tool paths**.
3. The NewBE gradient matrix builder verifies a four-element sampler vector, sets lane2.bit31 and inserts its argument into lane3. It proves an **enable producer**, not the texture hardware's disabled branch. Matrix packing, lane pairing and NaN/uninitialized operand behavior do not follow from it.
4. Supported target identification is Xbox `amdgcn-amd-xbox-gfx10`; XBSC target enum 2 maps to tool label `GFX10_A`. Neither label identifies Sony gfx1013, nor guarantees every DIM/view is legal. The host PE machine is AMD64; confusing that with the target GPU architecture would be wrong.

## PS5 obligations preserved

Immutable prior evidence is read from Git object `7e9e7b931de5099160537e1f0b61fc58fedc67d0`, not edited. `inventory.json` pins the exact README/provenance/primary-xml-audit Git blob bytes. **Reproduction dependency:** that object is not an ancestor of this worktree HEAD; retain the parent's `skylinevice/t_e41483b0-recover-ps27-partial-exec-derivative-sou` branch or import its evidence commits before pruning refs/GC. Hashes alone cannot reconstruct missing Git blobs. Actual PS27 remains key 734c34ed9656097d, code SHA ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c, header SHA 99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36, sample 0x1D0, A16=0/D16=0/NSA=0, sampler `[0x92,0xfff000,0x06500000,0]`. This task does not re-extract source payload or repeat the completed one-mip analysis.

The comparison suggests a specific address-layout bridge worth composing with independent PS5 evidence; it does not supply that bridge. Exact PS5 implicit derivative pairs/order, inactive never-written operand consumption, disabled-adjust/nonfinite result/LOD semantics and matrix packing remain unknown. Retired lanes' defined coordinates must be retained. No fixed LOD, default-zero coordinates, recomputation of parked coordinates, full-quad undefined shortcut, config8 skip or relaxed shader refusal is authorized.

No additional missing **implementation** capability was identified: existing trusted static tools work, and a bounded reproducible extractor is delivered. A second emulator/PC test or another one-mip task cannot manufacture Sony authority. Parent `t_e41483b0` combines the independent public-opcode/mechanism siblings and chooses any genuinely new exact prerequisite; completing this evidence card does not complete that proof or downstream PS27 admission.

## Exact reproduction

From this private worktree root:

```sh
py -3.12 -B crates/sv-shader/evidence/ps27-local-toolchain/inventory.py
python -B crates/sv-shader/evidence/ps27-local-toolchain/binary/recover.py
py -3.12 -B crates/sv-shader/evidence/ps27-local-toolchain/make_contract.py
```

`python` here is the existing Hermes Python environment with Capstone5. The second command rehashes the twelve pinned artifacts before reading fixed locations and records the installed LLVM analyzer paths/hashes/versions. It invokes only `llvm-pdbutil --version` / `llvm-readobj --version`, not a compiler DLL. Prior symbol recovery used the existing LLVM utilities, with paths under the local Microsoft WinGet LLVM-MinGW installation as recorded in `binary/static-receipt.json`:

```sh
GXDK='D:/SkylineVice/_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted/2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/GXDK'
llvm-readobj --file-headers --coff-debug-directory "$GXDK/bin/Scarlett/xbsc_xs.dll"
llvm-pdbutil dump -summary -publics "$GXDK/toolKit/symbols/Scarlett/xbsc_xs.pdb"
llvm-pdbutil dump -summary -publics "$GXDK/gameKit/symbols/Scarlett/newbe_xs.pdb"
```

Large complete symbol dumps need not be committed. Only focused identities/addresses and analytical excerpts are retained. The final collector returned verified_artifacts 12, opcode_records 6, operand_rows 6, code_spans 5. Inventory returned 1976 candidates across seven completed roots. No tests, builds, GPU, window, title, compiler execution, network fetch, canonical database or shared-cache mutation occurred. Only the new `crates/sv-shader/evidence/ps27-local-toolchain/**` files belong to this change.
