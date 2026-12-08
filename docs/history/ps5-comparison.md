# PS5 comparison — startup unit-quad geometry

**The supplied PS5 executable contains readable x86-64 code.** The function at PS5 ELF virtual address **`0x063ef440`** initializes the same unit-quad geometry as Scarlett title RVA **`0x0325d620`**. The data used by the function, its arguments, the caller's box-then-quad sequence and the fields read by its consumer establish the role independently of instruction similarity. Suggested analyst name for the two functions is `InitUnitQuadGeometry`. The original developer symbol is unknown.

## Input and format

| File | Size | Full-file SHA-256 |
|---|---:|---|
| `Z:/Games/GTAVIPS5/eboot.bin` | 195,555,354 bytes | `4a8b2d1dc72d7f8320b98a61293cd9a0aad3a99d61b375e4a99e436afc13f3b1` |
| `G:/GTA6-Dump/game_scarlett_master.exe` | 120,181,760 bytes | `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993` |

AnyPS5 was reviewed at commit `184c5100c16702818cf09639a47ff1b17024943a`. Its relinker expects a plain, already readable ELF. Its inspector reads container metadata. The separate SELF utility gets payload offsets from SELF records, checks their sizes against the inner program headers, and screens load-segment entropy. I read the pinned sources and applied the relevant checks locally without running upstream code. [Usage, lines 38–54](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/docs/user/USAGE.md#L38-L54) · [Metadata inspector, lines 16–35](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/tools/inspect_self.py#L16-L35) · [Segment selection, lines 184–196](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/tools/unwrap_self.py#L184-L196)

The file begins with SELF magic `4f 15 3d 1d`. Its inner little-endian ELF64 header starts at file offset `0x1a0`, specifies machine 62 (x86-64), type `0xfe10`, entry VA `0x04366790`, and 14 program headers of 56 bytes each. A direct `llvm-readelf -h` on the outer file reports an unrecognized object. Reading the executable load record at its actual file location resolves that discrepancy. Entry instructions at file offset `0x43aed60` include a coherent stack frame, an argument-vector read and direct calls inside executable code.

The table gives the five nonempty `PT_LOAD` mappings. Entropy is the minimum over the start, middle and end 64 KiB samples of each segment in bits per byte. All five minima fall below the pinned utility's 7.5 threshold. Entropy alone cannot establish that bytes are code. The function and cross-references below supply that evidence. The physical locations are from the SELF records, whose `0x800` flag, program-header index and byte size agree with the corresponding program headers. [Input entropy check, lines 318–344](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/tools/unwrap_self.py#L318-L344)

| Header index | ELF flags | ELF VA | SELF file offset | File bytes | Memory bytes | Minimum entropy |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 1 | `0x0` | `0x485d0` | `0x8f692dc` | `0x8f692dc` | 5.5763 |
| 1 | 4 | `0x8f6c000` | `0x8fb93b0` | `0xf5cec0` | `0xf5cec0` | 3.9951 |
| 3 | 6 | `0x9ecc000` | `0x9f18b90` | `0x5219e0` | `0x524000` | 0.0125 |
| 7 | 6 | `0xa3f0000` | `0xa43e4f0` | `0x7ee4b6` | `0x43d54e8` | 1.2140 |
| 8 | 0 | `0xe7c54f0` | `0xac33c10` | `0xe48b58` | `0xe48b58` | 2.8285 |

For static IDA/Ghidra comparison, use x86-64 little-endian and the ELF VAs. Within a file-backed span, `SELF file offset = record offset + (ELF VA − segment VA)`. For example, the quad constructor starts at file offset `0x6437a10`, and the constant it reads is at `0x9e69240`. Applying the text segment's bias to the constant would give the wrong location. REA's local `inspect_byte_entropy` independently confirmed the full PS5 digest and a 6.5840-bit first text sample, evidence `ev_4a4559f352101e089d9de4e201acf418a8d7e5a4eaa45d17a76aa4da6ce49b2c`.

## Evidence for the function name

| Check | PS5 ELF VA | Scarlett RVA |
|---|---|---|
| **Data identity** | VA `0x9e1be90`, file `0x9e69240` | RVA `0x63dd350`, file `0x63dc150` |
| **Four vertices, six indices** | `0x63ef4d0` reads the vertex data. `0x63ef523/0x63ef528` set count 4 and stride 12. `0x63ef584` reads indices from the data block at offset `+0x60`. `0x63ef59d` sets count 6 before the call at `0x63ef5ae`. | Constructor `0x325d620` sets stride 12 at `0x325d63e`, count 4 at `0x325d676`, and reads the starting vertices at `0x325d698`. Index load `0x325d6be` precedes count 6 at `0x325d6d9` and factory call `0x325d6e6`. |
| **Independent caller** | In one caller, `0x64d4623` calls the 8-vertex/36-index box constructor `0x2c22960`. It copies the result to static storage, then calls the quad at `0x64d4662` and publishes that result. | In one caller, `0xcc572c` calls box constructor `0x5c0c2b0`. After copying that owner, `0xcc576f` calls the quad. |
| **Independent downstream consumer** | The quad publishes vertex/index objects at owner `+0x68/+0x70` and calls `0x2c22a80` at `0x63ef5ba`. The box also calls it at `0x2c22a52`. The callee reads those two fields at `0x2c22aae/0x2c22ab2`, then writes stream pointers, counts, stride and format into a triangle geometry row. | The corresponding owner fields are `+0x70/+0x78`. Quad and box call the same row writer `0x5c0c3b0` at `0x325d6f2/0x5c0c395`. The writer reads both objects and builds the corresponding row. |

The first 120 bytes of the data block have SHA-256 `8612830d23267e4e4e2769573abad1f792101078be9118d20b38d38ef447b085`. A full-file search found that byte sequence exactly once in each file. The four selected float3s are `(-1,0,-1), (1,0,-1), (1,0,1), (-1,0,1)`. The six selected R16 indices are `0,1,2,2,3,0`. The 12-byte index pattern alone occurs three times in each file. Only the longer data block has the stated uniqueness, and its executable references provide the ownership evidence. [Scarlett producer evidence](producer-evidence.md) · [Scarlett caller inventory, rows 93–94](../../_decomp/rs-dxr-present-9b4d8174/out/callers.tsv) · [Scarlett row writer](../../_decomp/rs-dxr-present-9b4d8174/out/dis_5c0c3b0.txt)

**Bounds and guards.** The PS5 unwind lookup table in program header 2 has 275,856 sorted function-start entries. Its frame descriptor at ELF VA `0x966d6e0` independently gives the constructor range `[0x63ef440, 0x63ef5dd)`. SHA-256 of those 413 bytes is `1d9b66a54a49146423e283e0925b0a2132d4b3d5607674af0c5be3c5d0244ea8`. The paired PS5 row writer's frame descriptor at `0x966d6b8` gives `[0x2c22a80, 0x2c22b72)`. Useful checks are the PS5 caller bytes `e8 d9 ad f1 ff` at `0x64d4662` and the quad-to-writer bytes `e8 c1 34 83 fc` at `0x63ef5ba`. The Scarlett caller bytes are `e8 ac 7e 59 02` at `0xcc576f`. Scarlett preferred VA is `0x14325d620` at image base `0x140000000`.

Capstone decoded the PS5 instructions from local read-only file ranges at their ELF VAs. An independent REA/Rizin raw-file decode verified the constructor entry, vertex count/stride, index count, both calls to the row writer, and the box-then-quad caller sites. REA evidence is `ev_7a530052433be2ed6d97be64d5f20bec1253b2fbd47eea88997f7219c5a8ce0d`. Its printed addresses are physical file offsets. The final artifact digest matched the initial digest.

This identifies one title-owned geometry producer for database naming. It establishes neither live execution of that producer nor the identity of the entire enclosing PS5 startup function. Full IDA/Ghidra import, whole-image relinking and title startup on PC were outside this static comparison. All local analysis stayed on the supplied machine.
