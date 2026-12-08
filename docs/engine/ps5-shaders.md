# PS5 retail shader census

The supplied `Z:/Games/GTAVIPS5/shaders.rpf` contains **18,272 visible shader program records**, including **3,222 compute records**. The compute headers select Wave32 for 2,072 records and Wave64 for 1,150. Both TriangleCollection programs specify **1,024 × 1 × 1 threads and Wave64**, giving 16 hardware waves per full workgroup. Their decoded instructions also operate on 64-bit lane masks.

The archive is 246,563,760 bytes, SHA-256 `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788`. It contains 7,528 distinct recorded names and 17,549 distinct SHA-256 digests of the declared payloads. The payload includes compiler metadata following instructions. All counts below are **record counts**, including repeated names and payloads. They describe the packaged programs in this archive. Dispatch frequency and the live GPU register state require runtime evidence.

## Encoded stages and wave widths

| Shader binary type | Records | Wave32 | Wave64 | Width unresolved |
|---|---:|---:|---:|---:|
| Cs | 3,222 | 2,072 | 1,150 | 0 |
| Ps | 7,678 | 1,001 | 6,677 | 0 |
| Gs | 7,337 | 0 | 7,337 | 0 |
| GsFront | 21 | 0 | 21 | 0 |
| GsBack | 10 | 0 | 10 | 0 |
| Fs | 4 | 0 | 0 | 4 |
| **Total** | **18,272** | **3,073** | **15,195** | **4** |

The binary type is the AGC header's discriminator. For example, the 7,337 `Gs` records have 3,028 `MS_`, 2,591 `MSNC_`, 324 `MSR_`, 46 `MST_`, 1,030 `VS_`, and 318 other source-name prefixes. The 21 `GsFront` records carry `VS_` names, while all 10 `GsBack` records carry `GS_` names. Of the compute records, 3,079 have a `CS_` prefix, 46 have `MSTS_` and 97 have other names. Prefixes use the name after the last colon and ignore case. These labels help locate source families. The stage totals above use the binary type. [AGC shader types and program registers](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgc/Shader/include/ShaderConstants.hpp)

The wave column comes from the following stage-specific settings, using the AnyPS5 checkout at `184c5100c16702818cf09639a47ff1b17024943a`.

- **Compute.** `ShaderSpecialRegs.dispatch_modifier` bit 15 selects Wave32 when set and Wave64 when clear. All 2,072 Wave32 records here have modifier `0x8001`. All 1,150 Wave64 records have `0x0001`. The dispatch code selects bit 15 from the modifier when it constructs the initiator. [Header interpretation](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgcDriver/Execution/src/Driver/Shaders/ShaderRegistry.cpp#L1962-L1971) · [Dispatch initiator construction](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgc/Command/src/Memset.cpp#L84)
- **Pixel.** Context register `0x1b6`, `SPI_PS_IN_CONTROL`, bit 15 selects Wave32 when set. Every pixel header supplied exactly one value for this register. [Pixel register decoding](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgcDriver/Graphics/src/ShaderInputState.cpp#L123-L124) · [Wave selection](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgcDriver/Graphics/src/ShaderInputState.cpp#L211)
- **Geometry and geometry halves.** The special register pair names `VGT_SHADER_STAGES_EN` (`0x2d5`). Its GS Wave32 bit, 22, is clear throughout these three types. The shader-half fusion routine requires the two halves to agree on this bit. The counts for front and back are counts of the individually stored halves. [Stage routing](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgcDriver/Execution/src/Driver/Shaders/ShaderRegistry.cpp#L1977-L1980) · [Fusion width check](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgc/Misc/src/ShaderFusion.cpp#L359-L364) · [AMD PAL register definitions](https://github.com/GPUOpen-Drivers/pal/blob/c5e800072a32f68b6ccc4422936d96167c6e0728/src/core/hw/gfxip/gfx9/chip/gfx9_plus_merged_registers.h)
- **Fs.** The four records have callback names. The examined fields do not establish an independent width for them.

## TriangleCollection

Both names begin with `vfx_triangleClip:CS_CollectTriangles` and end with `_1b1466d3_Wrapped`. All addresses in this section are physical file offsets or byte offsets relative to the indicated program start.

| Record | Marker | Payload start | Declared bytes | Dispatch modifier field | X/Y/Z register pairs begin |
|---|---:|---:|---:|---:|---:|
| CollectTriangles | `0xdbd1420` | `0xdbd1560` | 5,776 | `0xdbd14a0` | `0xdbd14f8` |
| CollectTriangles_Meshlets | `0xdbd2dfa` | `0xdbd2f3a` | 6,960 | `0xdbd2e7a` | `0xdbd2ed2` |

For each record the three consecutive register pairs specify `0x207=1024`, `0x208=1` and `0x209=1`. The separate modifier field reads `0x00000001`. The declared payload SHA-256 values are `5721ba81c38a42caf720583070dcf39cda72e55310906a19d656ffdf6571b499` and `0aeeb380dafed2fc0deee4963edc1f94eec8aef63d01cd05ed2006bc48e24682`, respectively.

An independent instruction check used AnyPS5's `DecodeRdnaEncodedInstruction` on each payload in memory. Starting at dword index zero, the check decoded at byte PC `4 * index`, advanced by the decoded `wordCount`, and stopped at the first linear `s_endpgm`. The following instruction boundaries corroborate the header widths. They establish the presence of the instructions. Dynamic branch coverage and lane values remain unmeasured. [Pinned RDNA decoder](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/shader/recompiler/RdnaDecoder/src/RdnaInstructionDecoder.cpp) · [AMD RDNA 2 ISA reference cited by the decoder project](https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf)

| Decoded instruction | CollectTriangles | Meshlets |
|---|---:|---:|
| `s_and_saveexec_b64` | `+0x1250` | `+0x1574` |
| `s_bcnt1_i32_b64` | `+0x125c` | `+0x1580` |
| `v_mbcnt_hi_u32_b32` | `+0x1290` | `+0x15b0` |
| `v_mbcnt_lo_u32_b32` | `+0x12b4` | `+0x15e4` |
| First linear `s_endpgm` | `+0x13b4` | `+0x17d0` |

## Compute group sizes

All 3,222 compute headers specify three shader registers at offsets `0x207–0x209`. The low 16 bits give full-group X, Y and Z. There are **43 distinct shapes**. The table shows the most frequent shapes and every shape with 1,024 threads. The census script emits the full three-dimensional histogram and the thread-count histogram. [Dimension decoding](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgcDriver/Execution/src/Driver/Dispatch/Dispatch.cpp#L490)

| Group dimensions | Wave32 | Wave64 | Total |
|---|---:|---:|---:|
| 32 × 1 × 1 | 1,731 | 25 | 1,756 |
| 8 × 8 × 1 | 24 | 389 | 413 |
| 64 × 1 × 1 | 22 | 272 | 294 |
| 16 × 16 × 1 | 20 | 172 | 192 |
| 8 × 4 × 1 | 181 | 5 | 186 |
| 1 × 1 × 1 | 17 | 64 | 81 |
| 128 × 1 × 1 | 8 | 66 | 74 |
| 1,024 × 1 × 1 | 0 | 23 | 23 |
| 32 × 32 × 1 | 0 | 18 | 18 |
| 512 × 2 × 1 | 0 | 1 | 1 |

## Reproduce

From the repository root, run the standard-library Python script. It opens the archive read-only and writes aggregate JSON and the two named records' metadata to stdout.

```powershell
py tools/census/ps5-shader-census.py Z:/Games/GTAVIPS5/shaders.rpf
```

The check validates the NUL-terminated wrapper marker, length-prefixed source name, outer extent, repeated header and payload sizes, zero serialized code pointer, header-relative array bounds and the special-record size. Each embedded `Shader` starts 16 bytes after the marker. Its self-relative pointers are relative to the pointer field's own address. A separate scan for the eight-byte `1234`/version-24 signature finds exactly the same 18,272 headers. The header target values are 14 in 18,210 records and 15 in 62. The search covers plaintext records in this named file; compressed or encoded content and other archives are outside its scope. [Census script](../../tools/census/ps5-shader-census.py) · [Shader structure](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/SceShaders.hpp) · [Self-relative pointers](https://github.com/boykopovar/AnyPS5/blob/184c5100c16702818cf09639a47ff1b17024943a/core/libs/prx/libSceAgc/Shader/include/ShaderUtils.hpp#L8-L16)
